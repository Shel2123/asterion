//! Reading of `.smh`, the charts saved by Sotis. The rules are in docs/stage-3-findings.md of the
//! project notes. Nothing is ever written in this format.

use std::path::Path;

use astro_core::{
    BaresmaWay, Body, ChartKind, DirectionWay, Period, ProgressionWay, Settings, ThematicTarget,
};
use geo_time::{Moment, Zones, civil_at};

use crate::ini::{Ini, decode};
use crate::{ChartDraft, ChartSet, ClientDraft, Place, Sex, StoreError, TimeChoice};

/// The largest of the known files has 12 KB.
const MAX_SIZE: u64 = 4 << 20;
/// Sotis refuses files of older versions too.
const MIN_VERSION: i64 = 3;
/// Two moments closer than this are the same clock reading.
const SAME_MOMENT_DAYS: f64 = 1.0 / 86400.0;

/// A set made from a file of Sotis and everything about it that the user has to know.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedSet {
    pub set: ChartSet,
    pub notes: Vec<SetNote>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetNote {
    /// Place of the chart in the file, from 1.
    pub number: u32,
    pub name: String,
    pub reason: NoteReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoteReason {
    // The chart is left out.
    UnknownKind {
        kind: String,
    },
    /// The base chart is not in the file or was left out itself.
    NoBase,
    BadData {
        field: String,
    },
    // The chart is in the set.
    /// The file has no offset although the place has one: the clock shows UTC.
    NoOffset,
    /// In Sotis this chart was linked to another one, but the clocks of the two differ or the
    /// other is not here. It stands on its own.
    WasVirtual,
    /// The mean of one chart is that chart.
    MeanOfOne,
}

/// What `InitStr` says, before the links are known.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Kind {
    Known(ChartKind),
    Unknown(String),
}

struct Entry {
    kind: Kind,
    /// Places in the list of entries.
    bases: Vec<usize>,
    /// The entry this virtual chart was counted from.
    source: Option<usize>,
    is_mean_of_one: bool,
    draft: Result<ChartDraft, NoteReason>,
    number: u32,
    name: String,
}

impl ChartSet {
    /// Opens a file of Sotis. `settings` are for charts of the set: the file does not keep them.
    pub fn read_smh(
        file: &Path,
        zones: &Zones,
        settings: &Settings,
    ) -> Result<ImportedSet, StoreError> {
        if std::fs::metadata(file)?.len() > MAX_SIZE {
            return Err(StoreError::NotSmh);
        }
        let text = decode(&std::fs::read(file)?).ok_or(StoreError::NotSmh)?;
        import(&Ini::parse(&text), zones, settings)
    }
}

fn import(ini: &Ini, zones: &Zones, settings: &Settings) -> Result<ImportedSet, StoreError> {
    let whole = |key| ini.get("MAIN", key).and_then(|v| v.parse::<i64>().ok());
    let count = whole("KolCount")
        .and_then(|n| u8::try_from(n).ok())
        .filter(|&n| n > 0 && whole("Vers").is_some_and(|v| v >= MIN_VERSION))
        .ok_or(StoreError::NotSmh)?;
    let mut reader = Reader {
        ini,
        zones,
        settings,
        notes: Vec::new(),
    };
    let entries = reader.entries(usize::from(count));
    let usable = reader.usable(&entries);
    let charts = reader.join(&entries, &usable);
    if charts.is_empty() {
        return Err(StoreError::NoCharts);
    }
    let set = ChartSet { charts };
    set.check()?;
    let mut notes = reader.notes;
    notes.sort_by_key(|n| n.number);
    Ok(ImportedSet { set, notes })
}

struct Reader<'a> {
    ini: &'a Ini,
    zones: &'a Zones,
    settings: &'a Settings,
    notes: Vec<SetNote>,
}

impl Reader<'_> {
    fn note(&mut self, entry: &Entry, reason: NoteReason) {
        self.notes.push(SetNote {
            number: entry.number,
            name: entry.name.clone(),
            reason,
        });
    }

    /// The charts of the file in its order, then those written inside its mean charts.
    fn entries(&mut self, count: usize) -> Vec<Entry> {
        let mut entries: Vec<_> = (0..count).map(|i| self.entry(i)).collect();
        for i in 0..count {
            for virtual_chart in self.virtual_charts(i) {
                if virtual_chart != i && virtual_chart < count {
                    entries[virtual_chart].source = Some(i);
                }
            }
        }
        for i in 0..count {
            if is_mean(&entries[i].kind) && !self.is_virtual(i) {
                self.unpack_mean(i, &mut entries);
            }
        }
        entries
    }

    fn entry(&self, i: usize) -> Entry {
        let section = format!("KOL{i}");
        let init = self.ini.get(&section, "InitStr").unwrap_or_default();
        let kind = self.kind(&section, init);
        let mean = is_mean(&kind);
        let bases = match &kind {
            Kind::Unknown(_) => Vec::new(),
            Kind::Known(kind) if kind.base_count().1 == 0 => Vec::new(),
            _ if mean => self.mean_bases(i),
            _ => {
                let base = self.ini.get(&section, "Opor");
                // A link that cannot be read leads nowhere, like one to a missing chart.
                vec![base.and_then(|b| b.parse().ok()).unwrap_or(NOWHERE)]
            }
        };
        Entry {
            draft: self.draft(&section, &kind),
            kind,
            bases,
            source: None,
            is_mean_of_one: false,
            number: number(i),
            name: self.text(&section, "Name"),
        }
    }

    fn is_virtual(&self, i: usize) -> bool {
        self.ini.get(&format!("KOL{i}"), "Virt") == Some("1")
    }

    /// `VirtList=2;5;6;`: how many, then their places.
    fn virtual_charts(&self, i: usize) -> Vec<usize> {
        let list = self.ini.get(&format!("KOL{i}"), "VirtList");
        list.unwrap_or_default()
            .split(';')
            .skip(1)
            .filter_map(|n| n.trim().parse().ok())
            .collect()
    }

    /// A virtual mean chart refers to charts of the file.
    fn mean_bases(&self, i: usize) -> Vec<usize> {
        (0..MAX_MEMBERS)
            .map_while(|j| self.ini.get("MAIN", &format!("Kol{i}V{j}")))
            .map(|base| base.parse().unwrap_or(NOWHERE))
            .collect()
    }

    /// A mean chart entered by the user has its own copies of births inside. Only the ticked ones
    /// take part.
    fn unpack_mean(&self, i: usize, entries: &mut Vec<Entry>) {
        let mut members = Vec::new();
        for j in 0..MAX_MEMBERS {
            let section = format!("KOL{i}-KMP{j}");
            if self.ini.get(&section, "CD.JD").is_none() {
                break;
            }
            if self.ini.get(&section, "Slct") == Some("1") {
                members.push(section);
            }
        }
        let natal = Kind::Known(ChartKind::Natal);
        if let [only] = members.as_slice() {
            let mut draft = self.draft(only, &natal);
            if let Ok(d) = &mut draft
                && d.draft.name.is_empty()
            {
                d.draft.name.clone_from(&entries[i].name);
            }
            entries[i].draft = draft;
            entries[i].kind = natal;
            entries[i].is_mean_of_one = true;
            return;
        }
        for section in members {
            let place = entries.len();
            entries[i].bases.push(place);
            entries.push(Entry {
                draft: self.draft(&section, &natal),
                kind: natal.clone(),
                bases: Vec::new(),
                source: None,
                is_mean_of_one: false,
                number: number(i),
                name: self.text(&section, "Name"),
            });
        }
    }

    // One chart

    fn text(&self, section: &str, key: &str) -> String {
        // Line breaks inside a value.
        let value = self.ini.get(section, key).unwrap_or_default();
        value.replace('\u{2}', "").replace('\u{1}', "\n")
    }

    fn number(&self, section: &str, key: &str) -> Result<Option<f64>, NoteReason> {
        let Some(value) = self.ini.get(section, key) else {
            return Ok(None);
        };
        match value.replace(',', ".").parse::<f64>() {
            Ok(x) if x.is_finite() => Ok(Some(x)),
            _ => Err(bad(key)),
        }
    }

    /// The clock is always the saved UTC plus the saved offset.
    fn draft(&self, section: &str, kind: &Kind) -> Result<ChartDraft, NoteReason> {
        let Kind::Known(kind) = *kind else {
            // Only its place in the file matters.
            return Err(bad("InitStr"));
        };
        let jd_ut = self.number(section, "CD.JD")?.ok_or_else(|| bad("CD.JD"))?;
        let within = |key, limit: f64| match self.number(section, key)? {
            // Sotis leaves a zero out.
            None => Ok(0.0),
            Some(x) if x.abs() <= limit => Ok(x),
            Some(_) => Err(bad(key)),
        };
        let latitude = within("CD.Lat", 90.0)?;
        let longitude = within("CD.Lon", 180.0)?;
        let offset_seconds = (within("CD.Grinv", 18.0 / 24.0)? * 86400.0).round() as i32;
        let local = civil_at(Moment {
            jd_ut,
            offset_seconds,
        })
        .map_err(|_| bad("CD.JD"))?;
        // The zone is kept only when Sotis used it and it agrees with the saved offset.
        let zone = (self.ini.get(section, "GMTAuto") == Some("1"))
            .then(|| self.zones.at(latitude, longitude))
            .flatten()
            .filter(|z| {
                let there = self.zones.clock_at(jd_ut, Some(z), 0);
                there.is_ok_and(|(_, offset)| offset == offset_seconds)
            });
        let mut settings = self.settings.clone();
        if kind != ChartKind::Natal {
            settings.orbs = kind.inner_orbs();
        }
        let is_mean = matches!(kind, ChartKind::Composite | ChartKind::Average);
        Ok(ChartDraft {
            id: 0,
            kind,
            bases: Vec::new(),
            source: None,
            converse: self.ini.get(section, "Obrat") == Some("1"),
            draft: ClientDraft {
                name: self.text(section, "Name"),
                sex: match self.ini.get(section, "CD.Sex") {
                    _ if is_mean => Sex::Unspecified,
                    None | Some("0") => Sex::Female,
                    Some("1") => Sex::Male,
                    Some(_) => Sex::Unspecified,
                },
                comment: self.text(section, "Comment"),
                time: TimeChoice {
                    local,
                    zone,
                    offset_seconds,
                },
                place: Place {
                    name: self.text(section, "Mesto"),
                    latitude,
                    longitude,
                },
                settings,
            },
            jd_ut: Some(jd_ut),
            cross_orbs: kind.cross_orbs(),
        })
    }

    fn kind(&self, section: &str, init: &str) -> Kind {
        let skip = self.ini.get(section, "DataObr.Num");
        kind_of(init, skip.and_then(|n| n.parse::<i8>().ok()).unwrap_or(0))
    }

    // The set

    /// Which entries become charts. The rest get a note, and so does everything based on them.
    fn usable(&mut self, entries: &[Entry]) -> Vec<bool> {
        let mut known: Vec<Option<bool>> = vec![None; entries.len()];
        // Every pass but the last settles at least one entry.
        while known.contains(&None) {
            let mut moved = false;
            for (i, entry) in entries.iter().enumerate() {
                if known[i].is_some() {
                    continue;
                }
                let bases: Vec<_> = entry
                    .bases
                    .iter()
                    .map(|&b| known.get(b).copied().unwrap_or(Some(false)))
                    .collect();
                if bases.contains(&None) {
                    continue;
                }
                moved = true;
                let problem = match (&entry.kind, &entry.draft) {
                    (Kind::Unknown(kind), _) => {
                        Some(NoteReason::UnknownKind { kind: kind.clone() })
                    }
                    (_, Err(reason)) => Some(reason.clone()),
                    (kind, _)
                        if bases.contains(&Some(false)) || is_mean(kind) && bases.len() < 2 =>
                    {
                        Some(NoteReason::NoBase)
                    }
                    _ => None,
                };
                known[i] = Some(problem.is_none());
                if let Some(reason) = problem {
                    self.note(entry, reason);
                }
            }
            if !moved {
                break;
            }
        }
        // What is left is in a circle or hangs on one. The calculation says so at each chart.
        let left = |entry: &Entry| matches!(entry.kind, Kind::Known(_)) && entry.draft.is_ok();
        let pairs = known.into_iter().zip(entries);
        pairs
            .map(|(k, entry)| k.unwrap_or_else(|| left(entry)))
            .collect()
    }

    fn join(&mut self, entries: &[Entry], usable: &[bool]) -> Vec<ChartDraft> {
        // A virtual chart may have a place and an offset of its own. Only a full copy of its source
        // becomes one chart with it.
        let twin: Vec<_> = entries
            .iter()
            .enumerate()
            .map(|(i, e)| {
                e.source
                    .filter(|&s| entries[s].source.is_none() && usable[s] && usable[i])
                    .filter(|&s| repeats(e, &entries[s]))
                    .unwrap_or(i)
            })
            .collect();
        let mut charts = Vec::with_capacity(entries.len());
        for i in self.order(entries) {
            let (entry, true) = (&entries[i], usable[i]) else {
                continue;
            };
            let Ok(draft) = &entry.draft else { continue };
            if twin[i] != i {
                continue;
            }
            let source = entry.source.filter(|&s| {
                usable[s] && !is_mean(&entries[s].kind) && keeps_clock_of(entry, &entries[s])
            });
            if entry.source.is_some() && source.is_none() {
                self.note(entry, NoteReason::WasVirtual);
            }
            if self.lacks_offset(draft) {
                self.note(entry, NoteReason::NoOffset);
            }
            if entry.is_mean_of_one {
                self.note(entry, NoteReason::MeanOfOne);
            }
            charts.push(ChartDraft {
                id: number(i),
                bases: entry.bases.iter().map(|&b| number(twin[b])).collect(),
                source: source.map(|s| number(twin[s])),
                ..draft.clone()
            });
        }
        charts
    }

    /// The order of the file, with the births of a mean chart right before it.
    fn order(&self, entries: &[Entry]) -> Vec<usize> {
        let mut order: Vec<_> = (0..entries.len()).collect();
        let inside = |i: usize| entries[i].number != number(i);
        order.sort_by_key(|&i| (entries[i].number, !inside(i), i));
        order
    }

    fn lacks_offset(&self, chart: &ChartDraft) -> bool {
        let time = &chart.draft.time;
        let place = &chart.draft.place;
        if time.offset_seconds != 0
            || matches!(chart.kind, ChartKind::Composite | ChartKind::Average)
        {
            return false;
        }
        let zone = self.zones.at(place.latitude, place.longitude);
        zone.zip(chart.jd_ut).is_some_and(|(zone, jd)| {
            let there = self.zones.clock_at(jd, Some(&zone), 0);
            there.is_ok_and(|(_, offset)| offset != 0)
        })
    }
}

/// Outside of any list.
const NOWHERE: usize = usize::MAX;
const MAX_MEMBERS: usize = 256;

fn number(place: usize) -> u32 {
    u32::try_from(place + 1).expect("a file has at most 255 charts with 256 births each")
}

fn bad(field: &str) -> NoteReason {
    NoteReason::BadData {
        field: field.to_owned(),
    }
}

fn is_mean(kind: &Kind) -> bool {
    matches!(kind, Kind::Known(ChartKind::Composite | ChartKind::Average))
}

/// Whether the link of a virtual chart to its source still holds, so that following it moves
/// nothing.
fn keeps_clock_of(chart: &Entry, source: &Entry) -> bool {
    let (Ok(a), Ok(b)) = (&chart.draft, &source.draft) else {
        return false;
    };
    a.draft.time.local == b.draft.time.local
}

/// The same chart twice.
fn repeats(a: &Entry, b: &Entry) -> bool {
    let (Ok(x), Ok(y)) = (&a.draft, &b.draft) else {
        return false;
    };
    let place = |d: &ChartDraft| (d.draft.place.latitude, d.draft.place.longitude);
    let same_moment = x
        .jd_ut
        .zip(y.jd_ut)
        .is_some_and(|(x, y)| (x - y).abs() < SAME_MOMENT_DAYS);
    a.kind == b.kind
        && a.bases == b.bases
        && x.converse == y.converse
        && x.draft.time.offset_seconds == y.draft.time.offset_seconds
        && place(x) == place(y)
        && same_moment
}

fn planet(index: usize) -> Option<Body> {
    const PLANETS: [Body; 10] = [
        Body::Sun,
        Body::Moon,
        Body::Mercury,
        Body::Venus,
        Body::Mars,
        Body::Jupiter,
        Body::Saturn,
        Body::Uranus,
        Body::Neptune,
        Body::Pluto,
    ];
    PLANETS.get(index).copied()
}

/// The order of periods in the lists of Sotis.
const PERIODS: [Period; 14] = [
    Period::TropicalYear,
    Period::SiderealYear,
    Period::AnomalisticYear,
    Period::DraconicYear,
    Period::LunarYear,
    Period::TropicalMonth,
    Period::SiderealMonth,
    Period::AnomalisticMonth,
    Period::DraconicMonth,
    Period::SynodicMonth,
    Period::Day,
    Period::SiderealDay,
    Period::Hour,
    Period::TrueDay,
];

fn progression([amount, unit, life_amount, life_unit]: [Option<usize>; 4]) -> Option<ChartKind> {
    let amount_of = |n: Option<usize>| n.filter(|&n| n > 0).and_then(|n| u32::try_from(n).ok());
    Some(ChartKind::Progression {
        amount: amount_of(amount)?.into(),
        unit: *PERIODS.get(unit?)?,
        life_amount: amount_of(life_amount)?.into(),
        life_unit: *PERIODS.get(life_unit?)?,
    })
}

/// `type;name;code;numbers…`. A code that Sotis does not know means the usual kind of the type.
pub(crate) fn kind_of(init: &str, skip: i8) -> Kind {
    let fields: Vec<_> = init.split(';').map(str::trim).collect();
    let field = |i: usize| fields.get(i).copied().unwrap_or_default();
    let whole = |i: usize| field(i).parse::<usize>().ok();
    let code = field(2).to_uppercase();
    let plain = code.is_empty() || code.bytes().all(|b| b.is_ascii_digit());
    let decimal = |i: usize| field(i).replace(',', ".").parse::<f64>().ok();
    let known = match (code.as_str(), field(0)) {
        _ if fixed(&code).is_some() => fixed(&code),
        ("PR_USER", _) => progression([whole(3), whole(4), whole(5), whole(6)]),
        ("DR_USER", _) => direction(whole(3), whole(4), decimal(5)),
        ("PR_ARCMC", _) => arc_progression(decimal(3), whole(4), whole(5)),
        ("DR_PROFECT", _) => profection(whole(3), or_one(field(5), decimal(5))),
        ("RT_TNODE", _) => Some(ChartKind::NodeReturn {
            // Sotis itself leaves the number out, and then it is the birth.
            number: whole(3).and_then(|n| u8::try_from(n).ok()).unwrap_or(0),
        }),
        ("THEMATIC", _) => thematic([field(3), field(5)], whole(4)),
        (_, "" | "0") if plain => Some(ChartKind::Natal),
        (_, "1") if plain => Some(ChartKind::Transit),
        (_, "4") if plain || code == "RT_USER" => {
            planet(whole(2).unwrap_or(0)).map(|planet| ChartKind::Return {
                planet,
                skip: skip.into(),
            })
        }
        (_, "5") if plain || code == "COMPOSIT" => Some(if code == "1" {
            ChartKind::Composite
        } else {
            ChartKind::Average
        }),
        _ => None,
    };
    known.map_or_else(
        || {
            let title = [field(1), field(2), field(0)];
            let title = title.into_iter().find(|t| !t.is_empty());
            Kind::Unknown(title.unwrap_or_default().to_owned())
        },
        Kind::Known,
    )
}

/// Codes that need no numbers. One of them has a Cyrillic letter in Sotis.
fn fixed(code: &str) -> Option<ChartKind> {
    use {BaresmaWay as Baresma, DirectionWay as Direction, ProgressionWay as Progression};
    let progression = |way| ChartKind::FixedProgression { way };
    let direction = |way| ChartKind::FixedDirection { way };
    let baresma = |way| ChartKind::Baresma { way };
    Some(match code {
        "NATAL" => ChartKind::Natal,
        "TRANSIT" => ChartKind::Transit,
        "TR_RETRANS" => ChartKind::ReverseTransit,
        "PR_RADIAR" => ChartKind::Rudhyar,
        "PR_1D1MM" => progression(Progression::DayForMonth),
        "PR_1D1MMSUN" => progression(Progression::DayForMonthSolarArc),
        "PR_1D1W" => progression(Progression::DayForWeek),
        "PR_1D1\u{422}SUN" => progression(Progression::DayForWeekSolarArc),
        "PR_1MT1YT" => progression(Progression::MonthForYear),
        "PR_MCSUN1" => progression(Progression::DayForYearSolarArc),
        "PR_MCSUN" => progression(Progression::MidheavenBySun),
        "PR_SPBAA_SLOWLY" => progression(Progression::SpbaaSlow),
        "PR_SPBAA_FAST" => progression(Progression::SpbaaFast),
        "PR_KARMA" => progression(Progression::Karmic),
        "PR_KARMA9" => progression(Progression::KarmicNine),
        "PR_AVGOL" => progression(Progression::Goloushkin),
        "DR_ANTISS" => direction(Direction::Mirror),
        "DR_RETRO" => direction(Direction::Retrograde),
        "DR_KARMA" => direction(Direction::Karmic),
        "ANTIS" => direction(Direction::Antiscia),
        "CANTIS" => direction(Direction::Contrantiscia),
        "RT_FLUNAR" => ChartKind::PhaseLunar,
        "RT_MSOLAR" => ChartKind::MiniSolar,
        "PRENAT" => ChartKind::PrenatalMirror,
        "DRAGON" => ChartKind::Draconic,
        "BARESMA_ZZ" => baresma(Baresma::Sign),
        "BARESMA_ZO" => baresma(Baresma::SignFromAries),
        "BARESMA_GZ" => baresma(Baresma::Degree),
        "ECLIPSE" => ChartKind::Eclipse,
        _ => return None,
    })
}

/// A number that is left out is one; a number that cannot be read is an error.
fn or_one(field: &str, value: Option<f64>) -> Option<f64> {
    if field.is_empty() { Some(1.0) } else { value }
}

fn arc_progression(
    degrees: Option<f64>,
    life_amount: Option<usize>,
    life_unit: Option<usize>,
) -> Option<ChartKind> {
    let life_amount = u32::try_from(life_amount.filter(|&n| n > 0)?).ok()?;
    Some(ChartKind::ArcProgression {
        degrees: degrees.filter(|d| d.is_finite() && *d > 0.0)?,
        life_amount: life_amount.into(),
        life_unit: *PERIODS.get(life_unit?)?,
    })
}

fn profection(period: Option<usize>, degrees: Option<f64>) -> Option<ChartKind> {
    Some(ChartKind::Profection {
        degrees: degrees.filter(|d| d.is_finite())?,
        period: *PERIODS[..12].get(period?)?,
    })
}

/// Either an object or a sign stands on the cusp; all three are counted from zero.
fn thematic([object, sign]: [&str; 2], cusp: Option<usize>) -> Option<ChartKind> {
    let target = match (object.parse::<usize>().ok(), sign.parse::<u8>().ok()) {
        (Some(object), None) => ThematicTarget::Object {
            body: match object {
                10 => Body::NorthNode,
                11 => Body::SouthNode,
                _ => planet(object)?,
            },
        },
        (None, Some(sign)) => ThematicTarget::Sign { sign },
        _ => return None,
    };
    let cusp = u8::try_from(cusp.filter(|&c| c < 12)?).ok()? + 1;
    target
        .is_valid()
        .then_some(ChartKind::Thematic { target, cusp })
}

/// The first number is the way of counting: 0 and 1 by the arc of a planet, from 2 on by a period.
fn direction(way: Option<usize>, body: Option<usize>, degrees: Option<f64>) -> Option<ChartKind> {
    let way = way?;
    if let Some(period) = way.checked_sub(2) {
        return Some(ChartKind::Direction {
            degrees: degrees.filter(|d| d.is_finite())?,
            // Hours and true days are not offered for directions.
            period: *PERIODS[..12].get(period)?,
        });
    }
    Some(ChartKind::ArcDirection {
        planet: planet(body?)?,
        day_for_year: way == 1,
    })
}
