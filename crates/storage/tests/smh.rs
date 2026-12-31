//! Files of Sotis with several charts. Every person and date here is made up.

use std::path::Path;

use astro_core::{
    BaresmaWay, Body, ChartKind, DirectionWay, Period, ProgressionWay, Settings, ThematicTarget,
};
use geo_time::Zones;
use storage::{ChartSet, ImportedSet, NoteReason, StoreError};

/// Moscow, 15.07.1984 15:00 [+04:00] and 15.07.2024 14:00 [+03:00].
const BIRTH: &str = "CD.JD=2445896.95833333\nCD.Lat=55.7522222222222\nCD.Lon=37.6155555555556\n\
                     CD.Grinv=0.16666667163372\nGMTAuto=1\nTZ=10349\nMesto=Москва, Россия\nCD.Sex=1\n";
const EVENT: &str = "CD.JD=2460506.95833333\nCD.Lat=55.7522222222222\nCD.Lon=37.6155555555556\n\
                     CD.Grinv=0.125\nGMTAuto=1\nTZ=10349\nMesto=Москва, Россия\nOpor=0\n";
const NATAL: &str = "InitStr=0;Натал;NATAL\n";

fn file(charts: &[String]) -> String {
    let mut text = format!("[MAIN]\nKolCount={}\nVers=3\n\n", charts.len());
    for (i, chart) in charts.iter().enumerate() {
        text += &format!("[KOL{i}]\n{chart}\n");
    }
    text + "[SCR]\nName=Экран\n"
}

fn birth() -> String {
    format!("{BIRTH}{NATAL}Name=Рождение\nComment=одна\u{2}\u{1}две\n")
}

fn event(init: &str) -> String {
    format!("{EVENT}InitStr={init}\n")
}

fn read(text: &str) -> Result<ImportedSet, StoreError> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Проба.smh");
    std::fs::write(&path, text).unwrap();
    ChartSet::read_smh(&path, &Zones::default(), &Settings::default())
}

fn saved_and_read(set: &ChartSet) -> ChartSet {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Проба.asterion");
    set.write(&path).unwrap();
    ChartSet::read(&path).unwrap()
}

fn reasons(set: &ImportedSet) -> Vec<(u32, NoteReason)> {
    let notes = set.notes.iter();
    notes.map(|n| (n.number, n.reason.clone())).collect()
}

fn bad(field: &str) -> NoteReason {
    NoteReason::BadData {
        field: field.into(),
    }
}

#[test]
fn the_clock_does_not_move_by_three_hours() {
    let found = read(&file(&[birth(), event("1;Транзит;TRANSIT")])).unwrap();
    assert!(found.notes.is_empty());
    for set in [&found.set, &saved_and_read(&found.set)] {
        let [natal, transit] = set.charts.as_slice() else {
            panic!("two charts");
        };
        assert_eq!((natal.id, transit.id), (1, 2));
        assert_eq!(
            (natal.kind, transit.kind),
            (ChartKind::Natal, ChartKind::Transit)
        );
        assert_eq!(
            (natal.bases.as_slice(), transit.bases.as_slice()),
            (&[][..], &[1][..])
        );
        assert_eq!(natal.draft.name, "Рождение");
        assert_eq!(natal.draft.comment, "одна\nдве");
        assert_eq!(natal.draft.place.name, "Москва, Россия");
        for (chart, hour, offset, utc) in [(natal, 15, 4, 11.0), (transit, 14, 3, 11.0)] {
            let time = &chart.draft.time;
            assert_eq!((time.local.hour, time.local.minute), (hour, 0));
            assert_eq!(time.offset_seconds, offset * 3600);
            assert_eq!(time.zone.as_deref(), Some("Europe/Moscow"));
            let jd = chart.spec().unwrap().event.jd_ut;
            assert!(((jd + 0.5).fract() * 24.0 - utc).abs() < 1e-5);
        }
    }
    assert_eq!(saved_and_read(&found.set), found.set);
}

#[test]
fn an_offset_that_the_zone_never_had_stays() {
    let odd = event("1;Транзит;TRANSIT").replace("CD.Grinv=0.125", "CD.Grinv=0.20833333");
    let found = read(&file(&[birth(), odd])).unwrap();
    let time = &found.set.charts[1].draft.time;
    assert_eq!((time.local.hour, time.offset_seconds), (16, 5 * 3600));
    assert_eq!(time.zone, None);

    // Sotis writes no offset when it is zero.
    let lost = event("1;Транзит;TRANSIT").replace("CD.Grinv=0.125\n", "");
    let found = read(&file(&[birth(), lost])).unwrap();
    assert_eq!(reasons(&found), [(2, NoteReason::NoOffset)]);
    assert_eq!(found.set.charts[1].draft.time.local.hour, 11);
}

#[test]
fn every_kind_keeps_its_numbers() {
    let kinds = [
        ("1;x;TRANSIT", ChartKind::Transit),
        ("1;x;TR_RETRANS", ChartKind::ReverseTransit),
        ("2;x;PR_RADIAR", ChartKind::Rudhyar),
        (
            "2;x;PR_USER;2;10;3;0",
            ChartKind::Progression {
                amount: 2.0,
                unit: Period::Day,
                life_amount: 3.0,
                life_unit: Period::TropicalYear,
            },
        ),
        (
            "3;1° в Год тропический;DR_USER;2;0;1",
            ChartKind::Direction {
                degrees: 1.0,
                period: Period::TropicalYear,
            },
        ),
        (
            "3;x;DR_USER;1;4;0",
            ChartKind::ArcDirection {
                planet: Body::Mars,
                day_for_year: true,
            },
        ),
        (
            "4;Соляр (Обращение Солнца);0",
            ChartKind::Return {
                planet: Body::Sun,
                skip: 0,
            },
        ),
        (
            "4;x;6",
            ChartKind::Return {
                planet: Body::Saturn,
                skip: 0,
            },
        ),
    ];
    let mut charts = vec![birth()];
    charts.extend(kinds.iter().map(|(init, _)| event(init)));
    charts[1] += "Obrat=1\n";
    charts[8] += "DataObr.Num=-1\n";
    let found = read(&file(&charts)).unwrap();
    assert!(found.notes.is_empty(), "{:?}", found.notes);
    for (chart, (init, kind)) in found.set.charts[1..8].iter().zip(kinds) {
        assert_eq!(chart.kind, kind, "{init}");
        assert_eq!(chart.bases, [1]);
    }
    assert!(found.set.charts[1].converse && !found.set.charts[2].converse);
    let back = ChartKind::Return {
        planet: Body::Saturn,
        skip: -1,
    };
    assert_eq!(found.set.charts[8].kind, back);
}

#[test]
fn a_chart_that_cannot_be_read_takes_its_dependents_with_it() {
    let on = |base: usize| event("3;x;DR_USER;2;0;1").replace("Opor=0", &format!("Opor={base}"));
    let charts = [
        birth(),
        event("2;Особая;PR_NEW"),
        on(1),
        on(2),
        on(40),
        event("3;x;DR_USER;2;0;1").replace("Opor=0\n", ""),
        event("1;Транзит;TRANSIT").replace("55.7", "155.7"),
        event("1;Транзит;TRANSIT").replace("CD.JD=2460506", "CD.JD=24x"),
        event("1;Транзит;TRANSIT"),
        event("1;Транзит;TRANSIT").replace("0.125", "3"),
    ];
    let found = read(&file(&charts)).unwrap();
    let ids: Vec<_> = found.set.charts.iter().map(|c| c.id).collect();
    assert_eq!(ids, [1, 9]);
    assert_eq!(
        reasons(&found),
        [
            (
                2,
                NoteReason::UnknownKind {
                    kind: "Особая".into()
                }
            ),
            (3, NoteReason::NoBase),
            (4, NoteReason::NoBase),
            (5, NoteReason::NoBase),
            (6, NoteReason::NoBase),
            (7, bad("CD.Lat")),
            (8, bad("CD.JD")),
            (10, bad("CD.Grinv")),
        ]
    );
}

#[test]
fn virtual_charts_are_kept_once() {
    let solar = "4;Соляр (Обращение Солнца);0";
    let charts = [
        birth(),
        // The same solar chart twice; then virtual charts with a kind and a moment of their own.
        event(solar) + "VirtList=1;2;\n",
        event(solar) + "Virt=1\nCalcJD=2460505.9\n",
        event("1;Транзит;TRANSIT") + "VirtList=2;4;5;\n",
        event("2;Дейна Радьяра;PR_RADIAR") + "Virt=1\n",
        event("1;Транзит;TRANSIT").replace("506.95833333", "507.0") + "Virt=1\n",
        // Based on a chart that became one with its source.
        event("3;x;DR_USER;2;0;1").replace("Opor=0", "Opor=2"),
    ];
    let found = read(&file(&charts)).unwrap();
    let ids: Vec<_> = found.set.charts.iter().map(|c| c.id).collect();
    assert_eq!(ids, [1, 2, 4, 5, 6, 7]);
    assert_eq!(found.set.charts[5].bases, [2]);
    // The first of the two still has the clock of its source, the second does not.
    let sources: Vec<_> = found.set.charts.iter().map(|c| c.source).collect();
    assert_eq!(sources, [None, None, None, Some(4), None, None]);
    assert_eq!(reasons(&found), [(6, NoteReason::WasVirtual)]);
}

#[test]
fn mean_charts_take_their_births_from_the_file_or_from_inside() {
    let mean = "CD.JD=2450000.5\nCD.Lat=55\nCD.Lon=37\nName=Пара\n";
    let virtual_mean = format!("Virt=1\n{mean}InitStr=5;x;0\n");
    let text =
        file(&[birth(), birth(), virtual_mean]).replace("Vers=3", "Vers=3\nKol2V0=0\nKol2V1=1");
    let found = read(&text).unwrap();
    assert!(found.notes.is_empty());
    assert_eq!(found.set.charts[2].kind, ChartKind::Average);
    assert_eq!(found.set.charts[2].bases, [1, 2]);

    let inside = |ticks: [bool; 3]| {
        let mut text = file(&[format!("{mean}InitStr=5;x;1\n"), birth()]);
        for (i, tick) in ticks.into_iter().enumerate() {
            text += &format!("[KOL0-KMP{i}]\n{BIRTH}Name=Б{i}\n");
            if tick {
                text += "Slct=1\n";
            }
        }
        read(&text).unwrap()
    };
    let found = inside([true, false, true]);
    let names: Vec<_> = found.set.charts.iter().map(|c| &c.draft.name).collect();
    assert_eq!(names, ["Б0", "Б2", "Пара", "Рождение"]);
    let composite = &found.set.charts[2];
    assert_eq!(composite.kind, ChartKind::Composite);
    let born: Vec<_> = found.set.charts[..2].iter().map(|c| c.id).collect();
    assert_eq!(composite.bases, born);
    assert_eq!(saved_and_read(&found.set), found.set);

    let found = inside([false, true, false]);
    assert_eq!(found.set.charts[0].kind, ChartKind::Natal);
    assert_eq!(found.set.charts[0].draft.name, "Б1");
    assert_eq!(reasons(&found), [(1, NoteReason::MeanOfOne)]);
}

#[test]
fn some_files_are_not_opened_at_all() {
    let not_smh = |text: &str| assert!(matches!(read(text), Err(StoreError::NotSmh)), "{text}");
    let good = file(&[birth()]);
    assert!(read(&good).is_ok());
    not_smh("");
    not_smh("{\"format\": \"asterion-charts\"}");
    not_smh(&good.replace("Vers=3", "Vers=2"));
    not_smh(&good.replace("KolCount=1", "KolCount=0"));
    not_smh(&good.replace("KolCount=1", "KolCount=x"));
    not_smh(&good.replace("[MAIN]", "[MAIM]"));

    // The file promises a chart that was cut off.
    let cut = read(&good.replace("KolCount=1", "KolCount=2")).unwrap();
    assert_eq!(reasons(&cut), [(2, bad("CD.JD"))]);
    assert!(matches!(
        read(&good.replace("CD.JD=", "CD.JX=")),
        Err(StoreError::NoCharts)
    ));

    let ring = [
        birth(),
        event("1;x;TRANSIT").replace("Opor=0", "Opor=2"),
        event("1;x;TRANSIT").replace("Opor=0", "Opor=1"),
    ];
    // The circle is shown at its charts; the birth opens.
    let found = read(&file(&ring)).unwrap();
    let bases: Vec<_> = found.set.charts.iter().map(|c| &c.bases[..]).collect();
    assert_eq!(bases, [&[][..], &[3], &[2]]);
}

/// `SOTIS_CHARTS=<list>` is made by a script that reads the files on its own. Both are private.
#[test]
#[ignore = "needs the user's own files"]
fn real_files_come_through_twice() {
    let list = std::env::var("SOTIS_CHARTS").expect("a list of expected charts");
    let list = std::fs::read_to_string(list).unwrap();
    let list: Vec<serde_json::Value> = serde_json::from_str(&list).unwrap();
    assert!(!list.is_empty());
    let mut total = 0;
    for (n, expected) in list.iter().enumerate() {
        let path = Path::new(expected["file"].as_str().unwrap());
        let before = std::fs::read(path).unwrap();
        let found = ChartSet::read_smh(path, &Zones::default(), &Settings::default());
        let found = found.unwrap_or_else(|e| panic!("file {n}: {e}"));
        let again = saved_and_read(&found.set);
        assert!(again == found.set, "file {n} changed after saving");
        assert!(
            std::fs::read(path).unwrap() == before,
            "file {n} was written to"
        );
        let expected = expected["charts"].as_array().unwrap();
        assert_eq!(again.charts.len(), expected.len(), "file {n}");
        for (chart, e) in again.charts.iter().zip(expected) {
            total += 1;
            let at = format!("file {n}, chart {}", chart.id);
            assert_eq!(serde_json::json!(chart.id), e["id"], "{at}");
            assert_eq!(serde_json::json!(chart.bases), e["bases"], "{at}");
            assert_eq!(serde_json::json!(chart.kind), e["kind"], "{at}");
            let input = chart.spec().unwrap().event;
            let near = |a: f64, key: &str, limit: f64| {
                assert!((a - e[key].as_f64().unwrap()).abs() < limit, "{at}: {key}");
            };
            near(input.jd_ut, "jd", 1e-8);
            near(input.latitude, "lat", 1e-9);
            near(input.longitude, "lon", 1e-9);
            let time = &chart.draft.time;
            assert_eq!(serde_json::json!(time.offset_seconds), e["offset"], "{at}");
            let c = time.local;
            let clock = format!(
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
                c.year, c.month, c.day, c.hour, c.minute, c.second
            );
            assert!(clock == e["clock"], "{at}: the clock differs");
        }
        for note in &found.notes {
            println!("file {n}, chart {}: {:?}", note.number, note.reason);
        }
    }
    println!("{} files, {total} charts", list.len());
}

#[test]
fn every_code_of_the_registry_is_known() {
    let progression = |way| ChartKind::FixedProgression { way };
    let direction = |way| ChartKind::FixedDirection { way };
    let on = |target, cusp| ChartKind::Thematic { target, cusp };
    let object = |body| ThematicTarget::Object { body };
    let mut expected = vec![
        ("2;;PR_1D1MM", progression(ProgressionWay::DayForMonth)),
        // The letter after the second digit is Cyrillic in Sotis.
        (
            "2;;PR_1D1\u{422}SUN",
            progression(ProgressionWay::DayForWeekSolarArc),
        ),
        ("2;;PR_MCSUN", progression(ProgressionWay::MidheavenBySun)),
        (
            "2;;PR_ARCMC;0.98564736629;1;0",
            ChartKind::ArcProgression {
                degrees: 0.985_647_366_29,
                life_amount: 1.0,
                life_unit: Period::TropicalYear,
            },
        ),
        (
            "3;;DR_PROFECT;0;;30",
            ChartKind::Profection {
                degrees: 30.0,
                period: Period::TropicalYear,
            },
        ),
        (
            "3;;DR_PROFECT;5",
            ChartKind::Profection {
                degrees: 1.0,
                period: Period::TropicalMonth,
            },
        ),
        ("3;;DR_ANTISS", direction(DirectionWay::Mirror)),
        ("1;;CANTIS", direction(DirectionWay::Contrantiscia)),
        ("4;;RT_FLUNAR", ChartKind::PhaseLunar),
        ("4;;RT_TNODE", ChartKind::NodeReturn { number: 0 }),
        ("4;;RT_TNODE;2", ChartKind::NodeReturn { number: 2 }),
        ("0;;PRENAT", ChartKind::PrenatalMirror),
    ];
    let with_base = expected.len();
    expected.extend([
        ("0;;DRAGON", ChartKind::Draconic),
        (
            "0;;BARESMA_ZO",
            ChartKind::Baresma {
                way: BaresmaWay::SignFromAries,
            },
        ),
        ("1;;ECLIPSE", ChartKind::Eclipse),
        ("0;;THEMATIC;0;0;", on(object(Body::Sun), 1)),
        ("0;;THEMATIC;11;4", on(object(Body::SouthNode), 5)),
        ("0;;THEMATIC;;9;3", on(ThematicTarget::Sign { sign: 3 }, 10)),
    ]);
    let mut charts = vec![birth()];
    charts.extend(expected.iter().map(|(init, _)| event(init)));
    // Neither, both, and a cusp and a period that do not exist.
    let unknown = [
        "0;;THEMATIC;;0;",
        "0;;THEMATIC;1;0;1",
        "0;;THEMATIC;1;12;",
        "3;;DR_PROFECT;12;;30",
        "2;;PR_SPBIA_PERON",
    ];
    charts.extend(unknown.map(event));

    let found = read(&file(&charts)).unwrap();
    assert_eq!(found.notes.len(), unknown.len());
    for set in [&found.set, &saved_and_read(&found.set)] {
        assert_eq!(set.charts.len(), expected.len() + 1);
        for (i, (chart, (init, kind))) in set.charts[1..].iter().zip(&expected).enumerate() {
            assert_eq!(chart.kind, *kind, "{init}");
            assert_eq!(chart.bases.len(), usize::from(i < with_base), "{init}");
            assert_eq!(chart.cross_orbs, kind.cross_orbs());
        }
    }
}
