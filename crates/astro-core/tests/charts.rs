use std::collections::BTreeMap;
use std::path::PathBuf;

use astro_core::{
    Aspect, Body, Chart, ChartInput, Condition, Dignity, Ephemeris, EphemerisError, EventKind,
    HoraryAnalysis, HoraryLine, HouseSystem, LilithKind, Motion, NodeKind, OrbRule, PairMember,
    PartKind, Settings, Zodiac, calculate, horary_analysis, parts_from_cusp, separation,
    sign_events, test_aspect,
};
use serde_json::Value;

const ARC_MINUTE: f64 = 1.0 / 60.0;

fn ephemeris() -> Ephemeris {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/ephe");
    Ephemeris::open(&dir).unwrap()
}

fn data(name: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// 25.12.2026 06:54:28 UTC+3, Moscow: the chart from the photo of the Sotis screen.
fn photo_chart(settings: &Settings) -> Chart {
    let input = ChartInput {
        jd_ut: 2_461_399.5 + (3.0 * 3600.0 + 54.0 * 60.0 + 28.0) / 86400.0,
        latitude: 55.0 + 45.0 / 60.0 + 8.0 / 3600.0,
        longitude: 37.0 + 36.0 / 60.0 + 56.0 / 3600.0,
    };
    calculate(&ephemeris(), input, settings).unwrap()
}

/// Parses "3°21'43 Cap" and "21°51 Gem".
fn dms(text: &str) -> f64 {
    let signs = [
        "Ari", "Tau", "Gem", "Can", "Leo", "Vir", "Lib", "Sco", "Sag", "Cap", "Aqu", "Pis",
    ];
    let mut words = text.split_whitespace();
    let numbers = words.next().unwrap();
    let sign = signs
        .iter()
        .position(|s| Some(*s) == text.split_whitespace().nth(1))
        .unwrap();
    let mut value = sign as f64 * 30.0;
    for (n, unit) in numbers.split(['°', '\'']).zip([1.0, 60.0, 3600.0]) {
        value += n.parse::<f64>().unwrap() / unit;
    }
    value
}

fn assert_near(name: &str, actual: f64, expected: f64, tolerance: f64) {
    let d = separation(actual, expected);
    assert!(
        d <= tolerance,
        "{name}: {actual} instead of {expected}, off by {}\"",
        d * 3600.0
    );
}

#[test]
fn photo_of_sotis_matches_within_one_minute() {
    let chart = photo_chart(&Settings::default());
    let reference = data("sotis-2026-12-25.json");
    let bodies = [
        ("Sun", Body::Sun),
        ("Moon", Body::Moon),
        ("Mercury", Body::Mercury),
        ("Venus", Body::Venus),
        ("Mars", Body::Mars),
        ("Jupiter", Body::Jupiter),
        ("Saturn", Body::Saturn),
        ("Uranus", Body::Uranus),
        ("Neptune", Body::Neptune),
        ("Pluto", Body::Pluto),
        ("TrueNode", Body::NorthNode),
        ("MeanLilith", Body::Lilith),
        ("FortuneTable", Body::Fortune),
    ];
    let positions = reference["positions"].as_object().unwrap();
    assert_eq!(positions.len(), bodies.len());
    for (name, body) in bodies {
        let text = positions[name].as_str().unwrap();
        let p = chart.position(body).unwrap();
        assert_near(name, p.longitude, dms(text), ARC_MINUTE);
        assert_eq!(
            p.speed < 0.0,
            text.ends_with(" R"),
            "retrograde mark of {name}"
        );
    }
    for (n, text) in reference["cusps"].as_object().unwrap() {
        let i: usize = n.parse().unwrap();
        let expected = dms(text.as_str().unwrap());
        assert_near(
            &format!("cusp {i}"),
            chart.houses.cusps[i - 1],
            expected,
            ARC_MINUTE,
        );
        assert_near(
            &format!("cusp {}", i + 6),
            chart.houses.cusps[i + 5],
            expected + 180.0,
            ARC_MINUTE,
        );
    }
    let parts = [
        ("Фортуны", PartKind::Fortune),
        ("Женитьбы", PartKind::Marriage),
        ("Развода", PartKind::Divorce),
        ("Увольнения", PartKind::Dismissal),
        ("Операции", PartKind::Surgery),
        ("Призвания", PartKind::Vocation),
        ("Славы", PartKind::Fame),
    ];
    assert!(!chart.is_day);
    for (name, kind) in parts {
        let part = chart.parts.iter().find(|p| p.kind == kind).unwrap();
        // The screen drops seconds, so the expected value itself is up to a minute low.
        let expected = dms(reference["points"][name].as_str().unwrap()) + ARC_MINUTE / 2.0;
        assert_near(name, part.longitude, expected, ARC_MINUTE);
    }
}

/// Independent of Sotis: catches mistakes in our own calls to the library.
#[test]
fn charts_match_swetest() {
    let fixture = data("swetest.json");
    for expected in fixture["charts"].as_array().unwrap() {
        let number = |key: &str| expected[key].as_f64().unwrap();
        let input = ChartInput {
            jd_ut: number("jd_ut"),
            latitude: number("latitude"),
            longitude: number("longitude"),
        };
        let chart = calculate(&ephemeris(), input, &Settings::default()).unwrap();
        let bodies: BTreeMap<String, f64> =
            serde_json::from_value(expected["bodies"].clone()).unwrap();
        assert_eq!(bodies.len(), 12);
        for (name, longitude) in bodies {
            let body: Body = serde_json::from_value(Value::from(name.clone())).unwrap();
            let actual = chart.position(body).unwrap().longitude;
            assert_near(&name, actual, longitude, 0.01 / 3600.0);
        }
        for (i, cusp) in expected["cusps"].as_array().unwrap().iter().enumerate() {
            assert_near(
                "cusp",
                chart.houses.cusps[i],
                cusp.as_f64().unwrap(),
                0.01 / 3600.0,
            );
        }
    }
}

fn aspect_between(
    settings: &Settings,
    a: Body,
    b: Body,
    distance: f64,
    closing: bool,
) -> Option<astro_core::Aspect> {
    // The first point moves; the second stands still.
    let speed = if closing { 1.0 } else { -1.0 };
    test_aspect(
        settings,
        (
            PairMember::Body(a),
            100.0,
            if settings_side(distance) {
                speed
            } else {
                -speed
            },
        ),
        (PairMember::Body(b), 100.0 + distance, 0.0),
    )
}

/// True when the distance is above the nearest multiple of 30 degrees.
fn settings_side(distance: f64) -> bool {
    distance - (distance / 30.0).round() * 30.0 > 0.0
}

#[test]
fn orb_limit_is_strict_and_uses_the_larger_orb() {
    let s = Settings::default();
    // Trine of the Sun (10°) and the Moon (8°).
    for (distance, inside) in [
        (129.983, true),
        (130.017, false),
        (110.017, true),
        (109.983, false),
    ] {
        let found = aspect_between(&s, Body::Sun, Body::Moon, distance, true);
        assert_eq!(
            found.is_some_and(|a| a.angle == 120.0),
            inside,
            "at {distance}"
        );
    }
    // Square of Mars and Venus, 5° each.
    assert_eq!(
        aspect_between(&s, Body::Mars, Body::Venus, 94.983, true)
            .unwrap()
            .angle,
        90.0
    );
    assert!(aspect_between(&s, Body::Mars, Body::Venus, 95.017, true).is_none());
    // Exactly on the limit there is no aspect.
    assert!(aspect_between(&s, Body::Mars, Body::Venus, 95.0, true).is_none());
}

#[test]
fn half_sum_and_smaller_orb_rules() {
    let mut s = Settings::default();
    s.orbs.rule = OrbRule::HalfSum;
    assert!(aspect_between(&s, Body::Sun, Body::Moon, 128.983, true).is_some());
    assert!(aspect_between(&s, Body::Sun, Body::Moon, 129.017, true).is_none());
    s.orbs.rule = OrbRule::Smaller;
    assert!(aspect_between(&s, Body::Sun, Body::Moon, 127.983, true).is_some());
    assert!(aspect_between(&s, Body::Sun, Body::Moon, 128.017, true).is_none());
}

#[test]
fn separating_sun_conjunction_has_its_own_orb() {
    let s = Settings::default();
    let near = |distance, closing| {
        aspect_between(&s, Body::Sun, Body::Moon, distance, closing).map(|a| (a.angle, a.motion))
    };
    assert_eq!(near(14.98, false), Some((0.0, Motion::Separating)));
    assert_eq!(near(14.98, true), Some((0.0, Motion::Applying)));
    let far = |speed| {
        test_aspect(
            &s,
            (PairMember::Body(Body::Sun), 100.0, speed),
            (PairMember::Body(Body::Moon), 116.0, 0.0),
        )
    };
    assert_eq!(far(1.0).map(|a| a.motion), Some(Motion::Applying));
    assert!(
        far(-1.0).is_none(),
        "16° is beyond the separating orb of 15°"
    );
}

#[test]
fn retrograde_planet_can_apply() {
    let s = Settings::default();
    let a = test_aspect(
        &s,
        (PairMember::Body(Body::Mercury), 103.0, -1.0),
        (PairMember::Body(Body::Mars), 100.0, 0.5),
    );
    assert_eq!(a.unwrap().motion, Motion::Applying);
}

#[test]
fn cusp_takes_the_smaller_orb() {
    let s = Settings::default();
    let conjunction = |cusp| {
        test_aspect(
            &s,
            (PairMember::Body(Body::Sun), 100.0, 1.0),
            (PairMember::Cusp(1), cusp, 361.0),
        )
    };
    assert!(conjunction(95.017).is_some());
    assert!(conjunction(94.983).is_none());
}

#[test]
fn placidus_is_replaced_openly_beyond_the_polar_circle() {
    let at = |latitude, system| {
        let input = ChartInput {
            jd_ut: 2_461_399.662_8,
            latitude,
            longitude: 37.6,
        };
        let settings = Settings {
            house_system: system,
            ..Settings::default()
        };
        calculate(&ephemeris(), input, &settings).unwrap().houses
    };
    let normal = at(66.0, HouseSystem::Placidus);
    assert_eq!(normal.used, HouseSystem::Placidus);
    assert!(!normal.is_fallback());
    for latitude in [67.0, 69.65, 78.2, -70.0] {
        let houses = at(latitude, HouseSystem::Placidus);
        assert_eq!(houses.requested, HouseSystem::Placidus);
        assert_eq!(houses.used, HouseSystem::Porphyry, "at {latitude}");
        assert!(houses.is_fallback());
        assert_eq!(houses.cusps, at(latitude, HouseSystem::Porphyry).cusps);
    }
}

#[test]
fn missing_ephemeris_is_an_error_not_moshier() {
    let empty = std::env::temp_dir().join(format!("sotis-empty-{}", std::process::id()));
    std::fs::create_dir_all(&empty).unwrap();
    assert!(matches!(
        Ephemeris::open(&empty),
        Err(EphemerisError::MissingFile(_))
    ));
    std::fs::remove_dir_all(&empty).unwrap();
    // Outside the years covered by the bundled files the library would switch to Moshier.
    let input = ChartInput {
        jd_ut: 625_000.5,
        latitude: 55.0,
        longitude: 37.0,
    };
    let result = calculate(&ephemeris(), input, &Settings::default());
    assert!(
        matches!(
            result,
            Err(EphemerisError::WrongSource { .. } | EphemerisError::Body { .. })
        ),
        "{result:?}"
    );
}

#[test]
fn parallel_charts_with_different_settings_do_not_mix() {
    let variants = [
        Settings::default(),
        Settings {
            topocentric: false,
            ..Settings::default()
        },
        Settings {
            zodiac: Zodiac::Sidereal(1),
            ..Settings::default()
        },
        Settings {
            zodiac: Zodiac::Sidereal(0),
            node: NodeKind::Mean,
            lilith: LilithKind::Osculating,
            true_positions: false,
            ..Settings::default()
        },
    ];
    let expected: Vec<Chart> = variants.iter().map(photo_chart).collect();
    for pair in expected.windows(2) {
        assert_ne!(pair[0].positions, pair[1].positions);
    }
    std::thread::scope(|scope| {
        for t in 0..8 {
            let (variants, expected) = (&variants, &expected);
            scope.spawn(move || {
                for i in 0..100 {
                    let k = (i + t) % variants.len();
                    assert_eq!(photo_chart(&variants[k]), expected[k]);
                }
            });
        }
    });
}

/// The aspect table of the same Sotis screen: rows are cusps I to XII, columns are the bodies in
/// the order of `Body`.
#[test]
fn aspects_to_cusps_match_the_sotis_screen() {
    let expected: [[i32; 14]; 12] = [
        [-1, -1, -1, -1, 90, 100, 120, 180, 120, 60, -1, -1, -1, -1],
        [-1, -1, -1, 60, 120, -1, -1, -1, -1, -1, -1, -1, 0, -1],
        [60, 135, 60, -1, -1, -1, 36, 90, -1, -1, -1, -1, -1, -1],
        [-1, -1, -1, 144, 150, 135, 0, -1, -1, -1, -1, -1, 90, 40],
        [120, 72, -1, -1, 120, -1, -1, -1, -1, 90, 72, -1, -1, -1],
        [-1, 60, 144, -1, -1, 90, 45, -1, -1, 108, 90, 90, -1, 0],
        [-1, -1, -1, -1, 90, 80, 60, 0, 60, 120, -1, -1, -1, -1],
        [-1, -1, -1, 120, 60, -1, -1, 40, -1, -1, -1, -1, 180, -1],
        [120, 45, 120, -1, -1, -1, 144, 90, 150, 150, -1, -1, -1, -1],
        [-1, -1, -1, 36, -1, 45, 180, -1, -1, -1, -1, -1, 90, -1],
        [60, -1, -1, -1, 60, -1, -1, -1, -1, 90, -1, 72, -1, -1],
        [40, 120, 36, -1, 72, 90, 135, -1, -1, 72, 90, 90, -1, 180],
    ];
    let chart = photo_chart(&Settings::default());
    for (row, angles) in expected.iter().enumerate() {
        let cusp = PairMember::Cusp(row as u8 + 1);
        for (position, &angle) in chart.positions.iter().zip(angles) {
            let found = chart
                .aspects
                .iter()
                .find(|a| a.first == PairMember::Body(position.body) && a.second == cusp)
                .map_or(-1, |a| a.angle as i32);
            assert_eq!(found, angle, "{:?} to cusp {}", position.body, row + 1);
        }
    }
}

#[test]
fn dignities_and_stars_match_the_sotis_screen() {
    let chart = photo_chart(&Settings::default());
    let held: Vec<_> = chart
        .dignities
        .iter()
        .map(|row| row.held.as_slice())
        .collect();
    let expected: [&[Dignity]; 7] = [
        &[],
        &[Dignity::Domicile],
        &[Dignity::Detriment],
        &[Dignity::Term, Dignity::Detriment],
        &[],
        &[Dignity::Triplicity],
        &[Dignity::Fall],
    ];
    assert_eq!(held, expected);
    let stars = [
        "26°32 Tau",
        "0°21 Gem",
        "10°09 Gem",
        "0°12 Vir",
        "10°18 Lib",
        "24°12 Lib",
        "10°07 Sag",
    ];
    for (star, text) in chart.stars.iter().zip(stars) {
        assert_near(&star.name, star.longitude, dms(text), ARC_MINUTE);
    }
}

/// "Events within the sign" from the same screen, in the local time of the chart (UTC+3).
#[test]
fn sign_events_match_the_sotis_screen() {
    use Body::*;
    let aspect = |other, other_retrograde, angle| EventKind::Aspect {
        other,
        other_retrograde,
        other_speed: 0.0,
        angle,
    };
    // Year, month and day, time, planet, event. Sotis shows two things differently:
    // the Moon enters Cancer "28.11.2026", which is its previous passage through the sign, and
    // the turn of Mars is listed three times within two days.
    let expected = [
        ((2026, 2, 14), (4, 26, 11), Saturn, EventKind::Enters),
        ((2026, 6, 30), (7, 57, 28), Jupiter, EventKind::Enters),
        (
            (2026, 7, 27),
            (20, 34, 34),
            Saturn,
            EventKind::TurnsRetrograde,
        ),
        (
            (2026, 9, 1),
            (0, 19, 55),
            Jupiter,
            aspect(Saturn, true, 120.0),
        ),
        ((2026, 11, 26), (2, 21, 13), Mars, EventKind::Enters),
        ((2026, 12, 4), (10, 58, 43), Venus, EventKind::Enters),
        ((2026, 12, 6), (11, 21, 27), Mercury, EventKind::Enters),
        (
            (2026, 12, 9),
            (16, 29, 46),
            Mercury,
            aspect(Mars, false, 90.0),
        ),
        ((2026, 12, 11), (1, 37, 51), Saturn, EventKind::TurnsDirect),
        (
            (2026, 12, 11),
            (16, 14, 21),
            Mercury,
            aspect(Saturn, false, 120.0),
        ),
        (
            (2026, 12, 12),
            (12, 12, 40),
            Venus,
            aspect(Mars, false, 60.0),
        ),
        (
            (2026, 12, 12),
            (23, 47, 54),
            Jupiter,
            EventKind::TurnsRetrograde,
        ),
        ((2026, 12, 21), (23, 42, 49), Sun, EventKind::Enters),
        (
            (2026, 12, 23),
            (20, 51, 10),
            Mercury,
            aspect(Jupiter, true, 120.0),
        ),
        ((2026, 12, 24), (1, 10, 16), Moon, EventKind::Enters),
        ((2026, 12, 24), (5, 23, 16), Moon, aspect(Sun, false, 180.0)),
        (
            (2026, 12, 24),
            (13, 25, 38),
            Moon,
            aspect(Saturn, false, 90.0),
        ),
        (
            (2026, 12, 24),
            (14, 12, 37),
            Moon,
            aspect(Mars, false, 60.0),
        ),
        (
            (2026, 12, 25),
            (3, 32, 2),
            Moon,
            aspect(Venus, false, 120.0),
        ),
        ((2026, 12, 25), (21, 10, 43), Mercury, EventKind::Leaves),
        ((2026, 12, 25), (23, 20, 48), Moon, EventKind::Leaves),
        (
            (2026, 12, 30),
            (2, 20, 30),
            Sun,
            aspect(Saturn, false, 90.0),
        ),
        (
            (2026, 12, 31),
            (14, 56, 10),
            Sun,
            aspect(Mars, false, 120.0),
        ),
        (
            (2027, 1, 3),
            (20, 47, 42),
            Venus,
            aspect(Jupiter, true, 90.0),
        ),
        ((2027, 1, 7), (11, 53, 43), Venus, EventKind::Leaves),
        ((2027, 1, 10), (1, 22, 39), Mars, EventKind::TurnsRetrograde),
        ((2027, 1, 20), (10, 22, 43), Sun, EventKind::Leaves),
        ((2027, 2, 21), (17, 17, 30), Mars, EventKind::Leaves),
        (
            (2027, 4, 3),
            (14, 46, 31),
            Saturn,
            aspect(Jupiter, true, 120.0),
        ),
        ((2027, 4, 12), (2, 5, 0), Jupiter, EventKind::TurnsDirect),
    ];
    let settings = Settings::default();
    let chart = photo_chart(&settings);
    let events = sign_events(&ephemeris(), chart.input, &settings).unwrap();
    assert!(events.len() > expected.len());
    for (event, ((year, month, day), (h, m, s), body, kind)) in events.iter().zip(expected) {
        let mut found = event.kind;
        if let EventKind::Aspect { other_speed, .. } = &mut found {
            *other_speed = 0.0;
        }
        assert_eq!((event.body, found), (body, kind), "{day}.{month}.{year}");
        // Fliegel and Van Flandern.
        let a = (month - 14) / 12;
        let noon = (1461 * (year + 4800 + a)) / 4 + (367 * (month - 2 - 12 * a)) / 12
            - (3 * ((year + 4900 + a) / 100)) / 4
            + day
            - 32075;
        let jd = f64::from(noon) - 0.5 + f64::from(h * 3600 + m * 60 + s - 3 * 3600) / 86400.0;
        let days = (event.jd_ut - jd).abs();
        match kind {
            EventKind::Aspect { .. } => {
                assert!(
                    days * 1440.0 < 1.0,
                    "{body:?} {kind:?} {day}.{month}: {days} days off"
                );
            }
            // Sotis stops its search within a minute of arc from the border of the sign.
            EventKind::Enters | EventKind::Leaves => {
                let speed = match body {
                    Moon => 14.0,
                    Mercury => 1.6,
                    Venus => 1.2,
                    Sun => 1.02,
                    Mars => 0.5,
                    Jupiter => 0.24,
                    _ => 0.12,
                };
                assert!(
                    days * speed < ARC_MINUTE,
                    "{body:?} {day}.{month}: {days} days off"
                );
            }
            // The longitude hardly changes near a turn, and the rotation of the Earth gives
            // several turns within two days. Sotis may list another one of them.
            EventKind::TurnsDirect | EventKind::TurnsRetrograde => {
                assert!(
                    days < 1.1,
                    "{body:?} {kind:?} {day}.{month}: {days} days off"
                );
            }
        }
    }
    // "нужно пройти" for the ninth and the last but one rows.
    assert!((events[7].distance.unwrap() + 24.0 + 10.0 / 60.0).abs() < 0.03);
    assert!((events[28].distance.unwrap() - 9.0 - 38.0 / 60.0).abs() < 0.03);
}

fn analysis(first: Body, second: Body) -> (HoraryAnalysis, Vec<String>) {
    let chart = photo_chart(&Settings::default());
    let result = horary_analysis(&ephemeris(), &chart, first, second).unwrap();
    let text = result
        .lines
        .iter()
        .map(|line| match line {
            HoraryLine::Event(e) => match e.kind {
                EventKind::Aspect { other, angle, .. } => format!("{:?} {angle} {other:?}", e.body),
                kind => format!("{:?} {kind:?}", e.body),
            },
            line => format!("{line:?}"),
        })
        .collect();
    (result, text)
}

/// Worked out by hand from the events and the dignity table of the Sotis screen and from the
/// rules in docs/stage-2-findings.md.
#[test]
fn passage_of_light_in_the_chart_of_the_sotis_screen() {
    use Body::*;
    assert_eq!(analysis(Sun, Saturn).1, ["Sun 90 Saturn"]);

    let (result, lines) = analysis(Mars, Saturn);
    assert_eq!(
        lines,
        [
            "Sun 90 Saturn",
            "Sun 120 Mars",
            "Translation { planet: Sun, possible_prohibition: [] }",
        ]
    );
    assert_eq!(result.first_in_second, []);
    assert_eq!(result.second_in_first, [Dignity::Domicile, Dignity::Face]);

    // Mercury has left Jupiter, Venus goes to it. The degree of the Moon lies between them.
    assert_eq!(
        analysis(Mercury, Venus).1,
        [
            "Mercury 120 Jupiter",
            "Venus 90 Jupiter",
            "Collection { planet: Jupiter, possible_prohibition: [Moon] }",
        ]
    );

    let (result, lines) = analysis(Sun, Moon);
    assert!(result.long_term && lines.is_empty());
    assert_eq!(analysis(Mars, Jupiter).1, ["Turn(Mars)"]);
    assert_eq!(analysis(Jupiter, Mars).1, ["Turn(Jupiter)"]);
    assert_eq!(analysis(Sun, Mars).0.first_in_second, [Dignity::Exaltation]);
}

#[test]
fn antiscia_are_geocentric_as_on_the_sotis_screen() {
    let chart = photo_chart(&Settings::default());
    // The screen drops seconds and shows 10°54′. Our Moon is 13″ behind the one of Sotis.
    let moon = chart.position(Body::Moon).unwrap();
    assert_near(
        "Moon",
        moon.antiscion,
        dms("10°54'30 Gem"),
        1.5 * ARC_MINUTE,
    );
    assert!(separation(moon.antiscion, 180.0 - moon.longitude) > 0.4);
}

#[test]
fn parts_follow_the_chosen_cusp() {
    let chart = photo_chart(&Settings::default());
    assert_eq!(parts_from_cusp(&chart, 1), chart.parts);
    let cusps = chart.houses.cusps;
    let lon = |b| chart.position(b).unwrap().longitude;
    let expected = [
        (
            PartKind::Fortune,
            cusps[4] + lon(Body::Moon) - lon(Body::Sun),
        ),
        (PartKind::Marriage, cusps[4] + cusps[10] - lon(Body::Venus)),
        (
            PartKind::Vocation,
            cusps[1] + lon(Body::Moon) - lon(Body::Sun),
        ),
        // The chart stays a night one.
        (
            PartKind::Fame,
            cusps[4] - lon(Body::Jupiter) + lon(Body::Sun),
        ),
    ];
    let parts = parts_from_cusp(&chart, 5);
    for (kind, longitude) in expected {
        let part = parts.iter().find(|p| p.kind == kind).unwrap();
        assert_near(&format!("{kind:?}"), part.longitude, longitude, 1e-9);
    }
}

#[test]
fn a_planet_is_stationary_within_three_minutes_of_its_turn() {
    let settings = Settings::default();
    let mut input = photo_chart(&settings).input;
    let turn = sign_events(&ephemeris(), input, &settings)
        .unwrap()
        .into_iter()
        .find(|e| e.body == Body::Mars && e.kind == EventKind::TurnsRetrograde)
        .unwrap()
        .jd_ut;
    let mut mars = |days: f64| {
        input.jd_ut = turn + days;
        let chart = calculate(&ephemeris(), input, &settings).unwrap();
        *chart.position(Body::Mars).unwrap()
    };
    let station = mars(0.0);
    assert!(station.stationary);
    for days in [-9.0, -5.0, -3.0, -1.0, 1.0, 3.0, 5.0, 9.0] {
        let p = mars(days);
        let distance = separation(p.longitude, station.longitude);
        // The turn seen from the place differs a little from the geocentric one.
        if (distance - 0.05).abs() > 0.01 {
            assert_eq!(p.stationary, distance < 0.05, "{days} days, {distance}°");
        }
    }
}

/// A fictional chart: longitudes are set by hand, so every answer is known beforehand.
#[test]
fn search_conditions_find_what_they_say() {
    use Condition::*;
    let mut chart = photo_chart(&Settings::default());
    let mut set = |body, longitude: f64, house, speed| {
        let p = chart.positions.iter_mut().find(|p| p.body == body).unwrap();
        (p.longitude, p.house, p.speed) = (longitude, house, speed);
    };
    set(Body::Sun, 359.999, 1, 1.0);
    set(Body::Moon, 30.0, 12, 13.0);
    set(Body::Mars, 95.0, 4, -0.2);
    set(Body::Venus, 40.0, 2, 0.0);
    chart.houses.cusps[9] = 280.5;
    let [sun, moon, mars, venus] =
        [Body::Sun, Body::Moon, Body::Mars, Body::Venus].map(PairMember::Body);
    let mc = PairMember::Cusp(10);

    let sign = |object, signs: &[u8], absent| InSign {
        object,
        signs: signs.to_vec(),
        absent,
    };
    let house = |object, houses: &[u8], absent| InHouse {
        object,
        houses: houses.to_vec(),
        absent,
    };
    let aspect = |first, second, angles: &[f64], orb, absent| Aspect {
        first,
        second,
        angles: angles.to_vec(),
        orb,
        absent,
    };
    for (condition, expected) in [
        (sign(sun, &[11], false), true),
        (sign(sun, &[0, 10], false), false),
        (sign(sun, &[0, 10], true), true),
        (sign(moon, &[1], false), true),
        (sign(moon, &[0], false), false),
        (sign(mc, &[9], false), true),
        (house(moon, &[11, 12], false), true),
        (house(moon, &[12], true), false),
        (house(mars, &[1, 7, 10], false), false),
        (
            InDegree {
                object: sun,
                degree: 359,
            },
            true,
        ),
        (
            InDegree {
                object: moon,
                degree: 30,
            },
            true,
        ),
        (
            InDegree {
                object: moon,
                degree: 29,
            },
            false,
        ),
        (
            InDegree {
                object: mc,
                degree: 280,
            },
            true,
        ),
        (
            Motion {
                object: mars,
                retrograde: true,
            },
            true,
        ),
        (
            Motion {
                object: mars,
                retrograde: false,
            },
            false,
        ),
        // A planet that stands still counts as direct.
        (
            Motion {
                object: venus,
                retrograde: false,
            },
            true,
        ),
        // 95° between the Sun and Mars across 0° Aries.
        (aspect(sun, mars, &[60.0, 90.0], 5.1, false), true),
        (aspect(sun, mars, &[90.0], 5.0, false), false),
        (aspect(sun, mars, &[90.0], 5.0, true), true),
        // 65° between the Moon and Mars: the limit itself is outside.
        (aspect(moon, mars, &[60.0], 5.0, false), false),
        (aspect(moon, mars, &[60.0], 5.01, false), true),
        // 119.5° between Venus and the midheaven.
        (aspect(venus, mc, &[120.0], 1.0, false), true),
        (aspect(venus, mc, &[0.0, 120.0], 1.0, true), false),
    ] {
        assert_eq!(condition.holds(&chart), expected, "{condition:?}");
    }
    // What the chart does not have is not found, whatever is asked.
    let nothing = PairMember::Cusp(13);
    assert!(!house(nothing, &[1], true).holds(&chart));
}

#[test]
fn the_white_moon_is_shown_only_when_asked_for() {
    let mut chart = photo_chart(&Settings::default());
    assert!(chart.position(Body::Selena).is_none());
    let usual = chart.clone();
    chart.show_extra(|_| false);
    assert_eq!(chart, usual);

    chart.show_extra(|body| body == Body::Selena);
    let selena = *chart.position(Body::Selena).unwrap();
    // 242°13′14″ at J2000 and a circle in 2556.4 days.
    let days = chart.input.jd_ut + chart.delta_t_seconds / 86400.0 - 2_451_545.0;
    let expected = (242.220_555_6 + 0.140_821_41 * days).rem_euclid(360.0);
    assert_near("White Moon", selena.longitude, expected, 0.02);
    assert!(selena.house > 0);
    let is_selena = |m: PairMember| m == PairMember::Body(Body::Selena);
    let (new, old): (Vec<&Aspect>, Vec<&Aspect>) = chart
        .aspects
        .iter()
        .partition(|a| is_selena(a.first) || is_selena(a.second));
    assert!(!new.is_empty());
    assert_eq!(old.len(), usual.aspects.len());
}

#[test]
fn a_turn_is_named_after_the_motion_that_follows_it() {
    let ephemeris = ephemeris();
    let settings = Settings {
        topocentric: false,
        true_positions: false,
        ..Settings::default()
    };
    // Jupiter turns retrograde on 13.12.2026. The search ends at another fraction of a second for
    // each chart, and there the calculated speed may have either sign.
    for second in 0..20 {
        let input = ChartInput {
            jd_ut: 2_461_406.165_706 + f64::from(second) / 86400.0,
            latitude: 45.6,
            longitude: 63.3,
        };
        let events = sign_events(&ephemeris, input, &settings).unwrap();
        let turns: Vec<_> = events
            .iter()
            .filter(|e| e.body == Body::Jupiter && e.distance.is_none())
            .map(|e| e.kind)
            .collect();
        assert_eq!(turns.first(), Some(&EventKind::TurnsRetrograde), "{second}");
    }
}
