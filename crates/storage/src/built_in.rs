//! The profiles this program comes with. They show whatever charts are open, so they suit any tab.

use crate::profile::{
    ChartGroup, ObjectRules, PanelCharts, PanelContent, PanelFrame, PanelSide, Profile,
    ProfilePanel, ProfileScreen, ProfileSlot, WheelStart,
};

/// The first one is the usual one.
pub fn built_in_profiles() -> Vec<Profile> {
    use PanelContent::{
        Antiscia, Crosses, Dignities, Events, HigherPlanets, Horary, Positions, Ruler,
        StarsAndPoints, Title,
    };
    let aspects = |to_cusps| PanelContent::Aspects {
        from_cusps: false,
        to_cusps,
        from: Vec::new(),
        to: Vec::new(),
    };
    let everything = screen(
        "Всё на одном экране",
        vec![
            (Positions, [0.0, 0.0, 330.0, 330.0]),
            (aspects(true), [0.0, 340.0, 330.0, 420.0]),
            (Title, [340.0, 0.0, 490.0, 112.0]),
            (Horary, [340.0, 120.0, 490.0, 532.0]),
            (Ruler, [340.0, 660.0, 490.0, 100.0]),
            (Dignities, [840.0, 0.0, 200.0, 250.0]),
            (Antiscia, [840.0, 258.0, 200.0, 250.0]),
            (StarsAndPoints, [840.0, 516.0, 200.0, 244.0]),
            (Events, [1050.0, 0.0, 300.0, 760.0]),
        ],
    );
    let wheel = screen(
        "Круг",
        vec![
            (Title, [0.0, 0.0, 950.0, 112.0]),
            (wheel(), [0.0, 120.0, 950.0, 640.0]),
            (Positions, [960.0, 0.0, 390.0, 760.0]),
        ],
    );
    let tables = screen(
        "Таблицы",
        vec![
            (Positions, [0.0, 0.0, 440.0, 440.0]),
            (Crosses, [0.0, 450.0, 440.0, 310.0]),
            (aspects(false), [450.0, 0.0, 440.0, 375.0]),
            (aspects(true), [450.0, 385.0, 440.0, 375.0]),
            (Dignities, [900.0, 0.0, 220.0, 375.0]),
            (HigherPlanets, [900.0, 385.0, 220.0, 375.0]),
            (Antiscia, [1130.0, 0.0, 220.0, 375.0]),
            (StarsAndPoints, [1130.0, 385.0, 220.0, 375.0]),
        ],
    );
    vec![
        profile("Хорар", "Все данные карты сразу.", vec![everything]),
        profile(
            "Круг и таблицы",
            "Крупный круг и таблицы на второй вкладке.",
            vec![wheel, tables],
        ),
    ]
}

fn profile(name: &str, description: &str, screens: Vec<ProfileScreen>) -> Profile {
    Profile {
        name: name.into(),
        description: description.into(),
        uses_open_charts: true,
        slots: vec![ProfileSlot {
            group: ChartGroup::Natal,
            kind: None,
            made_from: None,
            objects: ObjectRules::default(),
        }],
        screens,
    }
}

fn wheel() -> PanelContent {
    PanelContent::Wheel {
        start: WheelStart::Ascendant,
        equal_houses: false,
        shown: Vec::new(),
        active: 0,
        has_switches: true,
        harmonic: None,
        hidden: Vec::new(),
        without_aspects: Vec::new(),
    }
}

fn screen(title: &str, panels: Vec<(PanelContent, [f64; 4])>) -> ProfileScreen {
    let panels = (1..)
        .zip(panels)
        .map(|(id, (content, [x, y, width, height]))| ProfilePanel {
            id,
            content,
            charts: PanelCharts::All,
            frame: PanelFrame {
                side: PanelSide::Free,
                x,
                y,
                width,
                height,
            },
            leads_to: None,
        });
    ProfileScreen {
        title: title.into(),
        width: 1350.0,
        height: 760.0,
        panels: panels.collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_profile_is_whole() {
        for profile in built_in_profiles() {
            profile.check().unwrap();
        }
    }
}
