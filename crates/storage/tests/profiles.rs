//! Screen profiles: our own files and those of Sotis. The profile here is made up; the real ones
//! are checked only where they are, by `SOTIS_PROFILES`.

use std::collections::BTreeMap;
use std::path::Path;

use astro_core::{Body, ChartKind, HouseSystem, PairMember, Settings};
use storage::{
    ChartDraft, ChartGroup, ClientDraft, ImportedProfile, MadeFrom, PanelCharts, PanelContent,
    PanelSide, Place, Placement, Profile, ProfileFolder, ProfileNote, ProfileOrigin, Sex,
    StoreError, TimeChoice, WheelStart,
};

const SCREENS: &str = "\
[SCR]\ncrds=01\nvirs=45\nVIR0=0;1;-1\nVIR1=0;1;\nLastUp=5\nScrCnt=2\nKomm=раз\u{2}\u{1}два\n
[SCR0]\nWidth=1000\nHeight=600\nCapt=Круг\nCmpCnt=5\n
[CMP0-0]\nTip=HOROSKOP\nID=1\nKols=2711\nWidth=500\nHeight=600\nAlign=3\nJump=2\n\
Ini=Oven=2\u{2}\u{1}Viss=01\u{2}\u{1}ActN=1\u{2}\u{1}Prop=1\u{2}\u{1}\n
[CMP0-1]\nTip=STD_ASPTBL\nID=2\nKols=110\nPrnt=1\nLeft=500\nTop=-3\nWidth=200\nHeight=300\nJump=68\n\
Ini=KTip=1\u{2}\u{1}PlStr=SUN;LIL;XYZ;\u{2}\u{1}New=7\u{2}\u{1}\n
[CMP0-2]\nTip=HORDOST\nID=3\nKols=0\nPrnt=2\nWidth=10\nHeight=10\n
[CMP0-3]\nTip=LABEL\nID=4\nKols=0\nWidth=10\nHeight=10\nIni=Cap=Натал = 1\u{2}\u{1}Hor=1\u{2}\u{1}\n
[CMP0-4]\nTip=STAT_TABL\nID=5\nPrnt=255\nWidth=10\nHeight=10\nIni=Tab=9\u{2}\u{1}\n
[SCR1]\nWidth=100\nHeight=100\nCmpCnt=3\n
[CMP1-0]\nTip=STD_KOORD\nID=1\nKols=0\nWidth=10\nHeight=10\n
[CMP1-1]\nTip=MATRIX\nID=2\nKols=110\nWidth=10\nHeight=10\n
[CMP1-2]\nTip=TITLE\nID=3\nPrnt=3\nWidth=10\nHeight=10\n";

const CHARTS: &str = "[type]\n0=0;Натал;NATAL\n1=1;Своя;NEW\n4-0=1\n
[crd0]\nHide=HO0;FORTUNE;\nHSys=3\n[crd1]\nPlStr=SUN;MON;\nAspOt=RAH;\nAspK=KET;\nMore=1\n";

fn read(scr: &str) -> Result<ImportedProfile, StoreError> {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("Проба.scr");
    std::fs::write(&file, scr).unwrap();
    std::fs::write(file.with_extension("ini"), CHARTS).unwrap();
    Profile::read_scr(&file)
}

fn body(body: Body) -> PairMember {
    PairMember::Body(body)
}

#[test]
fn a_profile_of_sotis_is_read_by_its_rules() {
    let profile = read(SCREENS).unwrap().profile;
    assert_eq!(
        (&*profile.name, &*profile.description),
        ("Проба", "раз\nдва")
    );
    let groups: Vec<_> = profile.slots.iter().map(|s| s.group).collect();
    use ChartGroup::{Mean, Natal, Return, Transit};
    assert_eq!(groups, [Natal, Transit, Return, Mean]);
    let made: Vec<_> = profile.slots.iter().map(|s| s.made_from.clone()).collect();
    let solar = MadeFrom::Source {
        base: 0,
        source: 1,
        skip: -1,
    };
    let mean = MadeFrom::Members { slots: vec![0, 1] };
    assert_eq!(made, [None, None, Some(solar), Some(mean)]);
    assert_eq!(profile.slots[0].kind, Some(ChartKind::Natal));
    assert_eq!(profile.slots[1].kind, None);
    let lunar = ChartKind::Return {
        planet: Body::Moon,
        skip: 0,
    };
    assert_eq!(profile.slots[2].kind, Some(lunar));

    let [birth, now] = [&profile.slots[0].objects, &profile.slots[1].objects];
    assert_eq!(birth.hidden, [PairMember::Cusp(1), body(Body::Fortune)]);
    assert_eq!(birth.house_system, Some(HouseSystem::Regiomontanus));
    assert_eq!(now.only, [body(Body::Sun), body(Body::Moon)]);
    assert_eq!(now.no_aspects_from, [body(Body::NorthNode)]);
    assert_eq!(now.no_aspects_to, [body(Body::SouthNode)]);

    let panels = &profile.screens[0].panels;
    assert_eq!(
        (panels[0].frame.side, panels[0].leads_to),
        (PanelSide::Left, Some(1))
    );
    assert_eq!((panels[1].frame.y, panels[1].leads_to), (-3.0, None));
    assert_eq!(panels[1].charts, PanelCharts::Of { panel: 1 });
    let PanelContent::Wheel {
        start,
        equal_houses,
        shown,
        active,
        ..
    } = &panels[0].content
    else {
        panic!("{:?}", panels[0].content);
    };
    assert_eq!(
        (*start, *equal_houses, *active),
        (WheelStart::ActiveAscendant, true, 1)
    );
    assert_eq!(*shown, [false, true]);
    let label = PanelContent::Label {
        text: "Натал = 1".into(),
        horizontal: Placement::Center,
        vertical: Placement::End,
        owner: false,
    };
    assert_eq!(panels[3].content, label);
}

#[test]
fn a_panel_finds_its_charts() {
    let profile = read(SCREENS).unwrap().profile;
    // 0x2711 is the first and the third chart, the third is the main one.
    assert_eq!(profile.charts_of(0, 1), [2, 0]);
    // Taken from the wheel, whatever its own list says; a table of dignities has room for one.
    assert_eq!(profile.charts_of(0, 2), [2, 0]);
    assert_eq!(profile.charts_of(0, 3), [2]);
    assert!(profile.charts_of(0, 4).is_empty());
    // All the charts of the profile, but this table is only for births.
    assert_eq!(profile.charts_of(0, 5), [0]);
    assert!(profile.charts_of(1, 1).is_empty());
    // A panel that refers to itself.
    assert!(profile.charts_of(1, 3).is_empty());
    assert!(profile.charts_of(7, 1).is_empty() && profile.charts_of(0, 77).is_empty());
}

#[test]
fn everything_left_out_is_reported() {
    let unknown = |section: &str, key: &str| ProfileNote::UnknownSetting {
        section: section.into(),
        key: key.into(),
    };
    assert_eq!(
        read(SCREENS).unwrap().notes,
        [
            ProfileNote::UnknownKind {
                slot: 2,
                title: "Своя".into()
            },
            ProfileNote::UnknownObject { code: "XYZ".into() },
            unknown("CMP0-1", "new"),
            ProfileNote::UnsupportedPanel {
                screen: 1,
                name: "STAT_TABL".into()
            },
            ProfileNote::UnsupportedPanel {
                screen: 2,
                name: "MATRIX".into()
            },
            ProfileNote::NoChart {
                screen: 2,
                panel: 1
            },
            ProfileNote::NoChart {
                screen: 2,
                panel: 3
            },
            unknown("crd1", "more"),
        ]
    );
}

#[test]
fn a_damaged_profile_is_refused() {
    let edits = [
        ("LastUp=5", "LastUp=0"),
        ("ScrCnt=2", "ScrCnt=3"),
        ("ScrCnt=2", "ScrCnt=2000000"),
        ("CmpCnt=5", "CmpCnt=6"),
        ("crds=01", "crds=0x"),
        ("VIR0=0;1;-1", "VIR0=0;7;-1"),
        ("VIR1=0;1;", "VIR1=0;3;"),
        ("Width=1000", "Width=-1"),
        ("Tip=HORDOST", "Tap=HORDOST"),
    ];
    for (from, to) in edits {
        let result = read(&SCREENS.replacen(from, to, 1));
        assert!(
            matches!(result, Err(StoreError::BadProfile)),
            "{to}: {result:?}"
        );
    }
    assert!(matches!(read("ничего"), Err(StoreError::BadProfile)));
    // A list of charts that leads nowhere spoils one panel only.
    let found = read(&SCREENS.replacen("Kols=2711", "Kols=2F11", 1)).unwrap();
    assert!(found.profile.charts_of(0, 1).is_empty());
    let bad = ProfileNote::BadValue {
        section: "CMP0-0".into(),
        key: "Kols".into(),
    };
    assert!(found.notes.contains(&bad));
}

#[test]
fn our_own_file_loses_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("Проба.json");
    let profile = read(SCREENS).unwrap().profile;
    profile.write(&file).unwrap();
    assert_eq!(Profile::read(&file).unwrap(), profile);

    let text = std::fs::read_to_string(&file).unwrap();
    let with = |from: &str, to: &str| {
        assert!(text.contains(from), "{from}");
        std::fs::write(&file, text.replacen(from, to, 1)).unwrap();
        Profile::read(&file)
    };
    assert!(matches!(
        with("\"version\": 1", "\"version\": 2"),
        Err(StoreError::TooNew)
    ));
    assert!(matches!(
        with("\"id\": 2", "\"id\": 1"),
        Err(StoreError::BadProfile)
    ));
    assert!(matches!(
        with("\"group\"", "\"grup\""),
        Err(StoreError::BadProfile)
    ));
}

#[test]
fn profiles_of_sotis_and_own_ones_lie_apart() {
    let dir = tempfile::tempdir().unwrap();
    let sotis = dir.path().join("Sotis 3.11/scr");
    std::fs::create_dir_all(&sotis).unwrap();
    std::fs::write(sotis.join("Две.scr"), SCREENS).unwrap();
    std::fs::write(sotis.join("Битый.scr"), "[SCR]").unwrap();
    let folder = ProfileFolder::new(dir.path().join("profiles"));
    assert!(folder.list().unwrap().profiles.is_empty());

    // The folder of the program will do as well as the one with the profiles.
    let taken = folder
        .take_from_sotis(&dir.path().join("Sotis 3.11"))
        .unwrap();
    let damaged: Vec<_> = taken.iter().map(|t| (&*t.name, t.is_damaged)).collect();
    assert_eq!(damaged, [("Битый", true), ("Две", false)]);

    let mut own = folder.list().unwrap().profiles[0].profile.clone();
    own.description = "моё".into();
    folder.save_own(&own).unwrap();
    folder.take_from_sotis(&sotis).unwrap();
    let origins = |list: Vec<storage::SavedProfile>| -> Vec<_> {
        list.into_iter()
            .map(|p| (p.origin, p.profile.description))
            .collect()
    };
    let all = origins(folder.list().unwrap().profiles);
    let sotis_text = "раз\nдва".to_owned();
    assert_eq!(
        all,
        [
            (ProfileOrigin::Own, "моё".into()),
            (ProfileOrigin::Sotis, sotis_text)
        ]
    );

    // A name cannot lead out of the folder.
    own.name = "../../вне".into();
    folder.save_own(&own).unwrap();
    assert!(!dir.path().join("вне.json").exists());
    folder.delete_own("../../вне").unwrap();
    folder.delete_own("Две").unwrap();
    assert_eq!(folder.list().unwrap().profiles.len(), 1);
    assert!(matches!(
        folder.take_from_sotis(dir.path()),
        Err(StoreError::NoProfiles)
    ));
}

#[test]
fn a_profile_makes_its_charts_from_the_chosen_ones() {
    let profile = read(SCREENS).unwrap().profile;
    let zones = geo_time::Zones::default();
    let chosen = [
        chart(4, ChartKind::Natal, &[]),
        chart(9, ChartKind::Transit, &[4]),
    ];
    let made = profile
        .made_charts(&chosen, 20, &Settings::default())
        .unwrap();
    let moon = ChartKind::Return {
        planet: Body::Moon,
        skip: -1,
    };
    assert_eq!(
        (made[0].id, made[0].kind, made[0].source),
        (20, moon, Some(9))
    );
    assert_eq!(made[0].bases, [4]);
    assert_eq!(made[0].draft.time, chosen[1].draft.time);
    assert_eq!(
        (made[1].kind, &made[1].bases[..]),
        (ChartKind::Average, &[4, 9][..])
    );
    let mut all = [&chosen[..], &made].concat();
    all[1].draft.time.local.day = 3;
    storage::follow_sources(&mut all, &zones).unwrap();
    assert_eq!(all[2].draft.time.local.day, 3);
    // Not enough charts to make anything from.
    assert!(
        profile
            .made_charts(&chosen[..1], 20, &Settings::default())
            .is_err()
    );
}

fn chart(id: u32, kind: ChartKind, bases: &[u32]) -> ChartDraft {
    ChartDraft {
        id,
        kind,
        bases: bases.to_vec(),
        source: None,
        converse: false,
        draft: ClientDraft {
            name: format!("Карта {id}"),
            sex: Sex::Female,
            comment: String::new(),
            time: TimeChoice {
                local: geo_time::Civil {
                    year: 2000,
                    month: 1,
                    day: id as i8,
                    hour: 12,
                    minute: 0,
                    second: 0,
                },
                zone: None,
                offset_seconds: 0,
            },
            place: Place {
                name: "Точка".into(),
                latitude: 10.0,
                longitude: 20.0,
            },
            settings: Settings::default(),
        },
        jd_ut: None,
        cross_orbs: kind.cross_orbs(),
    }
}

/// `SOTIS_PROFILES=<folder scr> cargo test -p storage --test profiles -- --ignored --nocapture`
/// writes what was read to `SOTIS_PROFILES_OUT` for the separate script to compare.
#[test]
#[ignore = "needs the profiles of Sotis"]
fn every_profile_of_sotis_opens() {
    let folder = std::env::var("SOTIS_PROFILES").unwrap();
    let mut all = BTreeMap::new();
    for entry in std::fs::read_dir(Path::new(&folder)).unwrap() {
        let file = entry.unwrap().path();
        if file.extension().is_none_or(|e| e != "scr") {
            continue;
        }
        let found = Profile::read_scr(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        let charts: Vec<Vec<_>> = (0..found.profile.screens.len())
            .map(|i| {
                let panels = &found.profile.screens[i].panels;
                panels
                    .iter()
                    .map(|p| found.profile.charts_of(i, p.id))
                    .collect()
            })
            .collect();
        let notes: Vec<_> = found.notes.iter().map(|n| format!("{n:?}")).collect();
        let value = serde_json::json!({
            "profile": found.profile, "charts": charts, "notes": notes,
        });
        all.insert(found.profile.name.clone(), value);
    }
    assert!(!all.is_empty());
    let out = std::env::var("SOTIS_PROFILES_OUT").unwrap();
    std::fs::write(out, serde_json::to_string_pretty(&all).unwrap()).unwrap();
    println!("{} profiles", all.len());
}
