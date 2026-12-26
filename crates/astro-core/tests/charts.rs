use std::collections::BTreeMap;
use std::path::PathBuf;

use astro_core::{
    Body, Chart, ChartInput, Ephemeris, EphemerisError, HouseSystem, LilithKind, Motion, NodeKind,
    OrbRule, PairMember, PartKind, Settings, Zodiac, calculate, separation, test_aspect,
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
