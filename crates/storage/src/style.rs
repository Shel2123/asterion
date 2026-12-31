//! Styles of the schools: how charts are calculated and which orbs they have. A style never changes
//! the charts themselves. It lies over their settings while it is chosen, so without it every chart
//! is exactly what it was. docs/stage-4-findings.md describes the files of Sotis.

use std::path::Path;

use astro_core::{
    AspectOrbs, ChartKind, HouseSystem, NodeKind, ORB_SLOTS, OrbRule, OrbScheme, OrbSet,
    PairMember, Settings, Zodiac,
};
use serde::{Deserialize, Serialize};

use crate::file::{read_text, write_whole};
use crate::ini::{Ini, decode};
use crate::profile::{ChartGroup, object, optional_kind};
use crate::scr::{codes, house_system};
use crate::smh::{Kind, kind_of};
use crate::{ChartDraft, StoreError};

const FORMAT: &str = "asterion-style";
const VERSION: u32 = 1;
const MAX_SIZE: u64 = 1 << 20;
/// Sotis has seven files of orbs for a style, in this order.
const ORB_SETS: [OrbSet; 7] = [
    OrbSet::Natal,
    OrbSet::Transit,
    OrbSet::Progression,
    OrbSet::Direction,
    OrbSet::Return,
    OrbSet::Composite,
    OrbSet::Synastry,
];

/// What a style may set and a user may set otherwise for one chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingField {
    Center,
    Positions,
    Node,
    HouseSystem,
    Zodiac,
    MajorAspects,
    /// Orbs inside the chart, with the rule for a pair.
    Orbs,
    CrossOrbs,
}

impl SettingField {
    const ALL: [Self; 8] = [
        Self::Center,
        Self::Positions,
        Self::Node,
        Self::HouseSystem,
        Self::Zodiac,
        Self::MajorAspects,
        Self::Orbs,
        Self::CrossOrbs,
    ];

    fn is_same(self, a: &ChartDraft, b: &ChartDraft) -> bool {
        let (x, y) = (&a.draft.settings, &b.draft.settings);
        match self {
            Self::Center => x.topocentric == y.topocentric,
            Self::Positions => x.true_positions == y.true_positions,
            Self::Node => x.node == y.node,
            Self::HouseSystem => x.house_system == y.house_system,
            Self::Zodiac => x.zodiac == y.zodiac,
            Self::MajorAspects => x.major_aspects_within_signs == y.major_aspects_within_signs,
            Self::Orbs => x.orbs == y.orbs,
            Self::CrossOrbs => a.cross_orbs == b.cross_orbs,
        }
    }

    fn copy(self, from: &ChartDraft, to: &mut ChartDraft) {
        let (x, y) = (&from.draft.settings, &mut to.draft.settings);
        match self {
            Self::Center => y.topocentric = x.topocentric,
            Self::Positions => y.true_positions = x.true_positions,
            Self::Node => y.node = x.node,
            Self::HouseSystem => y.house_system = x.house_system,
            Self::Zodiac => y.zodiac = x.zodiac,
            Self::MajorAspects => y.major_aspects_within_signs = x.major_aspects_within_signs,
            Self::Orbs => y.orbs = x.orbs.clone(),
            Self::CrossOrbs => to.cross_orbs = from.cross_orbs.clone(),
        }
    }
}

/// A kind of chart that the school uses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StyleKind {
    pub title: String,
    /// Nothing for a kind that this program does not have.
    #[serde(with = "optional_kind")]
    pub kind: Option<ChartKind>,
    /// Orbs of this kind alone. Usually those of its family hold.
    pub orbs: Option<OrbScheme>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Style {
    pub name: String,
    pub topocentric: bool,
    pub true_positions: bool,
    pub node: NodeKind,
    /// Nothing when the program does not have the system of the style; then the usual one holds.
    pub house_system: Option<HouseSystem>,
    pub zodiac: Zodiac,
    pub major_aspects_within_signs: bool,
    /// Inside a return the natal orbs hold.
    pub natal_orbs_in_returns: bool,
    /// Natal, transit, progression, direction, return, composite, synastry. Never fewer than seven.
    pub orbs: Vec<OrbScheme>,
    /// The planets that are shown. Empty for all of them.
    pub objects: Vec<PairMember>,
    pub kinds: Vec<StyleKind>,
    /// Names of the profiles that go with the style.
    pub profiles: Vec<String>,
}

/// What a style asks for and this program does not do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StyleNote {
    UnknownKind {
        title: String,
    },
    UnknownObject {
        code: String,
    },
    UnknownHouseSystem,
    /// There is no such file of orbs, so the usual ones hold.
    NoOrbs {
        file: String,
    },
    BadValue {
        key: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportedStyle {
    pub style: Style,
    pub notes: Vec<StyleNote>,
}

/// A chart with the settings it is really calculated by.
#[derive(Debug, Clone, PartialEq)]
pub struct StyledChart {
    pub chart: ChartDraft,
    /// The school has such charts. Always so without a style.
    pub is_in_style: bool,
}

/// What stays of an edit made while a style was chosen.
#[derive(Debug, Clone, PartialEq)]
pub struct EditedChart {
    pub chart: ChartDraft,
    /// Fields that the user has set for this chart.
    pub own: Vec<SettingField>,
}

impl Style {
    fn listed(&self, kind: ChartKind) -> Option<&StyleKind> {
        self.kinds
            .iter()
            .find(|k| k.kind.is_some_and(|k| is_same_kind(k, kind)))
    }

    /// Mean charts are in no list: Sotis has them in every style.
    pub fn has(&self, kind: ChartKind) -> bool {
        ChartGroup::of(kind) == ChartGroup::Mean || self.listed(kind).is_some()
    }

    fn orbs_of(&self, set: OrbSet) -> OrbScheme {
        let place = ORB_SETS.iter().position(|&s| s == set);
        place
            .and_then(|i| self.orbs.get(i))
            .cloned()
            .unwrap_or_else(|| set.scheme())
    }

    pub fn inner_orbs(&self, kind: ChartKind) -> OrbScheme {
        if let Some(own) = self.listed(kind).and_then(|k| k.orbs.clone()) {
            return own;
        }
        match kind.orb_set() {
            OrbSet::Return if self.natal_orbs_in_returns => self.orbs_of(OrbSet::Natal),
            set => self.orbs_of(set),
        }
    }

    pub fn cross_orbs(&self, kind: ChartKind) -> OrbScheme {
        if let Some(own) = self.listed(kind).and_then(|k| k.orbs.clone()) {
            return own;
        }
        match kind.orb_set() {
            OrbSet::Natal => self.orbs_of(OrbSet::Synastry),
            set => self.orbs_of(set),
        }
    }

    /// Puts the style over the settings of a chart, except what is the chart's own. A chart of a
    /// kind that the school does not have keeps its orbs.
    fn lay_over(&self, chart: &mut ChartDraft, own: &[SettingField]) {
        let mut styled = chart.clone();
        let settings = &mut styled.draft.settings;
        settings.topocentric = self.topocentric;
        settings.true_positions = self.true_positions;
        settings.node = self.node;
        settings.zodiac = self.zodiac;
        settings.major_aspects_within_signs = self.major_aspects_within_signs;
        if let Some(system) = self.house_system {
            settings.house_system = system;
        }
        if self.has(chart.kind) {
            settings.orbs = self.inner_orbs(chart.kind);
            styled.cross_orbs = self.cross_orbs(chart.kind);
        }
        for field in SettingField::ALL {
            if !own.contains(&field) {
                field.copy(&styled, chart);
            }
        }
    }

    pub fn write(&self, file: &Path) -> Result<(), StoreError> {
        let written = Written {
            format: FORMAT.into(),
            version: VERSION,
            style: self.clone(),
        };
        write_whole(file, &serde_json::to_string(&written)?)
    }

    pub fn read(file: &Path) -> Result<Self, StoreError> {
        let text = read_text(file, StoreError::BadStyle)?;
        let written: Written = serde_json::from_str(&text).map_err(|_| StoreError::BadStyle)?;
        let is_whole = written.style.orbs.len() == ORB_SETS.len();
        if written.format != FORMAT || written.version != VERSION || !is_whole {
            return Err(StoreError::BadStyle);
        }
        Ok(written.style)
    }
}

/// Which return it is does not make another kind of chart.
fn is_same_kind(a: ChartKind, b: ChartKind) -> bool {
    match (a, b) {
        (ChartKind::Return { planet: a, .. }, ChartKind::Return { planet: b, .. }) => a == b,
        (ChartKind::NodeReturn { .. }, ChartKind::NodeReturn { .. }) => true,
        _ => a == b,
    }
}

/// The chart with what a new one of this kind has by the user's general settings.
fn usual(chart: &ChartDraft, general: &Settings) -> ChartDraft {
    let mut usual = chart.clone();
    usual.draft.settings = general.clone();
    if chart.kind != ChartKind::Natal {
        usual.draft.settings.orbs = chart.kind.inner_orbs();
    }
    usual.cross_orbs = chart.kind.cross_orbs();
    usual
}

fn different(chart: &ChartDraft, general: &Settings) -> Vec<SettingField> {
    differences(chart, &usual(chart, general))
}

fn differences(a: &ChartDraft, b: &ChartDraft) -> Vec<SettingField> {
    let mut fields = SettingField::ALL.to_vec();
    fields.retain(|f| !f.is_same(a, b));
    fields
}

impl StyledChart {
    /// The order of importance: the chart as saved, the style, the profile of the screen, and what
    /// the user has set for this very chart. `own` is nothing when that was never written down;
    /// then all that differs from the general settings counts as the user's.
    pub fn new(
        mut chart: ChartDraft,
        own: Option<Vec<SettingField>>,
        general: &Settings,
        style: Option<&Style>,
        houses_of_profile: Option<HouseSystem>,
    ) -> Self {
        if style.is_none() && houses_of_profile.is_none() {
            return Self {
                chart,
                is_in_style: true,
            };
        }
        let own = own.unwrap_or_else(|| different(&chart, general));
        if let Some(style) = style {
            style.lay_over(&mut chart, &own);
        }
        if let Some(system) = houses_of_profile
            && !own.contains(&SettingField::HouseSystem)
        {
            chart.draft.settings.house_system = system;
        }
        let is_in_style = style.is_none_or(|s| s.has(chart.kind));
        Self { chart, is_in_style }
    }
}

impl EditedChart {
    /// The user saw `shown` and made `result` of it. Only what they changed goes into the chart;
    /// the rest of the settings stays as in `saved`, without the style.
    pub fn new(
        saved: &ChartDraft,
        own: Option<Vec<SettingField>>,
        general: &Settings,
        shown: &ChartDraft,
        mut result: ChartDraft,
    ) -> Self {
        let mut own = own.unwrap_or_else(|| different(saved, general));
        let changed = differences(&result, shown);
        let is_other_kind = result.kind != saved.kind;
        let usual = usual(&result, general);
        for field in SettingField::ALL {
            let is_of_kind = matches!(field, SettingField::Orbs | SettingField::CrossOrbs);
            if !changed.contains(&field) {
                field.copy(saved, &mut result);
            } else if is_other_kind && is_of_kind && field.is_same(&result, &usual) {
                // Another kind brings its own orbs. They are not a choice of the user.
                own.retain(|&f| f != field);
            } else if !own.contains(&field) {
                own.push(field);
            }
        }
        Self { chart: result, own }
    }
}

#[derive(Serialize, Deserialize)]
struct Written {
    format: String,
    version: u32,
    style: Style,
}

// Files of Sotis

impl Style {
    /// Reads `name.prf` with the files beside it. Those with orbs lie in the folder of the program.
    pub fn read_prf(file: &Path, program: &Path) -> Result<ImportedStyle, StoreError> {
        let main = read_ini(file)?.ok_or(StoreError::BadStyle)?;
        if !main.sections().any(|s| s == "asp") {
            return Err(StoreError::BadStyle);
        }
        let beside = |extension: &str| {
            let mut name = file.as_os_str().to_os_string();
            name.push(extension);
            std::path::PathBuf::from(name)
        };
        let mut reader = Reader {
            main,
            program,
            notes: Vec::new(),
        };
        let own_orbs = read_ini(&beside(".orbis"))?;
        let types = read_lines(&beside(".types"))?;
        let style = Style {
            name: crate::profile_folder::name_of(file),
            topocentric: reader.whole("cf_center", 0) == 1,
            true_positions: reader.whole("true_pos", 0) != 0,
            node: if reader.whole("true_node", 1) != 0 {
                NodeKind::True
            } else {
                NodeKind::Mean
            },
            house_system: reader.house_system(),
            zodiac: reader.zodiac(),
            major_aspects_within_signs: reader.whole("via_border", 1) != 0,
            natal_orbs_in_returns: reader.whole("solar_natal", 1) != 0,
            orbs: reader.orbs()?,
            objects: reader.objects(),
            kinds: reader.kinds(&types, own_orbs.as_ref())?,
            profiles: read_lines(&beside(".scr"))?
                .iter()
                .map(|name| name.strip_suffix(".scr").unwrap_or(name).to_owned())
                .collect(),
        };
        Ok(ImportedStyle {
            style,
            notes: reader.notes,
        })
    }
}

/// Nothing when there is no such file.
fn read_file(file: &Path) -> Result<Option<String>, StoreError> {
    match std::fs::metadata(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
        Ok(data) if data.len() > MAX_SIZE => return Err(StoreError::BadStyle),
        Ok(_) => {}
    }
    let bytes = std::fs::read(file)?;
    // Lists have no sections, so `decode` cannot tell them from something else.
    let text = decode(&bytes).or_else(|| String::from_utf8(bytes).ok());
    text.map(Some).ok_or(StoreError::BadStyle)
}

fn read_ini(file: &Path) -> Result<Option<Ini>, StoreError> {
    Ok(read_file(file)?.map(|text| Ini::parse(text.trim_start_matches('\u{FEFF}'))))
}

fn read_lines(file: &Path) -> Result<Vec<String>, StoreError> {
    let text = read_file(file)?.unwrap_or_default();
    let lines = text.trim_start_matches('\u{FEFF}').lines().map(str::trim);
    Ok(lines.filter(|l| !l.is_empty()).map(str::to_owned).collect())
}

struct Reader<'a> {
    main: Ini,
    program: &'a Path,
    notes: Vec<StyleNote>,
}

impl Reader<'_> {
    fn note(&mut self, note: StyleNote) {
        if !self.notes.contains(&note) {
            self.notes.push(note);
        }
    }

    /// `usual` is what Sotis itself takes when the key is not there.
    fn whole(&mut self, key: &str, usual: i64) -> i64 {
        let Some(text) = self.main.get("MAIN", key).filter(|t| !t.is_empty()) else {
            return usual;
        };
        let number = text.trim().parse().ok();
        if number.is_none() {
            self.note(StyleNote::BadValue { key: key.into() });
        }
        number.unwrap_or(usual)
    }

    fn house_system(&mut self) -> Option<HouseSystem> {
        let place = self.whole("hsys", 0);
        let system = u8::try_from(place).ok().and_then(house_system);
        if system.is_none() {
            self.note(StyleNote::UnknownHouseSystem);
        }
        system
    }

    fn zodiac(&mut self) -> Zodiac {
        // No style of Sotis has another one, so what the other numbers mean is not known.
        if self.whole("cf_zodiac", 0) != 0 {
            self.note(StyleNote::BadValue {
                key: "cf_zodiac".into(),
            });
        }
        Zodiac::Tropical
    }

    fn rule(&mut self) -> OrbRule {
        match self.whole("orbis_type", 1) {
            0 => OrbRule::HalfSum,
            1 => OrbRule::Larger,
            2 => OrbRule::Smaller,
            _ => {
                self.note(StyleNote::BadValue {
                    key: "orbis_type".into(),
                });
                OrbRule::Larger
            }
        }
    }

    fn orbs(&mut self) -> Result<Vec<OrbScheme>, StoreError> {
        let rule = self.rule();
        let mut schemes = Vec::with_capacity(ORB_SETS.len());
        for (i, set) in ORB_SETS.into_iter().enumerate() {
            let file = self.main.get("ASP", &i.to_string());
            let file = file.unwrap_or_default().to_owned();
            schemes.push(self.scheme(&file, rule)?.unwrap_or_else(|| OrbScheme {
                rule,
                ..set.scheme()
            }));
        }
        Ok(schemes)
    }

    fn scheme(&mut self, file: &str, rule: OrbRule) -> Result<Option<OrbScheme>, StoreError> {
        // A name with a path would lead out of the folder.
        let is_plain = !file.is_empty() && !file.contains(['/', '\\']);
        let ini = if is_plain {
            read_ini(&self.program.join(file))?
        } else {
            None
        };
        let scheme = ini.and_then(|ini| read_orbs(&ini, file, rule));
        if scheme.is_none() {
            self.note(StyleNote::NoOrbs { file: file.into() });
        }
        Ok(scheme)
    }

    fn objects(&mut self) -> Vec<PairMember> {
        let list = self.main.get("MAIN", "MainObj").unwrap_or_default();
        let list = list.to_owned();
        for code in codes(&list).filter(|c| object(c).is_none()) {
            self.note(StyleNote::UnknownObject { code: code.into() });
        }
        codes(&list).filter_map(object).collect()
    }

    /// Rows `group;title;code;numbers`. Orbs of one kind are under the number of its title.
    fn kinds(&mut self, rows: &[String], own: Option<&Ini>) -> Result<Vec<StyleKind>, StoreError> {
        let rule = self.rule();
        let mut kinds: Vec<StyleKind> = Vec::with_capacity(rows.len());
        for row in rows {
            let title = row.split(';').nth(1).unwrap_or_default().trim().to_owned();
            let kind = match kind_of(row, 0) {
                Kind::Known(kind) => Some(kind),
                Kind::Unknown(_) => {
                    self.note(StyleNote::UnknownKind {
                        title: title.clone(),
                    });
                    None
                }
            };
            if kinds.iter().any(|k| k.kind == kind && k.title == title) {
                continue;
            }
            let file = own.and_then(|ini| ini.get("MAIN", &title_number(&title).to_string()));
            let orbs = match file.filter(|f| !f.is_empty()) {
                Some(file) => self.scheme(file, rule)?,
                None => None,
            };
            kinds.push(StyleKind { title, kind, orbs });
        }
        Ok(kinds)
    }
}

/// One and the sum of the codes of the letters (0x7faa58 in Sotis).
fn title_number(title: &str) -> u32 {
    title.encode_utf16().fold(1, |sum, c| sum + u32::from(c))
}

/// Rows `angle=*;orb;…`, where a star turns the aspect on. An orb of two numbers is for aspects
/// that come together and that part.
fn read_orbs(ini: &Ini, file: &str, rule: OrbRule) -> Option<OrbScheme> {
    let mut aspects = Vec::new();
    for key in ini.keys("SET") {
        let Some(angle) = key.parse::<f64>().ok().filter(|a| *a >= 0.0) else {
            // Other settings and aspects by declination.
            continue;
        };
        let row = ini.get("SET", key)?;
        let mut fields = row.split(';').map(str::trim);
        if fields.next() != Some("*") {
            continue;
        }
        let (mut applying, mut separating) = ([0.0; ORB_SLOTS], [0.0; ORB_SLOTS]);
        for (i, field) in fields.take(ORB_SLOTS).enumerate() {
            let (first, second) = field.split_once('/').unwrap_or((field, field));
            applying[i] = orb(first)?;
            separating[i] = orb(second)?;
        }
        aspects.push(AspectOrbs {
            angle,
            applying,
            separating,
        });
    }
    // Sotis goes through its list of aspects, which is in the order of angles.
    aspects.sort_by(|a, b| a.angle.total_cmp(&b.angle));
    ini.get("SET", "Vers")?;
    Some(OrbScheme {
        name: file.strip_suffix(".arb").unwrap_or(file).to_owned(),
        rule,
        aspects,
    })
}

/// An empty field is a zero for Sotis.
fn orb(text: &str) -> Option<f64> {
    if text.is_empty() {
        return Some(0.0);
    }
    let value: f64 = text.replace(',', ".").parse().ok()?;
    (0.0..=180.0).contains(&value).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_have_the_numbers_of_sotis() {
        assert_eq!(title_number("ЗемлеТочки"), 10770);
        assert_eq!(title_number("1° в Год тропический"), 16536);
        assert_eq!(title_number("Возвращение Луны (Лунар)"), 21716);
    }

    #[test]
    fn orbs_are_read_with_the_parting_ones() {
        let ini =
            Ini::parse("[SET]\nVers=1\n180=*;17;10;5\n0=*;17/15;12;0,5\n30=;1;1;1\n-1=*;1;1;1\n");
        let orbs = read_orbs(&ini, "Own.arb", OrbRule::Smaller).unwrap();
        assert_eq!((orbs.name.as_str(), orbs.rule), ("Own", OrbRule::Smaller));
        let angles: Vec<_> = orbs.aspects.iter().map(|a| a.angle).collect();
        assert_eq!(angles, [0.0, 180.0]);
        assert_eq!(orbs.aspects[0].applying[..4], [17.0, 12.0, 0.5, 0.0]);
        assert_eq!(orbs.aspects[0].separating[..4], [15.0, 12.0, 0.5, 0.0]);
    }
}
