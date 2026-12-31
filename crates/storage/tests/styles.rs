//! Styles: what they change in a chart and what stays. The data are made up.

use std::path::Path;

use astro_core::{
    Body, ChartKind, ChartOutcome, Ephemeris, HouseSystem, NodeKind, OrbRule, OrbScheme, OrbSet,
    Period, Settings, calculate_set,
};
use geo_time::Civil;
use storage::{
    ChartDraft, ClientDraft, EditedChart, Place, SettingField, Sex, StoreError, Style, StyleFolder,
    StyleNote, StyledChart, TimeChoice, specs,
};

const PRF: &str = "\u{FEFF}[Main]\nhsys=3\ncf_center=0\ntrue_pos=0\ntrue_node=0\norbis_type=0\n\
    via_border=1\nsolar_natal=1\nMainObj=SUN;MON;CHI;\n\
    [ASP]\n0=Natal X.arb\n1=Transit X.arb\n2=Lost.arb\n";
const TYPES: &str = "0;Натал;NATAL\n1;Транзит;TRANSIT\n4;Соляр;0\n1;ЗемлеТочки;ZPOINT\n\
    0;Тема;THEMATIC;0;0\n";

fn orbs(orb: u8) -> String {
    format!(
        "[SET]\nVers=1\n0=*{}\n90=*{}\n",
        format!(";{orb}").repeat(16),
        format!(";{orb}").repeat(16)
    )
}

fn title_number(title: &str) -> u32 {
    title.chars().fold(1, |sum, c| sum + c as u32)
}

/// A folder of Sotis with one style.
fn program(folder: &Path) {
    let style = folder.join("style");
    std::fs::create_dir_all(&style).unwrap();
    let write = |name: &str, text: &str| std::fs::write(folder.join(name), text).unwrap();
    write("style/Школа Х..prf", PRF);
    write("style/Школа Х..prf.types", TYPES);
    write("style/Школа Х..prf.scr", "Horary.scr\r\nСвой.scr\r\n");
    let own = format!("[MAIN]\n{}=Theme.arb\n", title_number("Тема"));
    write("style/Школа Х..prf.orbis", &own);
    write("Natal X.arb", &orbs(3));
    write("Transit X.arb", &orbs(2));
    write("Theme.arb", &orbs(9));
}

fn style() -> (Style, Vec<StyleNote>) {
    let folder = tempfile::tempdir().unwrap();
    program(folder.path());
    let file = folder.path().join("style/Школа Х..prf");
    let found = Style::read_prf(&file, folder.path()).unwrap();
    (found.style, found.notes)
}

fn chart(id: u32, kind: ChartKind, bases: Vec<u32>) -> ChartDraft {
    let mut settings = Settings::default();
    if kind != ChartKind::Natal {
        settings.orbs = kind.inner_orbs();
    }
    ChartDraft {
        id,
        kind,
        bases,
        source: None,
        converse: false,
        draft: ClientDraft {
            name: String::new(),
            sex: Sex::Unspecified,
            comment: String::new(),
            time: TimeChoice {
                local: Civil {
                    year: 1990 + 7 * (id as i16 - 1),
                    month: 3,
                    day: 14,
                    hour: 5,
                    minute: 30,
                    second: 0,
                },
                zone: None,
                offset_seconds: 0,
            },
            place: Place {
                name: "Место".into(),
                latitude: 45.0,
                longitude: 30.0,
            },
            settings,
        },
        jd_ut: None,
        cross_orbs: kind.cross_orbs(),
    }
}

fn first_orb(orbs: &OrbScheme) -> f64 {
    orbs.aspects[0].applying[0]
}

const SOLAR: ChartKind = ChartKind::Return {
    planet: Body::Sun,
    skip: 1,
};

#[test]
fn a_style_of_sotis_is_read_with_its_files() {
    let (style, notes) = style();
    assert_eq!(style.name, "Школа Х.");
    assert_eq!(style.house_system, Some(HouseSystem::Regiomontanus));
    assert_eq!(style.node, NodeKind::Mean);
    assert!(!style.topocentric && !style.true_positions && style.major_aspects_within_signs);
    assert_eq!(style.profiles, ["Horary", "Свой"]);
    assert_eq!(style.objects.len(), 2);
    assert_eq!(first_orb(&style.inner_orbs(ChartKind::Natal)), 3.0);
    assert_eq!(style.inner_orbs(ChartKind::Natal).rule, OrbRule::HalfSum);
    // Inside a return the natal orbs hold, towards others its own.
    assert_eq!(first_orb(&style.inner_orbs(SOLAR)), 3.0);
    assert_eq!(style.cross_orbs(SOLAR).name, OrbSet::Return.scheme().name);
    assert_eq!(first_orb(&style.inner_orbs(ChartKind::Transit)), 2.0);
    let theme = style.kinds.last().unwrap().kind.unwrap();
    assert_eq!(first_orb(&style.inner_orbs(theme)), 9.0);
    assert!(style.has(SOLAR) && style.has(ChartKind::Composite) && !style.has(ChartKind::Rudhyar));
    let lost = |file: &str| StyleNote::NoOrbs { file: file.into() };
    assert_eq!(
        notes,
        [
            lost("Lost.arb"),
            lost(""),
            StyleNote::UnknownObject { code: "CHI".into() },
            StyleNote::UnknownKind {
                title: "ЗемлеТочки".into()
            },
        ]
    );
}

#[test]
fn a_style_leaves_what_the_user_has_set() {
    let (style, _) = style();
    let general = Settings::default();
    let styled =
        |c: &ChartDraft, own| StyledChart::new(c.clone(), own, &general, Some(&style), None).chart;
    let mut natal = chart(1, ChartKind::Natal, vec![]);
    let shown = styled(&natal, None);
    assert_eq!(
        shown.draft.settings.house_system,
        HouseSystem::Regiomontanus
    );
    assert!(!shown.draft.settings.topocentric);

    // It differs from the general settings, so the user has set it.
    natal.draft.settings.house_system = HouseSystem::Koch;
    let shown = styled(&natal, None);
    assert_eq!(shown.draft.settings.house_system, HouseSystem::Koch);
    assert!(!shown.draft.settings.topocentric);

    // A note says so even when the value is the usual one.
    let natal = chart(1, ChartKind::Natal, vec![]);
    let shown = styled(&natal, Some(vec![SettingField::Center]));
    assert!(shown.draft.settings.topocentric);
}

#[test]
fn a_kind_the_school_does_not_have_keeps_its_orbs() {
    let (style, _) = style();
    let before = chart(2, ChartKind::Rudhyar, vec![1]);
    let after = StyledChart::new(
        before.clone(),
        None,
        &Settings::default(),
        Some(&style),
        None,
    );
    assert!(!after.is_in_style);
    assert_eq!(after.chart.kind, before.kind);
    assert_eq!(after.chart.draft.settings.orbs, before.draft.settings.orbs);
    assert_eq!(after.chart.cross_orbs, before.cross_orbs);
}

#[test]
fn the_profile_is_stronger_than_the_style_and_weaker_than_the_user() {
    let (style, _) = style();
    let houses = |own| {
        let natal = chart(1, ChartKind::Natal, vec![]);
        let profile = Some(HouseSystem::Equal);
        StyledChart::new(natal, own, &Settings::default(), Some(&style), profile)
            .chart
            .draft
            .settings
            .house_system
    };
    assert_eq!(houses(None), HouseSystem::Equal);
    assert_eq!(
        houses(Some(vec![SettingField::HouseSystem])),
        HouseSystem::Placidus
    );
}

#[test]
fn an_edit_under_a_style_keeps_only_what_was_changed() {
    let (style, _) = style();
    let general = Settings::default();
    let saved = chart(1, ChartKind::Natal, vec![]);
    let shown = StyledChart::new(saved.clone(), None, &general, Some(&style), None).chart;
    let mut result = shown.clone();
    result.draft.name = "Новое имя".into();
    result.draft.settings.node = NodeKind::True;
    let edited = EditedChart::new(&saved, None, &general, &shown, result);
    assert_eq!(edited.own, [SettingField::Node]);
    assert_eq!(edited.chart.draft.name, "Новое имя");
    assert_eq!(edited.chart.draft.settings, saved.draft.settings);

    // Another kind has its own orbs, and they are not the user's choice.
    let mut result = shown.clone();
    result.kind = ChartKind::Transit;
    result.draft.settings.orbs = ChartKind::Transit.inner_orbs();
    result.cross_orbs = ChartKind::Transit.cross_orbs();
    let edited = EditedChart::new(&saved, None, &general, &shown, result);
    assert_eq!(edited.own, []);
    assert_eq!(
        edited.chart.draft.settings.orbs,
        ChartKind::Transit.inner_orbs()
    );
    assert!(edited.chart.draft.settings.topocentric);
}

#[test]
fn styles_are_kept_next_to_the_database() {
    let folder = tempfile::tempdir().unwrap();
    let styles = StyleFolder::new(folder.path().join("Styles"));
    assert!(styles.list().unwrap().styles.is_empty());
    assert!(matches!(
        styles.take_from_sotis(folder.path()),
        Err(StoreError::NoStyles)
    ));
    program(folder.path());
    std::fs::write(folder.path().join("style/Пусто.prf"), "что-то").unwrap();
    let taken = styles.take_from_sotis(folder.path()).unwrap();
    let damaged: Vec<_> = taken.iter().map(|t| t.is_damaged).collect();
    assert_eq!(damaged, [true, false]);
    std::fs::write(folder.path().join("Styles/Битый.json"), "{}").unwrap();
    let list = styles.list().unwrap();
    assert_eq!(list.styles, [style().0]);
    assert_eq!(list.damaged, ["Битый"]);
}

/// One chart of every family.
fn set() -> Vec<ChartDraft> {
    let direction = ChartKind::Direction {
        degrees: 1.0,
        period: Period::TropicalYear,
    };
    vec![
        chart(1, ChartKind::Natal, vec![]),
        chart(2, ChartKind::Natal, vec![]),
        chart(3, ChartKind::Transit, vec![1]),
        chart(4, ChartKind::Rudhyar, vec![1]),
        chart(5, direction, vec![1]),
        chart(6, SOLAR, vec![1]),
        chart(7, ChartKind::Composite, vec![1, 2]),
    ]
}

/// Goes through the real styles of the user's copy of Sotis.
/// `SOTIS=…/!SotisNew cargo test -p storage --test styles -- --ignored --nocapture`
#[test]
#[ignore = "needs a copy of Sotis"]
fn every_real_style_can_be_taken_off() {
    let program = std::env::var("SOTIS").expect("SOTIS");
    let folder = tempfile::tempdir().unwrap();
    let styles = StyleFolder::new(folder.path().join("Styles"));
    for style in styles.take_from_sotis(Path::new(&program)).unwrap() {
        assert!(!style.is_damaged, "{}", style.name);
        println!("{}: {:?}", style.name, style.notes);
    }
    let styles = styles.list().unwrap().styles;
    assert_eq!(styles.len(), 9);

    // The style of the academy is what the program has as installed.
    let academy = styles
        .iter()
        .find(|s| s.name.starts_with("Московская"))
        .unwrap();
    for (own, usual) in academy.orbs.iter().zip([
        OrbSet::Natal,
        OrbSet::Transit,
        OrbSet::Progression,
        OrbSet::Direction,
        OrbSet::Return,
        OrbSet::Composite,
        OrbSet::Synastry,
    ]) {
        assert_eq!(own, &usual.scheme());
    }

    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/ephe");
    let ephemeris = Ephemeris::open(&data).unwrap();
    let general = Settings::default();
    let numbers = |style: Option<&Style>| -> Vec<ChartOutcome> {
        let charts = set().into_iter();
        let charts: Vec<_> = charts
            .map(|c| StyledChart::new(c, None, &general, style, None).chart)
            .collect();
        calculate_set(&ephemeris, &specs(&charts).unwrap()).unwrap()
    };
    let before = numbers(None);
    let mut changed = 0;
    for style in &styles {
        let under = numbers(Some(style));
        assert!(
            under
                .iter()
                .all(|o| matches!(o, ChartOutcome::Ready { .. }))
        );
        changed += usize::from(under != before);
        assert_eq!(numbers(None), before, "{}", style.name);
    }
    println!("{changed} styles change the charts");
}
