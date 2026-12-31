use storage::{
    ChartGroup, MadeFrom, ObjectRules, PanelCharts, PanelContent, PanelFrame, PanelSide, Profile,
    ProfileEdit, ProfileScreen, ProfileSlot, StoreError,
};

fn slot(group: ChartGroup, made_from: Option<MadeFrom>) -> ProfileSlot {
    ProfileSlot {
        group,
        kind: None,
        made_from,
        objects: ObjectRules::default(),
    }
}

/// Birth, transit, a progression made from both, its mean with the birth.
fn profile() -> Profile {
    let made = MadeFrom::Source {
        base: 0,
        source: 1,
        skip: 0,
    };
    let screen = |title: &str| ProfileScreen {
        title: title.into(),
        width: 1000.0,
        height: 500.0,
        panels: Vec::new(),
    };
    Profile {
        name: "Проба".into(),
        description: String::new(),
        uses_open_charts: false,
        slots: vec![
            slot(ChartGroup::Natal, None),
            slot(ChartGroup::Transit, None),
            slot(ChartGroup::Progression, Some(made)),
            slot(
                ChartGroup::Mean,
                Some(MadeFrom::Members { slots: vec![0, 2] }),
            ),
        ],
        screens: vec![screen("А"), screen("Б"), screen("В")],
    }
}

fn after(profile: &Profile, edits: Vec<ProfileEdit>) -> Profile {
    edits
        .into_iter()
        .fold(profile.clone(), |p, edit| edit.apply(&p).unwrap())
}

fn frame(x: f64, y: f64, width: f64, height: f64) -> PanelFrame {
    PanelFrame {
        side: PanelSide::Free,
        x,
        y,
        width,
        height,
    }
}

fn add(content: PanelContent) -> ProfileEdit {
    ProfileEdit::AddPanel { screen: 0, content }
}

#[test]
fn a_new_chart_shifts_the_made_ones() {
    let mut old = after(&profile(), vec![add(PanelContent::Positions)]);
    old.screens[0].panels[0].charts = PanelCharts::Own {
        slots: vec![3, 1, 2],
    };
    let new = after(
        &old,
        vec![ProfileEdit::AddSlot {
            slot: slot(ChartGroup::Natal, None),
        }],
    );
    assert_eq!(new.chosen_count(), 3);
    let made = |p: &Profile, i: usize| p.slots[i].made_from.clone().unwrap();
    assert_eq!(
        made(&new, 3),
        MadeFrom::Source {
            base: 0,
            source: 1,
            skip: 0
        }
    );
    assert_eq!(made(&new, 4), MadeFrom::Members { slots: vec![0, 3] });
    assert_eq!(new.charts_of(0, 1), [4, 1, 3]);
    // Taking it away gives the old profile back.
    assert_eq!(after(&new, vec![ProfileEdit::RemoveSlot { slot: 2 }]), old);
}

#[test]
fn a_removed_chart_takes_what_is_made_from_it() {
    let mut old = after(&profile(), vec![add(PanelContent::Positions)]);
    old.screens[0].panels[0].charts = PanelCharts::Own {
        slots: vec![0, 1, 2, 3],
    };
    let new = after(&old, vec![ProfileEdit::RemoveSlot { slot: 1 }]);
    assert_eq!(new.slots, old.slots[..1]);
    assert_eq!(new.charts_of(0, 1), [0]);
    let last = ProfileEdit::RemoveSlot { slot: 0 }.apply(&new);
    assert!(matches!(last, Err(StoreError::BadProfile)));
}

#[test]
fn a_removed_panel_leaves_its_charts_to_those_that_used_them() {
    let mut old = after(
        &profile(),
        vec![
            add(PanelContent::Positions),
            add(PanelContent::Dignities),
            add(PanelContent::Antiscia),
        ],
    );
    let panels = &mut old.screens[0].panels;
    assert_eq!([panels[0].id, panels[1].id, panels[2].id], [1, 2, 3]);
    panels[0].charts = PanelCharts::Own { slots: vec![1] };
    panels[1].charts = PanelCharts::Of { panel: 1 };
    panels[2].charts = PanelCharts::Of { panel: 2 };
    let first = ProfileEdit::RemovePanel {
        screen: 0,
        panel: 1,
    };
    let new = after(&old, vec![first]);
    assert_eq!(new.charts_of(0, 2), [1]);
    assert_eq!(new.charts_of(0, 3), [1]);
}

#[test]
fn a_panel_stays_on_the_screen() {
    let old = after(&profile(), vec![add(PanelContent::Positions)]);
    let place = |frame| ProfileEdit::PlacePanel {
        screen: 0,
        panel: 1,
        frame,
    };
    let at = |f| after(&old, vec![place(f)]).screens[0].panels[0].frame;
    assert_eq!(
        at(frame(900.0, -50.0, 200.0, 100.0)),
        frame(800.0, 0.0, 200.0, 100.0)
    );
    assert_eq!(
        at(frame(0.0, 0.0, 1.0, 9000.0)),
        frame(0.0, 0.0, 30.0, 500.0)
    );
    let broken = place(frame(f64::NAN, 0.0, 1.0, 1.0)).apply(&old);
    assert!(matches!(broken, Err(StoreError::BadProfile)));
}

#[test]
fn panels_are_stretched_to_the_whole_screen() {
    let place = |panel, frame| ProfileEdit::PlacePanel {
        screen: 0,
        panel,
        frame,
    };
    let new = after(
        &profile(),
        vec![
            add(PanelContent::Positions),
            add(PanelContent::Dignities),
            place(1, frame(100.0, 50.0, 200.0, 200.0)),
            place(2, frame(300.0, 50.0, 200.0, 100.0)),
            ProfileEdit::FitScreen { screen: 0 },
        ],
    );
    let frames: Vec<_> = new.screens[0].panels.iter().map(|p| p.frame).collect();
    assert_eq!(frames[0], frame(0.0, 0.0, 500.0, 500.0));
    assert_eq!(frames[1], frame(500.0, 0.0, 500.0, 250.0));
    // An empty screen has nothing to stretch.
    let empty = after(&new, vec![ProfileEdit::FitScreen { screen: 1 }]);
    assert_eq!(empty, new);
}

#[test]
fn panels_lead_to_the_same_screens_after_changes() {
    let mut old = after(
        &profile(),
        vec![add(PanelContent::Positions), add(PanelContent::Dignities)],
    );
    old.screens[0].panels[0].leads_to = Some(1);
    old.screens[0].panels[1].leads_to = Some(2);
    let leads = |p: &Profile, screen: usize| -> Vec<Option<u32>> {
        p.screens[screen]
            .panels
            .iter()
            .map(|p| p.leads_to)
            .collect()
    };
    let removed = after(&old, vec![ProfileEdit::RemoveScreen { screen: 1 }]);
    assert_eq!(leads(&removed, 0), [None, Some(1)]);
    let swap = ProfileEdit::SwapScreens {
        first: 0,
        second: 1,
    };
    let swapped = after(&old, vec![swap]);
    assert_eq!(leads(&swapped, 1), [Some(0), Some(2)]);
}
