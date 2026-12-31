use std::path::PathBuf;

use astro_core::{
    Body, Chart, ChartInput, ChartKind, ChartOutcome, ChartProblem, ChartSpec, Ephemeris,
    LinkError, Motion, OrbSet, PairMember, Period, Settings, Side, aspects_between, calculate,
    calculate_set, check_links, dependents, norm360, returns_near, separation,
};

const SECOND: f64 = 1.0 / 86400.0;
const ARC_SECOND: f64 = 1.0 / 3600.0;
const YEAR: f64 = 365.2422;

const MOSCOW: (f64, f64) = (55.752_222, 37.615_556);
const LONDON: (f64, f64) = (51.5, -0.12);

fn ephemeris() -> Ephemeris {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/ephe");
    Ephemeris::open(&dir).unwrap()
}

fn input(jd_ut: f64, (latitude, longitude): (f64, f64)) -> ChartInput {
    ChartInput {
        jd_ut,
        latitude,
        longitude,
    }
}

/// 15.07.1984 11:00 UTC, a made-up birth.
const BIRTH: f64 = 2_445_896.958_333_333;
/// 25.12.2026 03:54:28 UTC.
const EVENT: f64 = 2_461_399.662_824_074;

fn spec(id: u32, kind: ChartKind, bases: &[u32], event: ChartInput) -> ChartSpec {
    ChartSpec {
        id,
        kind,
        bases: bases.to_vec(),
        source: None,
        converse: false,
        event,
        settings: Settings {
            orbs: kind.orb_set().scheme(),
            ..Settings::default()
        },
    }
}

fn natal(id: u32) -> ChartSpec {
    spec(id, ChartKind::Natal, &[], input(BIRTH, MOSCOW))
}

fn solar(id: u32, base: u32) -> ChartSpec {
    let kind = ChartKind::Return {
        planet: Body::Sun,
        skip: 0,
    };
    spec(id, kind, &[base], input(EVENT, MOSCOW))
}

const DEGREE_A_YEAR: ChartKind = ChartKind::Direction {
    degrees: 1.0,
    period: Period::TropicalYear,
};

fn ready(outcome: &ChartOutcome) -> &Chart {
    match outcome {
        ChartOutcome::Ready { chart } => chart,
        ChartOutcome::Failed { problem } => panic!("not calculated: {problem:?}"),
    }
}

fn charts(specs: &[ChartSpec]) -> Vec<Chart> {
    let outcomes = calculate_set(&ephemeris(), specs).unwrap();
    outcomes.iter().map(|o| ready(o).clone()).collect()
}

fn lon(chart: &Chart, body: Body) -> f64 {
    chart.position(body).unwrap().longitude
}

fn close(a: f64, b: f64, tolerance: f64) {
    assert!(separation(a, b) < tolerance, "{a} instead of {b}");
}

// Links

#[test]
fn a_chain_follows_every_change_of_its_first_chart() {
    let mut set = vec![
        natal(1),
        solar(2, 1),
        spec(3, ChartKind::Rudhyar, &[2], input(EVENT + 100.0, MOSCOW)),
    ];
    let before = charts(&set);
    // The progression starts from the moment of the solar return, not from the entered date.
    let start = before[1].input.jd_ut;
    let expected = start + (EVENT + 100.0 - start) / YEAR;
    assert!((before[2].input.jd_ut - expected).abs() < SECOND);

    set[0].event.jd_ut += 1.0;
    let after = charts(&set);
    assert!((after[1].input.jd_ut - before[1].input.jd_ut).abs() > 0.9);
    assert!(after[2].input.jd_ut != before[2].input.jd_ut);
}

#[test]
fn the_order_of_rings_changes_nothing() {
    let set = vec![
        natal(1),
        solar(2, 1),
        spec(3, ChartKind::Transit, &[2], input(EVENT, MOSCOW)),
        spec(4, ChartKind::Composite, &[1, 3], input(0.0, MOSCOW)),
    ];
    let mut reversed = set.clone();
    reversed.reverse();
    let mut again = charts(&reversed);
    again.reverse();
    assert_eq!(charts(&set), again);
}

#[test]
fn a_list_that_makes_no_sense_is_refused() {
    assert_eq!(
        check_links(&[natal(1), natal(1)]),
        Err(LinkError::Repeated { id: 1 })
    );
    let alone = spec(2, ChartKind::Composite, &[1], input(EVENT, MOSCOW));
    assert_eq!(
        check_links(&[natal(1), alone]),
        Err(LinkError::BaseCount { id: 2 })
    );
}

fn transit(id: u32, base: u32) -> ChartSpec {
    spec(id, ChartKind::Transit, &[base], input(EVENT, MOSCOW))
}

fn from_source(id: u32, source: u32) -> ChartSpec {
    ChartSpec {
        source: Some(source),
        ..natal(id)
    }
}

/// The problems of the charts that have one, by number.
fn problems(specs: &[ChartSpec]) -> Vec<(u32, ChartProblem)> {
    let outcomes = calculate_set(&ephemeris(), specs).unwrap();
    let pairs = specs.iter().zip(outcomes);
    pairs
        .filter_map(|(s, o)| match o {
            ChartOutcome::Ready { .. } => None,
            ChartOutcome::Failed { problem } => Some((s.id, problem)),
        })
        .collect()
}

#[test]
fn a_broken_link_stops_only_what_needs_it() {
    let circle = |ids: &[u32]| ChartProblem::Cycle { ids: ids.to_vec() };
    assert_eq!(
        problems(&[
            natal(1),
            transit(2, 3),
            transit(3, 2),
            transit(4, 3),
            solar(5, 1)
        ]),
        [
            (2, circle(&[2, 3])),
            (3, circle(&[2, 3])),
            (4, ChartProblem::Base { id: 3 }),
        ]
    );
    let three = [
        from_source(1, 3),
        from_source(2, 1),
        from_source(3, 2),
        natal(4),
    ];
    let all = circle(&[1, 2, 3]);
    assert_eq!(
        problems(&three),
        [(1, all.clone()), (2, all.clone()), (3, all)]
    );
    // A base and a source make a circle together too.
    let mut mixed = [from_source(1, 2), transit(2, 1), natal(3)];
    assert_eq!(problems(&mixed).len(), 2);
    mixed[0].source = Some(1);
    assert_eq!(
        problems(&mixed),
        [(1, circle(&[1])), (2, ChartProblem::Base { id: 1 })]
    );
    assert_eq!(
        problems(&[
            natal(1),
            transit(2, 9),
            from_source(3, 2),
            from_source(4, 8)
        ]),
        [
            (2, ChartProblem::Missing { id: 9 }),
            (3, ChartProblem::Base { id: 2 }),
            (4, ChartProblem::Missing { id: 8 }),
        ]
    );
}

#[test]
fn a_source_counts_as_a_link() {
    let set = [natal(1), from_source(2, 1), transit(3, 2), natal(4)];
    assert_eq!(astro_core::dependents(&set, 1), [2, 3]);
    assert_eq!(astro_core::possible_bases(&set, 1), [4]);
}

#[test]
fn dependents_are_found_through_other_charts() {
    let set = [
        solar(3, 2),
        natal(1),
        solar(2, 1),
        spec(5, ChartKind::Composite, &[4, 3], input(EVENT, MOSCOW)),
        natal(4),
    ];
    assert_eq!(dependents(&set, 1), [3, 2, 5]);
    assert_eq!(dependents(&set, 4), [5]);
    assert!(dependents(&set, 5).is_empty());
}

#[test]
fn a_failed_chart_takes_only_its_dependents() {
    let mut pluto = solar(2, 1);
    pluto.kind = ChartKind::Return {
        planet: Body::Pluto,
        skip: 0,
    };
    let set = [
        natal(1),
        pluto,
        spec(3, ChartKind::Transit, &[2], input(EVENT, MOSCOW)),
        spec(4, ChartKind::Transit, &[1], input(EVENT, MOSCOW)),
    ];
    let outcomes = calculate_set(&ephemeris(), &set).unwrap();
    let failed = |problem| ChartOutcome::Failed { problem };
    assert!(matches!(
        &outcomes[1],
        ChartOutcome::Failed {
            problem: ChartProblem::NoReturn {
                planet: Body::Pluto,
                next: Some(_)
            }
        }
    ));
    assert_eq!(outcomes[2], failed(ChartProblem::Base { id: 2 }));
    ready(&outcomes[3]);
}

// Moments

#[test]
fn a_reverse_transit_goes_as_far_back() {
    let set = charts(&[
        natal(1),
        spec(2, ChartKind::Transit, &[1], input(EVENT, LONDON)),
        spec(3, ChartKind::ReverseTransit, &[1], input(EVENT, LONDON)),
    ]);
    let plain = calculate(&ephemeris(), input(EVENT, LONDON), &set[1].settings).unwrap();
    assert_eq!(set[1], plain);
    assert!((set[2].input.jd_ut - (2.0 * BIRTH - EVENT)).abs() < 1e-9);
}

#[test]
fn a_solar_return_is_the_last_one_before_the_event() {
    let set = charts(&[natal(1), solar(2, 1)]);
    let moment = set[1].input.jd_ut;
    assert!(moment <= EVENT && EVENT - moment < 366.0);
    close(
        lon(&set[1], Body::Sun),
        lon(&set[0], Body::Sun),
        0.01 * ARC_SECOND,
    );
    // Seen from another city the Sun is shifted by its parallax, so Sotis gets a slightly other
    // moment there. From the centre of the Earth the moment is the same.
    for (topocentric, limit) in [(true, 5.0 * 60.0), (false, 0.01)] {
        let mut specs = [natal(1), solar(2, 1), solar(3, 1)];
        specs[2].event = input(EVENT, LONDON);
        for s in &mut specs {
            s.settings.topocentric = topocentric;
        }
        let set = charts(&specs);
        let shift = (set[1].input.jd_ut - set[2].input.jd_ut).abs();
        assert!(shift < limit * SECOND, "{} s", shift / SECOND);
        assert!(separation(set[1].houses.ascendant, set[2].houses.ascendant) > 5.0);
    }
}

#[test]
fn every_planet_returns_exactly_to_its_place() {
    let ephemeris = ephemeris();
    let settings = Settings::default();
    let base = input(BIRTH, MOSCOW);
    let birth = calculate(&ephemeris, base, &settings).unwrap();
    for body in [
        Body::Sun,
        Body::Moon,
        Body::Mercury,
        Body::Venus,
        Body::Mars,
        Body::Jupiter,
        Body::Saturn,
    ] {
        let event = input(BIRTH + 14_000.0, MOSCOW);
        let found = returns_near(&ephemeris, body, base, event, &settings, 3).unwrap();
        assert!(found.windows(2).all(|w| w[0].jd_ut < w[1].jd_ut
            && w[0].skip + 1 == w[1].skip
            && w[0].number + 1 == w[1].number));
        assert!(
            found
                .iter()
                .all(|r| (r.jd_ut <= event.jd_ut) == (r.skip <= 0))
        );
        for r in &found {
            let chart = calculate(&ephemeris, input(r.jd_ut, MOSCOW), &settings).unwrap();
            close(lon(&chart, body), lon(&birth, body), 0.01 * ARC_SECOND);
        }
    }
}

/// Compares the search with a plain walk by small steps.
#[test]
fn a_planet_that_turns_back_returns_three_times() {
    let ephemeris = ephemeris();
    let settings = Settings {
        topocentric: false,
        ..Settings::default()
    };
    let at = |jd| calculate(&ephemeris, input(jd, MOSCOW), &settings).unwrap();
    let base = input(BIRTH, MOSCOW);
    let target = lon(&at(BIRTH), Body::Saturn);
    let ahead = |jd: f64| norm360(lon(&at(jd), Body::Saturn) - target) < 180.0;
    let (from, to) = (BIRTH + 10_000.0, BIRTH + 11_600.0);
    let mut walked = Vec::new();
    let mut last = ahead(from);
    let mut jd = from;
    while jd < to {
        jd += 2.0;
        let now = ahead(jd);
        if now != last {
            walked.push(jd);
        }
        last = now;
    }
    assert_eq!(walked.len(), 3, "choose another birth: {walked:?}");
    // The event is between the second and the third.
    let event = input(f64::midpoint(walked[1], walked[2]), MOSCOW);
    let mut found = returns_near(&ephemeris, Body::Saturn, base, event, &settings, 2).unwrap();
    found.retain(|r| r.jd_ut > from && r.jd_ut < to);
    assert_eq!(found.iter().map(|r| r.skip).collect::<Vec<_>>(), [-1, 0, 1]);
    for (r, day) in found.iter().zip(&walked) {
        assert!(r.jd_ut <= *day && day - r.jd_ut <= 2.0);
    }
}

#[test]
fn without_a_return_the_next_one_is_named() {
    let ephemeris = ephemeris();
    let mut early = solar(2, 1);
    early.event = input(BIRTH + 100.0, MOSCOW);
    let next = |spec: ChartSpec| match &calculate_set(&ephemeris, &[natal(1), spec]).unwrap()[1] {
        ChartOutcome::Failed {
            problem: ChartProblem::NoReturn { next, .. },
        } => *next,
        other => panic!("{other:?}"),
    };
    let first = next(early.clone()).unwrap();
    assert!((first - BIRTH - YEAR).abs() < 1.0);
    early.event = input(BIRTH - 100.0, MOSCOW);
    let other = next(early).unwrap();
    assert!((other - first).abs() < SECOND, "{}", other - first);

    // The next solar return comes after the end of the ephemeris.
    let mut late = natal(1);
    late.event.jd_ut = 2_597_400.0;
    let mut last = solar(2, 1);
    last.event.jd_ut = 2_597_500.0;
    let outcome = &calculate_set(&ephemeris, &[late, last]).unwrap()[1];
    assert_eq!(
        *outcome,
        ChartOutcome::Failed {
            problem: ChartProblem::NoReturn {
                planet: Body::Sun,
                next: None
            }
        }
    );
}

#[test]
fn progressions_count_days_for_years() {
    let day_for_year = ChartKind::Progression {
        amount: 1.0,
        unit: Period::Day,
        life_amount: 1.0,
        life_unit: Period::TropicalYear,
    };
    let mut converse = spec(4, ChartKind::Rudhyar, &[1], input(EVENT, MOSCOW));
    converse.converse = true;
    let set = charts(&[
        natal(1),
        spec(2, ChartKind::Rudhyar, &[1], input(EVENT, MOSCOW)),
        spec(3, day_for_year, &[1], input(EVENT, MOSCOW)),
        converse,
    ]);
    let days = (EVENT - BIRTH) / YEAR;
    assert!((set[1].input.jd_ut - BIRTH - days).abs() < 1e-8);
    assert_eq!(set[1].input, set[2].input);
    assert!((set[3].input.jd_ut - BIRTH + days).abs() < 1e-8);
    close(lon(&set[1], Body::Moon), lon(&set[2], Body::Moon), 1e-9);
    // Houses of Rudhyar go about a degree a year; ordinary ones turn all the way every day.
    let moved = separation(set[1].houses.midheaven, set[0].houses.midheaven);
    assert!((moved - days).abs() < 5.0, "{moved} for {days} years");
    let fast = set[2].position(Body::Moon).unwrap().speed;
    // The parallax of the Moon alone changes its speed by several degrees a day.
    assert!((fast - 13.0 / YEAR).abs() < 9.0 / YEAR);
}

#[test]
fn a_rudhyar_chart_of_the_birth_is_the_birth_itself() {
    let set = charts(&[
        natal(1),
        spec(2, ChartKind::Rudhyar, &[1], input(BIRTH, MOSCOW)),
        spec(3, DEGREE_A_YEAR, &[1], input(BIRTH, MOSCOW)),
    ]);
    for chart in &set[1..] {
        for (a, b) in set[0].positions.iter().zip(&chart.positions) {
            close(a.longitude, b.longitude, 1e-9);
            assert_eq!(a.house, b.house);
        }
    }
}

// Directions

#[test]
fn a_direction_turns_the_whole_chart() {
    let mut back = spec(3, DEGREE_A_YEAR, &[1], input(EVENT, MOSCOW));
    back.converse = true;
    let set = charts(&[
        natal(1),
        spec(2, DEGREE_A_YEAR, &[1], input(EVENT, MOSCOW)),
        back,
    ]);
    let arc = (EVENT - BIRTH) / YEAR;
    for (chart, arc) in [(&set[1], arc), (&set[2], -arc)] {
        for (a, b) in set[0].positions.iter().zip(&chart.positions) {
            close(b.longitude, norm360(a.longitude + arc), 1e-9);
            assert_eq!(a.house, b.house);
            assert!((b.speed - 1.0 / YEAR).abs() < 1e-12);
        }
        for (a, b) in set[0].houses.cusps.iter().zip(chart.houses.cusps) {
            close(b, norm360(a + arc), 1e-9);
        }
    }
}

#[test]
fn a_direction_by_the_sun_follows_the_sun() {
    let kind = |day_for_year| ChartKind::ArcDirection {
        planet: Body::Sun,
        day_for_year,
    };
    let set = charts(&[
        natal(1),
        spec(2, kind(true), &[1], input(EVENT, MOSCOW)),
        spec(3, kind(false), &[1], input(EVENT, MOSCOW)),
        spec(4, ChartKind::Rudhyar, &[1], input(EVENT, MOSCOW)),
        spec(5, ChartKind::Transit, &[1], input(EVENT, MOSCOW)),
    ]);
    close(lon(&set[1], Body::Sun), lon(&set[3], Body::Sun), 1e-9);
    close(lon(&set[2], Body::Sun), lon(&set[4], Body::Sun), 1e-9);
    let arc = |body| norm360(lon(&set[1], body) - lon(&set[0], body));
    assert!((arc(Body::Sun) - arc(Body::Pluto)).abs() < 1e-9);
}

// Two charts in one

#[test]
fn a_composite_follows_both_charts() {
    let mut other = natal(2);
    other.event = input(BIRTH + 3000.4, LONDON);
    let set = [
        natal(1),
        other,
        spec(3, ChartKind::Composite, &[1, 2], input(0.0, MOSCOW)),
        spec(4, ChartKind::Average, &[1, 2], input(0.0, MOSCOW)),
    ];
    let before = charts(&set);
    for body in [
        Body::Sun,
        Body::Moon,
        Body::Pluto,
        Body::NorthNode,
        Body::Fortune,
    ] {
        let (a, b, middle) = (
            lon(&before[0], body),
            lon(&before[1], body),
            lon(&before[2], body),
        );
        close(separation(a, middle), separation(b, middle), 1e-9);
        assert!(separation(a, middle) <= 90.0);
    }
    let cusps = before[2].houses.cusps;
    for i in 0..12 {
        close(cusps[(i + 6) % 12], norm360(cusps[i] + 180.0), 1e-6);
        assert!(norm360(cusps[(i + 1) % 12] - cusps[i]) < 180.0);
    }
    let mean = before[3].input;
    assert!((mean.jd_ut - BIRTH - 1500.2).abs() < 1e-6);
    assert!((mean.latitude - f64::midpoint(MOSCOW.0, LONDON.0)).abs() < 1e-9);

    for changed in [0, 1] {
        let mut set = set.clone();
        set[changed].event.jd_ut += 2.0;
        let after = charts(&set);
        for derived in [2, 3] {
            let moved = separation(
                lon(&before[derived], Body::Sun),
                lon(&after[derived], Body::Sun),
            );
            assert!((moved - 1.0).abs() < 0.1, "{moved}");
        }
    }
}

// Aspects between charts

#[test]
fn a_middle_across_the_first_degree_of_aries_is_near_it() {
    // 10.03.2026 and 05.04.2026: the Sun on both sides of 0 degrees.
    let mut set = [
        natal(1),
        natal(2),
        spec(3, ChartKind::Composite, &[1, 2], input(0.0, MOSCOW)),
    ];
    set[0].event.jd_ut = 2_461_109.5;
    set[1].event.jd_ut = 2_461_135.5;
    let charts = charts(&set);
    let suns = [0, 1].map(|i| lon(&charts[i], Body::Sun));
    assert!(suns[0] > 340.0 && suns[1] < 20.0);
    close(
        lon(&charts[2], Body::Sun),
        (suns[0] + suns[1] + 360.0) / 2.0,
        1e-9,
    );
}

#[test]
fn derived_charts_work_beyond_the_polar_circle() {
    const MURMANSK: (f64, f64) = (68.97, 33.08);
    let mut birth = natal(1);
    birth.event = input(BIRTH, MURMANSK);
    let event = input(EVENT, MURMANSK);
    let kinds = [
        ChartKind::Transit,
        solar(2, 1).kind,
        ChartKind::Rudhyar,
        DEGREE_A_YEAR,
    ];
    let mut set = vec![birth];
    for (id, kind) in (2..).zip(kinds) {
        set.push(spec(id, kind, &[1], event));
    }
    set.push(spec(6, ChartKind::Composite, &[1, 2], event));
    for chart in charts(&set) {
        assert!(chart.houses.is_fallback());
        assert!(chart.houses.cusps.iter().all(|c| (0.0..360.0).contains(c)));
        close(
            chart.houses.cusps[6],
            norm360(chart.houses.cusps[0] + 180.0),
            1e-6,
        );
    }
}

fn side(spec: &ChartSpec, chart: &Chart) -> Side {
    let set = match spec.kind.orb_set() {
        OrbSet::Natal => OrbSet::Synastry,
        other => other,
    };
    Side {
        kind: spec.kind,
        chart: chart.clone(),
        cross_orbs: set.scheme(),
    }
}

#[test]
fn the_first_chart_gives_its_orbs() {
    let mut other = natal(3);
    other.event = input(BIRTH + 3000.4, LONDON);
    let specs = [
        natal(1),
        spec(2, ChartKind::Transit, &[1], input(EVENT, MOSCOW)),
        other,
    ];
    let set = charts(&specs);
    let sides: Vec<_> = specs.iter().zip(&set).map(|(s, c)| side(s, c)).collect();
    let widest = |a: usize, b: usize| {
        aspects_between(&sides[a], &sides[b])
            .iter()
            .map(|a| a.orb)
            .fold(0.0, f64::max)
    };
    assert!(widest(1, 0) <= 2.0, "transit orbs");
    assert!(widest(0, 1) > 2.0, "natal orbs");
    let synastry = widest(0, 2);
    assert!(synastry > 2.0 && synastry <= 8.0, "synastry orbs");
}

#[test]
fn only_the_transit_moves() {
    let specs = [
        natal(1),
        spec(2, ChartKind::Transit, &[1], input(EVENT, MOSCOW)),
    ];
    let set = charts(&specs);
    let found = aspects_between(&side(&specs[1], &set[1]), &side(&specs[0], &set[0]));
    assert!(found.len() > 10);
    assert!(
        found
            .iter()
            .any(|a| matches!(a.second, PairMember::Cusp(_)))
    );
    let member = |chart: &Chart, m| match m {
        PairMember::Body(b) => lon(chart, b),
        PairMember::Cusp(n) => chart.houses.cusps[usize::from(n) - 1],
    };
    for a in found {
        let PairMember::Body(body) = a.first else {
            panic!("a cusp cannot come first")
        };
        let from = set[1].position(body).unwrap();
        let to = member(&set[0], a.second);
        let orb = |x: f64| (separation(x, to) - a.angle).abs();
        let applying = orb(from.longitude + from.speed * SECOND) < orb(from.longitude);
        assert_eq!(a.motion == Motion::Applying, applying, "{a:?}");
    }
}

/// Moments calculated by Sotis itself. The file has private dates and is not in the repository:
/// SOTIS_REFERENCES=<file> cargo test -p astro-core --test sets -- --ignored
#[test]
#[ignore = "needs the private file with moments of Sotis"]
fn moments_match_the_saved_ones_of_sotis() {
    let file = std::env::var("SOTIS_REFERENCES").unwrap();
    let all: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    for (n, item) in all.as_array().unwrap().iter().enumerate() {
        let read = |key: &str| {
            let v = |i: usize| item[key][i].as_f64().unwrap();
            input(v(0), (v(1), v(2)))
        };
        let (kind, limit) = match item["type"].as_str().unwrap() {
            "PR_RADIAR" => (ChartKind::Rudhyar, 1.0),
            planet => {
                assert_eq!(planet, "0", "a return of the Sun");
                (solar(2, 1).kind, 60.0)
            }
        };
        let base = spec(1, ChartKind::Natal, &[], read("base"));
        let set = charts(&[base, spec(2, kind, &[1], read("event"))]);
        let error = (set[1].input.jd_ut - item["calc"].as_f64().unwrap()) / SECOND;
        println!("{n}: {kind:?}, {error:.4} s");
        assert!(error.abs() <= limit);
    }
}

// Elements and crosses

#[test]
fn planets_are_counted_by_signs() {
    let mut chart = charts(&[natal(1)]).remove(0);
    // Four in Aries, one of them past the seventh; the rest one by one.
    let degrees = [
        0.0, 29.99, 5.0, 60.0, 120.0, 150.0, 359.9, 10.0, 200.0, 95.0,
    ];
    for (position, longitude) in chart.positions.iter_mut().zip(degrees) {
        position.longitude = longitude;
    }
    chart.houses.ascendant = 125.0;
    chart.houses.midheaven = 30.0;
    let found = astro_core::crosses(&chart, false);
    let all: Vec<_> = found.signs.iter().map(|s| s.all).collect();
    assert_eq!(all, [4, 0, 1, 1, 1, 1, 1, 0, 0, 0, 0, 1]);
    let aries = found.signs[0];
    assert_eq!((aries.classical, aries.lights), (3, 2));
    // Fire has five, the cardinal cross six.
    assert_eq!(found.leading, [0]);
    let angles = astro_core::crosses(&chart, true);
    assert_eq!((angles.signs[4].all, angles.signs[1].all), (2, 1));
}

#[test]
fn cusps_of_one_chart_see_the_other() {
    let chart = charts(&[natal(1)]).remove(0);
    let side = Side {
        kind: ChartKind::Natal,
        cross_orbs: ChartKind::Natal.cross_orbs(),
        chart,
    };
    let found = astro_core::cusp_aspects_between(&side, &side);
    // Every cusp stands on itself in the copy.
    for n in 1..=12 {
        let own = found
            .iter()
            .find(|a| a.first == PairMember::Cusp(n) && a.second == PairMember::Cusp(n));
        assert_eq!(own.map(|a| (a.angle, a.orb)), Some((0.0, 0.0)));
    }
    // The orb of a pair does not depend on which side the cusp is.
    let straight = astro_core::aspects_between(&side, &side);
    let to_cusp = straight
        .iter()
        .find(|a| matches!(a.second, PairMember::Cusp(_)))
        .unwrap();
    let back = found
        .iter()
        .find(|a| (a.first, a.second) == (to_cusp.second, to_cusp.first));
    assert_eq!(back.map(|a| a.angle), Some(to_cusp.angle));
}
