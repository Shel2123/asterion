//! Reading of `.scr`, the screen profiles of Sotis, with the `.ini` beside each of them. Nothing is
//! ever written in this format.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::Path;

use astro_core::{ChartKind, HouseSystem, PairMember};

use crate::StoreError;
use crate::ini::{Ini, decode};
use crate::profile::{
    ChartGroup, MAX_ITEMS, MadeFrom, ObjectRules, PanelCharts, PanelContent, PanelFrame, PanelSide,
    Placement, Profile, ProfilePanel, ProfileScreen, ProfileSlot, WheelStart, object,
};
use crate::smh::{Kind, kind_of};

/// The largest of the known files has 14 KB.
const MAX_SIZE: u64 = 4 << 20;
/// Between the settings of a panel.
const LINE: &str = "\u{2}\u{1}";

/// A profile made from a file of Sotis and everything in the file that is not in it.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedProfile {
    pub profile: Profile,
    pub notes: Vec<ProfileNote>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileNote {
    /// Nothing is known about this setting, so nothing is done with it.
    UnknownSetting { section: String, key: String },
    /// The setting is known, but its value is not.
    BadValue { section: String, key: String },
    /// The panel stays in its place without contents.
    UnsupportedPanel { screen: u32, name: String },
    /// The kind of a chart. The usual one of its group stands in.
    UnknownKind { slot: u32, title: String },
    /// This program does not calculate the object.
    UnknownObject { code: String },
    /// The file does not say which chart the panel shows.
    NoChart { screen: u32, panel: u32 },
}

impl Profile {
    /// Opens a profile of Sotis. Its name is the name of the file, as there.
    pub fn read_scr(file: &Path) -> Result<ImportedProfile, StoreError> {
        let scr = read_ini(file)?.ok_or(StoreError::BadProfile)?;
        // Without the second file every chart has the usual kind and shows everything.
        let beside = file.with_extension("ini");
        let ini = if beside.exists() {
            read_ini(&beside)?
        } else {
            None
        };
        let name = file.file_stem().unwrap_or_default().to_string_lossy();
        import(&scr, &ini.unwrap_or_else(|| Ini::parse("")), &name)
    }
}

fn read_ini(file: &Path) -> Result<Option<Ini>, StoreError> {
    if std::fs::metadata(file)?.len() > MAX_SIZE {
        return Err(StoreError::BadProfile);
    }
    Ok(decode(&std::fs::read(file)?).map(|text| Ini::parse(&text)))
}

fn import(scr: &Ini, ini: &Ini, name: &str) -> Result<ImportedProfile, StoreError> {
    let reader = Reader {
        scr: Source::new(scr),
        ini: Source::new(ini),
        notes: RefCell::default(),
    };
    // Sotis itself refuses a file without the time of its last change.
    let changed = reader.scr.whole("SCR", "LastUp").unwrap_or(0);
    let count = reader.scr.count("SCR", "ScrCnt");
    let (Some(count), true) = (count, changed != 0) else {
        return Err(StoreError::BadProfile);
    };
    let slots = reader.slots().ok_or(StoreError::BadProfile)?;
    let screens = (0..count)
        .map(|i| reader.screen(i, slots.len()))
        .collect::<Option<Vec<_>>>()
        .ok_or(StoreError::BadProfile)?;
    // Sotis shows the name of the file; the one inside is a leftover of copying.
    let _ = reader.scr.get("SCR", "Name");
    let _ = reader.scr.get("SCR", "ResName");
    let profile = Profile {
        name: name.to_owned(),
        description: reader
            .scr
            .get("SCR", "Komm")
            .unwrap_or_default()
            .replace(LINE, "\n"),
        uses_open_charts: false,
        slots,
        screens,
    };
    profile.check()?;
    reader.note_panels_without_charts(&profile);
    reader.note_unknown();
    Ok(ImportedProfile {
        profile,
        notes: reader.notes.into_inner(),
    })
}

/// A file that remembers what was asked of it. The rest is unknown to this program.
struct Source<'a> {
    ini: &'a Ini,
    known: RefCell<HashSet<(String, String)>>,
}

impl<'a> Source<'a> {
    fn new(ini: &'a Ini) -> Self {
        Self {
            ini,
            known: RefCell::default(),
        }
    }

    fn get(&self, section: &str, key: &str) -> Option<&'a str> {
        let asked = (section.to_lowercase(), key.to_lowercase());
        self.known.borrow_mut().insert(asked);
        self.ini.get(section, key)
    }

    fn whole(&self, section: &str, key: &str) -> Option<i64> {
        self.get(section, key)?.parse().ok()
    }

    fn count(&self, section: &str, key: &str) -> Option<usize> {
        let count = usize::try_from(self.whole(section, key)?).ok()?;
        (1..=MAX_ITEMS).contains(&count).then_some(count)
    }

    fn is_read(&self, section: &str) -> bool {
        self.known.borrow().iter().any(|(s, _)| s == section)
    }

    fn unknown(&self) -> Vec<(String, String)> {
        let known = self.known.borrow();
        let mut unknown: Vec<_> = self
            .ini
            .sections()
            .flat_map(|s| self.ini.keys(s).map(move |k| (s.to_owned(), k.to_owned())))
            .filter(|pair| !known.contains(pair))
            .collect();
        unknown.sort();
        unknown
    }
}

/// The settings of one panel, `key=value` in one string.
struct Options {
    section: String,
    pairs: Vec<(String, String)>,
}

struct Reader<'a> {
    scr: Source<'a>,
    ini: Source<'a>,
    notes: RefCell<Vec<ProfileNote>>,
}

impl Reader<'_> {
    fn note(&self, note: ProfileNote) {
        let mut notes = self.notes.borrow_mut();
        if !notes.contains(&note) {
            notes.push(note);
        }
    }

    fn bad_value(&self, section: &str, key: &str) {
        self.note(ProfileNote::BadValue {
            section: section.to_owned(),
            key: key.to_owned(),
        });
    }

    fn note_unknown(&self) {
        // Sotis leaves the panels of a longer list in the file. Their number says how many count.
        let left = |section: &str| section.starts_with("cmp") && !self.scr.is_read(section);
        for (section, key) in self.scr.unknown() {
            if left(&section) {
                continue;
            }
            self.note(ProfileNote::UnknownSetting { section, key });
        }
        for (section, key) in self.ini.unknown() {
            // Kinds of charts that the profile does not have, left the same way.
            let is_kind = section == "type" || section.is_empty();
            if !is_kind {
                self.note(ProfileNote::UnknownSetting { section, key });
            }
        }
    }

    fn note_panels_without_charts(&self, profile: &Profile) {
        for (number, (index, screen)) in (1..).zip(profile.screens.iter().enumerate()) {
            for panel in &screen.panels {
                if panel.content.needs_chart() && profile.charts_of(index, panel.id).is_empty() {
                    self.note(ProfileNote::NoChart {
                        screen: number,
                        panel: panel.id,
                    });
                }
            }
        }
    }

    // Charts

    fn slots(&self) -> Option<Vec<ProfileSlot>> {
        let groups = |key| {
            let digits = self.scr.get("SCR", key).unwrap_or_default().chars();
            digits.map(group).collect::<Option<Vec<_>>>()
        };
        let chosen = groups("crds")?;
        // An empty list means the charts that are open; one birth is what Sotis itself falls back to.
        let chosen = if chosen.is_empty() {
            vec![ChartGroup::Natal]
        } else {
            chosen
        };
        let made = groups("virs")?;
        let mut slots: Vec<_> = (0..)
            .zip(&chosen)
            .map(|(i, &group)| self.slot(i, group, None))
            .collect();
        for (i, &group) in made.iter().enumerate() {
            let from = self.made_from(i, group)?;
            slots.push(self.slot(slots.len(), group, Some(from)));
        }
        Some(slots)
    }

    /// `base;source;skip`, and for a mean chart the list of its members. Places are from zero.
    fn made_from(&self, i: usize, group: ChartGroup) -> Option<MadeFrom> {
        let text = self.scr.get("SCR", &format!("VIR{i}"))?;
        let mut numbers = text.split(';').map(str::trim).filter(|n| !n.is_empty());
        if group == ChartGroup::Mean {
            let slots = numbers.map(|n| n.parse().ok()).collect::<Option<_>>()?;
            return Some(MadeFrom::Members { slots });
        }
        Some(MadeFrom::Source {
            base: numbers.next()?.parse().ok()?,
            source: numbers.next()?.parse().ok()?,
            skip: numbers
                .next()
                .map_or(Some(0), |n| n.parse::<i8>().ok())?
                .into(),
        })
    }

    fn slot(&self, i: usize, group: ChartGroup, made_from: Option<MadeFrom>) -> ProfileSlot {
        let kind = if made_from.is_some() {
            self.listed_kind(i, group)
        } else {
            // The file remembers kinds by the number of the chart, also of charts that stood there
            // before. A kind of another group would not suit the slot.
            self.named_kind(i)
                .filter(|&kind| ChartGroup::of(kind) == group)
        };
        ProfileSlot {
            group,
            kind,
            made_from,
            objects: self.rules(i),
        }
    }

    fn named_kind(&self, i: usize) -> Option<ChartKind> {
        // An empty name of the kind is written by older versions as a lone zero.
        let init = self
            .ini
            .get("type", &i.to_string())
            .filter(|t| t.contains(';'))?;
        match kind_of(init, 0) {
            Kind::Known(kind) => Some(kind),
            Kind::Unknown(title) => {
                let slot = u32::try_from(i + 1).unwrap_or(u32::MAX);
                self.note(ProfileNote::UnknownKind { slot, title });
                None
            }
        }
    }

    /// The row of the kind in the list of its group, `group-place`. The place is counted among the
    /// made charts.
    fn listed_kind(&self, i: usize, group: ChartGroup) -> Option<ChartKind> {
        let chosen = self.scr.get("SCR", "crds").map_or(0, str::len);
        let key = format!("{}-{}", group as u8, i.checked_sub(chosen)?);
        let row = self
            .ini
            .get("type", &key)
            .or_else(|| self.ini.get("", &key))?;
        let kind = row.parse().ok().and_then(|row| group.listed_kind(row));
        if kind.is_none() {
            self.bad_value("type", &key);
        }
        kind
    }

    fn rules(&self, i: usize) -> ObjectRules {
        let section = format!("crd{i}");
        let text = |key| self.ini.get(&section, key).unwrap_or_default();
        let system = self.ini.get(&section, "HSys");
        let house_system = system.and_then(|code| {
            let system = code.parse().ok().and_then(house_system);
            if system.is_none() {
                self.bad_value(&section, "HSys");
            }
            system
        });
        ObjectRules {
            only: self.objects(text("PlStr")),
            hidden: known_objects(text("Hide")),
            no_aspects_from: known_objects(text("AspOt")),
            no_aspects_to: known_objects(text("AspK")),
            house_system,
        }
    }

    /// Objects that are to be shown. One that this program does not have is missed.
    fn objects(&self, list: &str) -> Vec<PairMember> {
        for code in codes(list).filter(|code| object(code).is_none()) {
            self.note(ProfileNote::UnknownObject {
                code: code.to_owned(),
            });
        }
        known_objects(list)
    }

    // Screens

    fn unsupported(&self, screen: u32, name: &str) {
        self.note(ProfileNote::UnsupportedPanel {
            screen,
            name: name.to_owned(),
        });
    }

    fn screen(&self, i: usize, slots: usize) -> Option<ProfileScreen> {
        let section = format!("SCR{i}");
        let size = |key| {
            self.scr
                .whole(&section, key)
                .filter(|&v| v > 0)
                .map(|v| v as f64)
        };
        let count = self.scr.count(&section, "CmpCnt")?;
        let mut panels: Vec<ProfilePanel> = Vec::with_capacity(count);
        for j in 0..count {
            let mut panel = self.panel(i, j, slots)?;
            if panels.iter().any(|p| p.id == panel.id) {
                // References go to the first panel with the number, so the other one may change it.
                self.bad_value(&format!("CMP{i}-{j}"), "ID");
                panel.id = panels.iter().map(|p| p.id).max().unwrap_or(0) + 1000;
            }
            panels.push(panel);
        }
        Some(ProfileScreen {
            title: self
                .scr
                .get(&section, "Capt")
                .unwrap_or_default()
                .to_owned(),
            width: size("Width")?,
            height: size("Height")?,
            panels,
        })
    }

    fn panel(&self, i: usize, j: usize, slots: usize) -> Option<ProfilePanel> {
        let section = format!("CMP{i}-{j}");
        let number = |key| self.scr.whole(&section, key);
        let place = |key| number(key).unwrap_or(0) as f64;
        let size = |key| number(key).filter(|&v| v > 0).map(|v| v as f64);
        let screen = u32::try_from(i + 1).ok()?;
        let options = self.options(&section);
        let content = self.content(self.scr.get(&section, "Tip")?, &options, screen);
        // A number that is not a screen does nothing in Sotis.
        let leads_to = number("Jump")
            .and_then(|n| u32::try_from(n - 1).ok())
            .filter(|&n| {
                self.scr
                    .count("SCR", "ScrCnt")
                    .is_some_and(|all| (n as usize) < all)
            });
        Some(ProfilePanel {
            id: u32::try_from(number("ID")?).ok()?,
            content,
            charts: self.charts(&section, slots)?,
            frame: PanelFrame {
                side: self.side(&section),
                x: place("Left"),
                y: place("Top"),
                width: size("Width")?,
                height: size("Height")?,
            },
            leads_to,
        })
    }

    fn side(&self, section: &str) -> PanelSide {
        match self.scr.whole(section, "Align").unwrap_or(0) {
            0 => PanelSide::Free,
            1 => PanelSide::Top,
            2 => PanelSide::Bottom,
            3 => PanelSide::Left,
            4 => PanelSide::Right,
            5 => PanelSide::Whole,
            _ => {
                self.bad_value(section, "Align");
                PanelSide::Free
            }
        }
    }

    fn charts(&self, section: &str, slots: usize) -> Option<PanelCharts> {
        let own = self.scr.get(section, "Kols").unwrap_or("0");
        match self.scr.whole(section, "Prnt").unwrap_or(0) {
            0 => {}
            255 => return Some(PanelCharts::All),
            panel => {
                return Some(PanelCharts::Of {
                    panel: u32::try_from(panel).ok()?,
                });
            }
        }
        let slots = unpack_charts(own).filter(|list| list.iter().all(|&s| (s as usize) < slots));
        if slots.is_none() {
            self.bad_value(section, "Kols");
        }
        Some(PanelCharts::Own {
            slots: slots.unwrap_or_default(),
        })
    }

    fn options(&self, section: &str) -> Options {
        let text = self.scr.get(section, "Ini").unwrap_or_default();
        let pairs = text.split(LINE).filter_map(|line| line.split_once('='));
        Options {
            section: section.to_owned(),
            pairs: pairs
                .map(|(k, v)| (k.trim().to_lowercase(), v.to_owned()))
                .collect(),
        }
    }

    // Panels

    fn content(&self, name: &str, options: &Options, screen: u32) -> PanelContent {
        let o = Panel {
            reader: self,
            options,
            known: RefCell::default(),
        };
        let content = match name {
            "HOROSKOP" => o.wheel(),
            "STD_KOORD" => {
                // Where the column of names stands and which numbers follow: our table has all.
                o.skip(&["ToLeft", "Info"]);
                PanelContent::Positions
            }
            "STD_ASPTBL" => {
                o.skip(&["toRight"]);
                PanelContent::Aspects {
                    from_cusps: o.flag("OtTip", false),
                    to_cusps: o.flag("KTip", false),
                    from: o.objects("PlStr"),
                    to: o.objects("PlStr2"),
                }
            }
            "HORDOST" => PanelContent::Dignities,
            "HORANTIS" => PanelContent::Antiscia,
            "HORSTARS" => PanelContent::StarsAndPoints,
            "HORPLNS" => PanelContent::HigherPlanets,
            "HORLIST" => PanelContent::Events,
            "30GRAD" => {
                // The two planets chosen last, −1 for none.
                o.skip(&["pl1", "pl2"]);
                PanelContent::Ruler
            }
            "TITLE" => PanelContent::Title,
            "LABEL" => PanelContent::Label {
                text: o.get("Cap").unwrap_or_default().to_owned(),
                horizontal: o.placement("Hor", 2),
                vertical: o.placement("Ver", 2),
                owner: o.flag("Usr", false),
            },
            "IMAGE" => {
                o.skip(&["Hor", "Ver"]);
                PanelContent::Image
            }
            "STD_KREST" => PanelContent::Crosses,
            "STAT_TABL" => {
                self.unsupported(screen, name);
                PanelContent::Status {
                    table: o.small("Tab").unwrap_or(0).into(),
                }
            }
            "HORARY" => PanelContent::Horary,
            _ => {
                self.unsupported(screen, name);
                return PanelContent::Unsupported {
                    name: name.to_owned(),
                };
            }
        };
        o.note_unknown();
        content
    }
}

/// The settings of a panel that is being read.
struct Panel<'a> {
    reader: &'a Reader<'a>,
    options: &'a Options,
    known: RefCell<HashSet<String>>,
}

impl Panel<'_> {
    fn get(&self, key: &str) -> Option<&str> {
        let key = key.to_lowercase();
        let found = self.options.pairs.iter().find(|(k, _)| *k == key);
        self.known.borrow_mut().insert(key);
        found.map(|(_, v)| v.as_str()).filter(|v| !v.is_empty())
    }

    fn skip(&self, keys: &[&str]) {
        for key in keys {
            let _ = self.get(key);
        }
    }

    fn note_unknown(&self) {
        let known = self.known.borrow();
        for (key, _) in &self.options.pairs {
            if !known.contains(key) {
                self.reader.note(ProfileNote::UnknownSetting {
                    section: self.options.section.clone(),
                    key: key.clone(),
                });
            }
        }
    }

    fn small(&self, key: &str) -> Option<u8> {
        let text = self.get(key)?.trim();
        let number = text.parse().ok();
        if number.is_none() {
            self.reader.bad_value(&self.options.section, key);
        }
        number
    }

    fn flag(&self, key: &str, usual: bool) -> bool {
        self.get(key).map_or(usual, |v| v.trim() != "0")
    }

    fn objects(&self, key: &str) -> Vec<PairMember> {
        self.reader.objects(self.get(key).unwrap_or_default())
    }

    fn placement(&self, key: &str, usual: u8) -> Placement {
        match self.small(key).unwrap_or(usual) {
            0 => Placement::Start,
            1 => Placement::Center,
            _ => Placement::End,
        }
    }

    fn wheel(&self) -> PanelContent {
        // Where the round picture stands in a frame that is not square: ours is in the middle.
        self.skip(&["Hor", "Ver", "hoAspect"]);
        let start = match self.small("Oven").unwrap_or(1) {
            0 => WheelStart::Aries,
            2 => WheelStart::ActiveAscendant,
            3 => WheelStart::Taurus,
            4 => WheelStart::Midheaven,
            _ => WheelStart::Ascendant,
        };
        let harmonic = self
            .get("Harm")
            .and_then(|v| v.trim().replace(',', ".").parse().ok());
        PanelContent::Wheel {
            start,
            equal_houses: self.flag("Prop", false),
            shown: self
                .get("Viss")
                .unwrap_or_default()
                .trim()
                .chars()
                .map(|c| c != '0')
                .collect(),
            active: self.small("ActN").unwrap_or(0).into(),
            has_switches: self.flag("Vis", false),
            harmonic: harmonic.filter(|h| self.flag("NeedHarm", true) && *h > 1.0),
            hidden: known_objects(self.get("noShow").unwrap_or_default()),
            without_aspects: known_objects(self.get("noAspect").unwrap_or_default()),
        }
    }
}

pub(crate) fn codes(list: &str) -> impl Iterator<Item = &str> {
    list.split(';').map(str::trim).filter(|c| !c.is_empty())
}

/// For lists of what is not shown: an object that this program does not have is not shown anyway.
fn known_objects(list: &str) -> Vec<PairMember> {
    codes(list).filter_map(object).collect()
}

fn group(digit: char) -> Option<ChartGroup> {
    Some(match digit {
        '0' => ChartGroup::Natal,
        '1' => ChartGroup::Transit,
        '2' => ChartGroup::Progression,
        '3' => ChartGroup::Direction,
        '4' => ChartGroup::Return,
        '5' => ChartGroup::Mean,
        _ => return None,
    })
}

/// Places in the list of Sotis. The rest of it this program does not have yet.
/// The place in the list of house systems of Sotis.
pub(crate) fn house_system(place: u8) -> Option<HouseSystem> {
    Some(match place {
        0 => HouseSystem::Placidus,
        1 => HouseSystem::Koch,
        2 => HouseSystem::Campanus,
        3 => HouseSystem::Regiomontanus,
        4 => HouseSystem::Topocentric,
        5 => HouseSystem::Morinus,
        6 => HouseSystem::Meridian,
        9 => HouseSystem::Porphyry,
        10 => HouseSystem::Alcabitius,
        11 => HouseSystem::EqualMidheaven,
        13 => HouseSystem::Horizontal,
        15 => HouseSystem::Equal,
        16 => HouseSystem::WholeSign,
        _ => return None,
    })
}

/// A hexadecimal number: four bits with the place of the main chart in the list, then five bits for
/// every chart, its number from one and whether it is on. The main one comes first in the result.
fn unpack_charts(text: &str) -> Option<Vec<u32>> {
    let packed = u64::from_str_radix(text, 16).ok()?;
    let main = usize::try_from(packed & 0xF).ok()?;
    let mut fields = packed >> 4;
    let mut slots = Vec::new();
    // Every turn takes five bits of sixty.
    while fields & 0x1F != 0 {
        slots.push(u32::try_from(fields & 0xF).ok()?.checked_sub(1)?);
        fields >>= 5;
    }
    if main < slots.len() {
        slots[..=main].rotate_right(1);
    }
    Some(slots)
}
