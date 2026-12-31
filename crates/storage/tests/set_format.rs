//! Files of sets made by other versions of the program. Everything in the sample is made up.

use std::path::{Path, PathBuf};

use astro_core::{Body, ChartKind, Period, ProgressionWay};
use serde_json::Value;
use storage::{ChartSet, is_old_set};

/// Written by the build 1c87b35, the last one that knew only the first version.
fn sample() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/set-v1.json")
}

fn json(file: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap()
}

#[test]
fn a_file_of_the_first_version_loses_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("Набор.asterion");
    std::fs::copy(sample(), &file).unwrap();
    assert!(is_old_set(&file));

    let mut set = ChartSet::read(&file).unwrap();
    let kinds: Vec<_> = set.charts.iter().map(|c| c.kind).collect();
    let progression = |unit, life_unit| ChartKind::Progression {
        amount: 1.0,
        unit,
        life_amount: 1.0,
        life_unit,
    };
    assert_eq!(
        kinds,
        [
            ChartKind::Transit,
            ChartKind::ReverseTransit,
            ChartKind::Return {
                planet: Body::Sun,
                skip: -1
            },
            ChartKind::Rudhyar,
            ChartKind::Natal,
            progression(Period::SynodicMonth, Period::AnomalisticYear),
            progression(Period::TrueDay, Period::TropicalYear),
            ChartKind::Direction {
                degrees: 0.985_647_3,
                period: Period::TropicalYear
            },
            ChartKind::ArcDirection {
                planet: Body::Moon,
                day_for_year: true
            },
            ChartKind::Natal,
            ChartKind::Composite,
            ChartKind::Average,
        ]
    );

    set.write(&file).unwrap();
    assert!(!is_old_set(&file));
    assert_eq!(ChartSet::read(&file).unwrap(), set);
    // All but the kinds is written as it was.
    let (mut old, mut new) = (json(&sample()), json(&file));
    assert_eq!((&old["version"], &new["version"]), (&1.into(), &3.into()));
    for v in [&mut old, &mut new] {
        for chart in v["charts"].as_array_mut().unwrap() {
            let chart = chart.as_object_mut().unwrap();
            chart.remove("kind").unwrap();
            // There were no sources before the third version.
            assert!(chart.remove("source").is_none_or(|s| s.is_null()));
        }
    }
    assert_eq!(old["charts"], new["charts"]);

    let edited = set.charts.iter_mut().find(|c| c.id == 4).unwrap();
    edited.kind = ChartKind::FixedProgression {
        way: ProgressionWay::Karmic,
    };
    edited.draft.name = "Другое имя".into();
    set.write(&file).unwrap();
    assert_eq!(ChartSet::read(&file).unwrap(), set);
}
