//! Kinds of charts with rules of their own against numbers from a separate script, which follows
//! the same description of the rules with other code. All births are made up.

use std::path::PathBuf;

use astro_core::{
    BaresmaWay, Body, Chart, ChartInput, ChartKind, ChartOutcome, ChartProblem, ChartSpec,
    DirectionWay, EclipseKind, Ephemeris, OrbSet, PairMember, Period, ProgressionWay, Settings,
    ThematicTarget, calculate_set, eclipses, norm360, separation,
};
use serde::Deserialize;

const SECOND: f64 = 1.0 / 86400.0;
const ARC_MINUTE: f64 = 1.0 / 60.0;

#[derive(Deserialize)]
struct Reference {
    bodies: Vec<Body>,
    pairs: Vec<Pair>,
}

#[derive(Deserialize)]
struct Pair {
    name: String,
    birth: [f64; 3],
    event: [f64; 3],
    charts: Vec<Expected>,
}

#[derive(Deserialize)]
struct Expected {
    kind: ChartKind,
    converse: bool,
    jd: f64,
    positions: Vec<f64>,
    speeds: Vec<f64>,
    cusps: Option<[f64; 12]>,
}

fn ephemeris() -> Ephemeris {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/ephe");
    Ephemeris::open(&dir).unwrap()
}

fn input([jd_ut, latitude, longitude]: [f64; 3]) -> ChartInput {
    ChartInput {
        jd_ut,
        latitude,
        longitude,
    }
}

fn spec(id: u32, kind: ChartKind, event: ChartInput) -> ChartSpec {
    ChartSpec {
        id,
        kind,
        bases: if kind.base_count().0 == 0 {
            vec![]
        } else {
            vec![1]
        },
        source: None,
        converse: false,
        event,
        settings: Settings::default(),
    }
}

/// The derived chart next to its natal one.
fn derive(kind: ChartKind, birth: [f64; 3], event: [f64; 3]) -> Chart {
    let specs = [
        spec(1, ChartKind::Natal, input(birth)),
        spec(2, kind, input(event)),
    ];
    ready(&calculate_set(&ephemeris(), &specs).unwrap()[1]).clone()
}

fn ready(outcome: &ChartOutcome) -> &Chart {
    match outcome {
        ChartOutcome::Ready { chart } => chart,
        ChartOutcome::Failed { problem } => panic!("not calculated: {problem:?}"),
    }
}

fn is_return(kind: ChartKind) -> bool {
    kind.orb_set() == OrbSet::Return || kind == ChartKind::PrenatalMirror
}

#[test]
fn every_kind_agrees_with_the_separate_script() {
    let reference: Reference = serde_json::from_str(include_str!("data/kinds.json")).unwrap();
    let ephemeris = ephemeris();
    let mut wrong = Vec::new();
    for pair in &reference.pairs {
        let mut specs = vec![spec(1, ChartKind::Natal, input(pair.birth))];
        for (id, expected) in (2..).zip(&pair.charts) {
            specs.push(ChartSpec {
                converse: expected.converse,
                ..spec(id, expected.kind, input(pair.event))
            });
        }
        let outcomes = calculate_set(&ephemeris, &specs).unwrap();
        for (expected, outcome) in pair.charts.iter().zip(&outcomes[1..]) {
            let (kind, converse) = (expected.kind, expected.converse);
            let name = format!("{}, {kind:?}, converse {converse}", pair.name);
            let ChartOutcome::Ready { chart } = outcome else {
                wrong.push(format!("{name}: {outcome:?}"));
                continue;
            };
            let seconds = (chart.input.jd_ut - expected.jd).abs() / SECOND;
            if seconds > if is_return(kind) { 60.0 } else { 1.0 } {
                wrong.push(format!("{name}: {seconds} s"));
            }
            let planets = reference.bodies.iter().map(|b| chart.position(*b).unwrap());
            let numbers = expected.positions.iter().zip(&expected.speeds);
            for (p, (longitude, speed)) in planets.zip(numbers) {
                let (off, of_speed) =
                    (separation(p.longitude, *longitude), (p.speed - speed).abs());
                if off > ARC_MINUTE || of_speed > 1e-3 {
                    wrong.push(format!("{name}: {:?} by {off}°, {of_speed}°/day", p.body));
                }
            }
            assert_eq!(chart.houses.exist, expected.cusps.is_some());
            for (i, cusp) in expected.cusps.iter().flatten().enumerate() {
                let off = separation(chart.houses.cusps[i], *cusp);
                if off > ARC_MINUTE {
                    wrong.push(format!("{name}: cusp {} by {off}°", i + 1));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The table of Sotis is not in the repository:
/// SOTIS_ECLIPSES=<Sotis.ecl> cargo test -p astro-core --test kinds -- --ignored
#[test]
#[ignore = "needs the table of eclipses of Sotis"]
fn eclipses_are_those_of_sotis() {
    let table = std::fs::read(std::env::var("SOTIS_ECLIPSES").unwrap()).unwrap();
    // 01.01.1801 and 01.01.2399, inside of the bundled ephemeris.
    let (from, to) = (2_378_861.5, 2_597_276.5);
    let expected: Vec<_> = table[3..]
        .chunks_exact(33)
        .map(|r| {
            let jd = f64::from_le_bytes(r[..8].try_into().unwrap());
            let saros = i16::from_le_bytes(r[18..20].try_into().unwrap());
            (jd, r[8] == 0, char::from(r[9]), i32::from(saros))
        })
        .filter(|r| (from..to).contains(&r.0))
        .collect();
    let found = eclipses(&ephemeris(), from, to).unwrap();
    let letter = |kind| match kind {
        EclipseKind::Total => 'T',
        EclipseKind::Partial => 'P',
        EclipseKind::Annular => 'A',
        EclipseKind::Hybrid => 'H',
        EclipseKind::Penumbral => 'N',
    };
    let mut worst: f64 = 0.0;
    let (mut other_kind, mut other_saros) = (Vec::new(), 0);
    let near = |a: f64, b: f64| (a - b).abs() < 0.1;
    let missing: Vec<_> = expected
        .iter()
        .filter(|e| !found.iter().any(|f| near(e.0, f.jd_ut)))
        .collect();
    let extra: Vec<_> = found
        .iter()
        .filter(|f| !expected.iter().any(|e| near(e.0, f.jd_ut)))
        .collect();
    for (e, f) in expected
        .iter()
        .flat_map(|e| found.iter().find(|f| near(e.0, f.jd_ut)).map(|f| (e, f)))
    {
        assert_eq!(e.1, f.is_solar);
        worst = worst.max((e.0 - f.jd_ut).abs() / SECOND);
        if letter(f.kind) != e.2 {
            other_kind.push((e.0, e.2, letter(f.kind)));
        }
        other_saros += u32::from(f.saros != Some(e.3));
    }
    println!(
        "{} of Sotis, {} here, {worst:.0} s at worst, {other_saros} other series\n\
         missing {missing:?}\nextra {extra:?}\nother kind {other_kind:?}",
        expected.len(),
        found.len(),
    );
    assert!(missing.is_empty() && extra.is_empty());
}

const MOSCOW: (f64, f64) = (55.752_222, 37.615_556);
/// 15.07.1984 11:00 UTC, a made-up birth, and 25.12.2026 03:54:28 UTC.
const BIRTH: [f64; 3] = [2_445_896.958_333_333, MOSCOW.0, MOSCOW.1];
const EVENT: [f64; 3] = [2_461_399.662_824_074, MOSCOW.0, MOSCOW.1];

#[test]
fn orbs_go_by_the_classes_of_sotis() {
    let way = ProgressionWay::Karmic;
    for (kind, set) in [
        (ChartKind::ReverseTransit, OrbSet::Progression),
        (ChartKind::FixedProgression { way }, OrbSet::Progression),
        (ChartKind::PhaseLunar, OrbSet::Return),
        (ChartKind::Eclipse, OrbSet::Transit),
        (ChartKind::PrenatalMirror, OrbSet::Natal),
        (ChartKind::Draconic, OrbSet::Natal),
    ] {
        assert_eq!(kind.orb_set(), set, "{kind:?}");
    }
    for way in [DirectionWay::Antiscia, DirectionWay::Contrantiscia] {
        let kind = ChartKind::FixedDirection { way };
        assert_eq!(kind.orb_set(), OrbSet::Transit);
    }
}

#[test]
fn a_baresma_has_no_houses() {
    for way in [
        BaresmaWay::Sign,
        BaresmaWay::SignFromAries,
        BaresmaWay::Degree,
    ] {
        let chart = derive(ChartKind::Baresma { way }, BIRTH, EVENT);
        assert!(!chart.houses.exist && chart.parts.is_empty());
        assert!(chart.positions.iter().all(|p| p.house == 0));
        let on_cusp = |m: PairMember| matches!(m, PairMember::Cusp(_));
        assert!(!chart.aspects.is_empty());
        assert!(
            !chart
                .aspects
                .iter()
                .any(|a| on_cusp(a.first) || on_cusp(a.second))
        );
    }
}

#[test]
fn reflected_houses_keep_their_planets() {
    let natal = derive(ChartKind::Transit, BIRTH, BIRTH);
    for way in [
        DirectionWay::Mirror,
        DirectionWay::Antiscia,
        DirectionWay::Contrantiscia,
    ] {
        let chart = derive(ChartKind::FixedDirection { way }, BIRTH, BIRTH);
        assert_eq!(chart.is_day, natal.is_day);
        for (p, q) in chart.positions.iter().zip(&natal.positions) {
            assert_eq!(p.house, q.house, "{way:?}, {:?}", p.body);
            // The reflection is seen from the centre of the Earth: the Moon differs by a degree.
            assert!(separation(p.antiscion, norm360(180.0 - p.longitude)) < 1.1);
        }
    }
}

#[test]
fn goloushkin_is_a_true_day_for_a_year() {
    let universal = ChartKind::Progression {
        amount: 1.0,
        unit: Period::TrueDay,
        life_amount: 1.0,
        life_unit: Period::TropicalYear,
    };
    let way = ProgressionWay::Goloushkin;
    assert_eq!(
        derive(ChartKind::FixedProgression { way }, BIRTH, EVENT),
        derive(universal, BIRTH, EVENT)
    );
}

#[test]
fn a_thematic_chart_is_the_first_one_after_the_event() {
    let sky = derive(ChartKind::Transit, BIRTH, EVENT);
    for cusp in 1..=12 {
        for body in [Body::Sun, Body::Moon, Body::NorthNode] {
            let target = ThematicTarget::Object { body };
            let chart = derive(ChartKind::Thematic { target, cusp }, BIRTH, EVENT);
            let waited = chart.input.jd_ut - sky.input.jd_ut;
            assert!((0.0..1.05).contains(&waited), "{waited}");
            let on = chart.houses.cusps[usize::from(cusp) - 1];
            assert!(separation(on, chart.position(body).unwrap().longitude) < 1e-4);
        }
    }
    // Counted again from the found moment it stays there.
    let target = ThematicTarget::Sign { sign: 0 };
    let kind = ChartKind::Thematic { target, cusp: 10 };
    let first = derive(kind, BIRTH, EVENT);
    let again = derive(kind, BIRTH, [first.input.jd_ut, MOSCOW.0, MOSCOW.1]);
    let days = again.input.jd_ut - first.input.jd_ut;
    assert!(days < SECOND || (days - 0.997).abs() < 0.001, "{days}");
}

#[test]
fn what_cannot_be_found_is_a_problem_of_the_chart() {
    let problem = |kind, place: (f64, f64), settings: Settings| {
        let mut chart = spec(1, kind, input([EVENT[0], place.0, place.1]));
        chart.settings = settings;
        match calculate_set(&ephemeris(), &[chart]).unwrap().remove(0) {
            ChartOutcome::Failed { problem } => problem,
            ChartOutcome::Ready { chart } => panic!("calculated for {}", chart.input.jd_ut),
        }
    };
    let on = |sign, cusp| ChartKind::Thematic {
        target: ThematicTarget::Sign { sign },
        cusp,
    };
    let usual = Settings::default;
    assert_eq!(
        problem(on(12, 1), MOSCOW, usual()),
        ChartProblem::BadNumbers
    );
    assert_eq!(
        problem(on(0, 13), MOSCOW, usual()),
        ChartProblem::BadNumbers
    );
    // Near the pole some signs never rise.
    let polar = problem(on(3, 1), (88.0, 0.0), usual());
    assert_eq!(polar, ChartProblem::NoMoment);
}
