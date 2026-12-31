//! A screen profile: which charts it needs and which panels show them. The model says nothing
//! about looks, so any interface can use it. Rules of the original are in docs/stage-4-findings.md
//! of the project notes.

use std::path::Path;

use astro_core::{
    Body, Chart, ChartId, ChartKind, HouseSystem, OrbSet, PairMember, Period, ProgressionWay,
    Settings,
};
use serde::{Deserialize, Serialize};

use crate::file::{read_text, write_whole};
use crate::{ChartDraft, StoreError, kind_file};

const FORMAT: &str = "asterion-profile";
const VERSION: u32 = 1;
/// More than any profile of Sotis has. A damaged number must not become a million panels.
pub(crate) const MAX_ITEMS: usize = 200;

/// Kinds of charts a profile can ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartGroup {
    Natal,
    Transit,
    Progression,
    Direction,
    Return,
    Mean,
}

impl ChartGroup {
    pub fn of(kind: ChartKind) -> Self {
        match (kind, kind.orb_set()) {
            (ChartKind::Average | ChartKind::Composite, _) => Self::Mean,
            (_, OrbSet::Transit) => Self::Transit,
            (_, OrbSet::Progression) => Self::Progression,
            (_, OrbSet::Direction) => Self::Direction,
            (_, OrbSet::Return) => Self::Return,
            _ => Self::Natal,
        }
    }

    /// The kind of a new chart when the profile does not name one: the first in the list of the
    /// Moscow academy, which Sotis has as installed.
    pub fn usual_kind(self) -> ChartKind {
        self.listed_kind(0).unwrap_or(ChartKind::Natal)
    }

    /// Profiles of Sotis name the kinds of the charts they make by a row of that list.
    pub(crate) fn listed_kind(self, row: usize) -> Option<ChartKind> {
        use ProgressionWay as Way;
        let progression = |way| ChartKind::FixedProgression { way };
        let turn = |planet| ChartKind::Return { planet, skip: 0 };
        let list: &[ChartKind] = match self {
            Self::Natal => &[ChartKind::Natal],
            Self::Transit => &[ChartKind::Transit],
            Self::Progression => &[
                ChartKind::Rudhyar,
                progression(Way::DayForMonthSolarArc),
                progression(Way::DayForWeekSolarArc),
                progression(Way::MidheavenBySun),
                progression(Way::DayForYearSolarArc),
                progression(Way::SpbaaSlow),
            ],
            Self::Direction => &[ChartKind::Direction {
                degrees: 1.0,
                period: Period::TropicalYear,
            }],
            Self::Return => &[turn(Body::Sun), turn(Body::Moon)],
            Self::Mean => &[ChartKind::Average, ChartKind::Composite],
        };
        list.get(row).copied()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub name: String,
    pub description: String,
    /// Panels show whatever charts are open, the chosen one first, and the slots mean nothing.
    pub uses_open_charts: bool,
    /// The charts the user chooses, then those the profile makes from them. Panels refer to the
    /// places in this list.
    pub slots: Vec<ProfileSlot>,
    pub screens: Vec<ProfileScreen>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileSlot {
    pub group: ChartGroup,
    /// The kind a new chart gets. Nothing means the usual one of the group.
    #[serde(with = "optional_kind")]
    pub kind: Option<ChartKind>,
    /// Set for a chart that the profile makes itself.
    pub made_from: Option<MadeFrom>,
    pub objects: ObjectRules,
}

/// Where a chart made by the profile comes from. The numbers are places in the list of slots.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum MadeFrom {
    /// The clock time and the place of `source`, counted from `base`.
    Source { base: u32, source: u32, skip: i32 },
    /// The mean of several charts.
    Members { slots: Vec<u32> },
}

/// What the profile hides in one of its charts.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObjectRules {
    /// The only objects of the chart. Empty means all.
    pub only: Vec<PairMember>,
    pub hidden: Vec<PairMember>,
    /// Shown, but without aspects to other objects.
    pub no_aspects_from: Vec<PairMember>,
    /// Shown, but other objects have no aspects to them.
    pub no_aspects_to: Vec<PairMember>,
    pub house_system: Option<HouseSystem>,
}

/// A tab of the profile. Frames of the panels are in its units.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileScreen {
    pub title: String,
    pub width: f64,
    pub height: f64,
    pub panels: Vec<ProfilePanel>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfilePanel {
    /// Never repeated on one screen.
    pub id: u32,
    pub content: PanelContent,
    pub charts: PanelCharts,
    pub frame: PanelFrame,
    /// The screen that the panel offers to go to, by place.
    pub leads_to: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelFrame {
    pub side: PanelSide,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// A panel at a side of the screen takes its whole height, or its whole width at the top and the
/// bottom. The rest is laid out by the frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PanelSide {
    Free,
    Top,
    Bottom,
    Left,
    Right,
    Whole,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum PanelCharts {
    /// Places in the list of slots, the main chart first. Empty when the file names none.
    Own {
        slots: Vec<u32>,
    },
    /// Those of another panel of the screen.
    Of {
        panel: u32,
    },
    All,
}

/// Where the wheel starts, on its left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WheelStart {
    Aries,
    /// The ascendant of the inner chart.
    Ascendant,
    /// The ascendant of the active chart.
    ActiveAscendant,
    Taurus,
    /// A quarter from the midheaven of the inner chart.
    Midheaven,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Placement {
    Start,
    Center,
    End,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum PanelContent {
    Wheel {
        start: WheelStart,
        /// Houses of the active chart take equal parts of the wheel, whatever the start is.
        equal_houses: bool,
        /// By the place among the charts of the panel. What is not listed is shown.
        shown: Vec<bool>,
        /// The place of the chart whose houses count.
        active: u32,
        /// Buttons that show and hide charts are on the panel.
        has_switches: bool,
        harmonic: Option<f64>,
        hidden: Vec<PairMember>,
        without_aspects: Vec<PairMember>,
    },
    Positions,
    /// Aspects of the main chart to the second one, or inside a single one.
    Aspects {
        from_cusps: bool,
        to_cusps: bool,
        /// Empty means the usual objects.
        from: Vec<PairMember>,
        to: Vec<PairMember>,
    },
    Dignities,
    Antiscia,
    StarsAndPoints,
    HigherPlanets,
    Events,
    Ruler,
    Title,
    Label {
        text: String,
        horizontal: Placement,
        vertical: Placement,
        /// The name of the owner of the program instead of the text.
        owner: bool,
    },
    Image,
    Crosses,
    Status {
        table: u32,
    },
    Horary,
    /// A panel of a later stage.
    Unsupported {
        name: String,
    },
}

impl PanelContent {
    /// The most charts the panel can show.
    pub fn chart_limit(&self) -> usize {
        match self {
            Self::Label { .. } | Self::Unsupported { .. } => 0,
            Self::Wheel { .. } => 10,
            Self::Positions => 5,
            Self::Aspects { .. } | Self::Status { .. } => 2,
            Self::Title => usize::MAX,
            _ => 1,
        }
    }

    pub(crate) fn accepts(&self, group: ChartGroup) -> bool {
        !matches!(self, Self::Status { .. }) || group == ChartGroup::Natal
    }

    pub fn needs_chart(&self) -> bool {
        self.chart_limit() > 0
    }
}

impl Profile {
    /// The charts a panel shows, as places in the list of slots, the main one first. Empty when
    /// the profile does not say which.
    pub fn charts_of(&self, screen: usize, panel: u32) -> Vec<u32> {
        let Some(screen) = self.screens.get(screen) else {
            return Vec::new();
        };
        let find = |id: u32| screen.panels.iter().find(|p| p.id == id);
        let Some(shown) = find(panel) else {
            return Vec::new();
        };
        let mut from = shown;
        // A chain longer than the screen has panels goes in a circle.
        for _ in 0..screen.panels.len() {
            let slots = match &from.charts {
                PanelCharts::Own { slots } => slots.clone(),
                PanelCharts::All => (0..self.slots.len())
                    .map_while(|i| u32::try_from(i).ok())
                    .collect(),
                PanelCharts::Of { panel } => match find(*panel) {
                    Some(next) => {
                        from = next;
                        continue;
                    }
                    None => return Vec::new(),
                },
            };
            return slots
                .into_iter()
                .filter(|&s| {
                    let slot = self.slots.get(s as usize);
                    slot.is_some_and(|slot| shown.content.accepts(slot.group))
                })
                .take(shown.content.chart_limit())
                .collect();
        }
        Vec::new()
    }

    /// The charts the profile makes itself. `chosen` are the ones for the slots before them, in
    /// their order; the new charts are numbered from `first_id`.
    pub fn made_charts(
        &self,
        chosen: &[ChartDraft],
        first_id: ChartId,
        settings: &Settings,
    ) -> Result<Vec<ChartDraft>, StoreError> {
        let mut all = chosen.to_vec();
        for (id, slot) in (first_id..).zip(self.slots.iter().skip(chosen.len())) {
            let from = slot.made_from.as_ref().ok_or(StoreError::BadProfile)?;
            all.push(made_chart(id, slot, from, &all, settings).ok_or(StoreError::BadProfile)?);
        }
        Ok(all.split_off(chosen.len()))
    }

    /// Whether the profile shows anything of a chart.
    pub fn has_content(&self) -> bool {
        self.screens.iter().flat_map(|s| &s.panels).any(|p| {
            !matches!(
                p.content,
                PanelContent::Unsupported { .. }
                    | PanelContent::Status { .. }
                    | PanelContent::Label { .. }
                    | PanelContent::Image
                    | PanelContent::Title
            )
        })
    }

    /// Whether every number in the profile leads somewhere.
    pub fn check(&self) -> Result<(), StoreError> {
        let is_good = self.slots.len() <= MAX_ITEMS
            && !self.slots.is_empty()
            && !self.screens.is_empty()
            && self.screens.len() <= MAX_ITEMS
            && self
                .slots
                .iter()
                .enumerate()
                .all(|(i, s)| self.is_made(i, s))
            && self.screens.iter().all(|s| self.is_whole(s));
        if is_good {
            Ok(())
        } else {
            Err(StoreError::BadProfile)
        }
    }

    /// A made chart comes only from those before it, so there are no circles.
    fn is_made(&self, place: usize, slot: &ProfileSlot) -> bool {
        let before = |s: &u32| (*s as usize) < place;
        slot.kind.is_none_or(|k| kind_file::check(k).is_ok())
            && match &slot.made_from {
                None => true,
                Some(MadeFrom::Source { base, source, .. }) => before(base) && before(source),
                Some(MadeFrom::Members { slots }) => slots.len() >= 2 && slots.iter().all(before),
            }
    }

    fn is_whole(&self, screen: &ProfileScreen) -> bool {
        let size = |v: f64| v.is_finite() && v > 0.0 && v < 1e5;
        let place = |v: f64| v.is_finite() && v.abs() < 1e5;
        let ids: std::collections::HashSet<_> = screen.panels.iter().map(|p| p.id).collect();
        size(screen.width)
            && size(screen.height)
            && screen.panels.len() <= MAX_ITEMS
            && ids.len() == screen.panels.len()
            && screen.panels.iter().all(|p| {
                let f = &p.frame;
                let known = match &p.charts {
                    PanelCharts::Own { slots } => {
                        slots.iter().all(|&s| (s as usize) < self.slots.len())
                    }
                    _ => true,
                };
                known && size(f.width) && size(f.height) && place(f.x) && place(f.y)
            })
    }

    /// The file appears whole or not at all.
    pub fn write(&self, file: &Path) -> Result<(), StoreError> {
        self.check()?;
        let written = Written {
            format: FORMAT.into(),
            version: VERSION,
            profile: self.clone(),
        };
        write_whole(file, &serde_json::to_string_pretty(&written)?)
    }

    pub fn read(file: &Path) -> Result<Self, StoreError> {
        let text = read_text(file, StoreError::BadProfile)?;
        let header: Header = serde_json::from_str(&text).map_err(|_| StoreError::BadProfile)?;
        if header.format != FORMAT {
            return Err(StoreError::BadProfile);
        }
        if header.version > VERSION {
            return Err(StoreError::TooNew);
        }
        let read: Written = serde_json::from_str(&text).map_err(|_| StoreError::BadProfile)?;
        read.profile.check()?;
        Ok(read.profile)
    }
}

fn made_chart(
    id: ChartId,
    slot: &ProfileSlot,
    from: &MadeFrom,
    before: &[ChartDraft],
    settings: &Settings,
) -> Option<ChartDraft> {
    let kind = slot.kind.unwrap_or(slot.group.usual_kind());
    let (kind, model, source, bases) = match from {
        MadeFrom::Source { base, source, skip } => {
            let kind = match kind {
                ChartKind::Return { planet, .. } => ChartKind::Return {
                    planet,
                    skip: *skip,
                },
                other => other,
            };
            let model = before.get(*source as usize)?;
            let base = before.get(*base as usize)?.id;
            let bases = if kind.base_count().1 == 0 {
                vec![]
            } else {
                vec![base]
            };
            (kind, model, Some(model.id), bases)
        }
        MadeFrom::Members { slots } => {
            let bases: Option<Vec<_>> = slots
                .iter()
                .map(|&s| Some(before.get(s as usize)?.id))
                .collect();
            (kind, before.get(*slots.first()? as usize)?, None, bases?)
        }
    };
    let mut draft = model.draft.clone();
    draft.name.clear();
    draft.comment.clear();
    draft.settings = Settings {
        orbs: kind.inner_orbs(),
        ..settings.clone()
    };
    Some(ChartDraft {
        id,
        kind,
        bases,
        source,
        converse: false,
        draft,
        jd_ut: model.jd_ut,
        cross_orbs: kind.cross_orbs(),
    })
}

impl ObjectRules {
    /// The chart without what the profile hides. Lists name objects of Sotis; one that is empty
    /// changes nothing.
    /// `named` are the objects that a panel asks for itself; they matter only for those that
    /// charts do not usually show.
    pub fn apply(&self, chart: &mut Chart, named: &[PairMember]) {
        chart.show_extra(|body| {
            let object = PairMember::Body(body);
            self.only.contains(&object) || named.contains(&object)
        });
        let is_shown = |object: PairMember| {
            let listed = self.only.is_empty()
                || self.only.contains(&object)
                || !matches!(object, PairMember::Body(_));
            listed && !self.hidden.contains(&object)
        };
        chart
            .positions
            .retain(|p| is_shown(PairMember::Body(p.body)));
        chart
            .aspects
            .retain(|a| is_shown(a.first) && is_shown(a.second) && self.allows(a.first, a.second));
    }

    fn allows(&self, from: PairMember, to: PairMember) -> bool {
        !self.no_aspects_from.contains(&from) && !self.no_aspects_to.contains(&to)
    }
}

#[derive(Deserialize)]
struct Header {
    format: String,
    version: u32,
}

#[derive(Serialize, Deserialize)]
struct Written {
    format: String,
    version: u32,
    profile: Profile,
}

/// A kind is written the same way as in a set of charts.
pub(crate) mod optional_kind {
    use astro_core::ChartKind;
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use crate::kind_file;

    pub fn serialize<S: Serializer>(kind: &Option<ChartKind>, to: S) -> Result<S::Ok, S::Error> {
        kind.map(kind_file::write).serialize(to)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Option<ChartKind>, D::Error> {
        let value = Option::<serde_json::Value>::deserialize(from)?;
        value
            .map(|v| kind_file::read(&v).map_err(D::Error::custom))
            .transpose()
    }
}

/// An object by the name Sotis has for it. Nothing for those this program does not calculate.
pub(crate) fn object(code: &str) -> Option<PairMember> {
    let body = match code {
        "SUN" => Body::Sun,
        "MON" => Body::Moon,
        "MER" => Body::Mercury,
        "VEN" => Body::Venus,
        "MAR" => Body::Mars,
        "JUP" => Body::Jupiter,
        "SAT" => Body::Saturn,
        "URA" => Body::Uranus,
        "NEP" => Body::Neptune,
        "PLU" => Body::Pluto,
        "RAH" => Body::NorthNode,
        "KET" => Body::SouthNode,
        "LIL" => Body::Lilith,
        "SEL" => Body::Selena,
        "FORTUNE" => Body::Fortune,
        "ASC" => return Some(PairMember::Cusp(1)),
        "MC" => return Some(PairMember::Cusp(10)),
        _ => {
            let house = code.strip_prefix("HO")?.parse::<u8>().ok()?;
            return (house < 12).then_some(PairMember::Cusp(house + 1));
        }
    };
    Some(PairMember::Body(body))
}
