//! A set of linked charts and its file. The file holds everything the charts are calculated from
//! and no calculated numbers, so nothing in it can go stale.

use std::collections::HashMap;
use std::path::Path;

use astro_core::{ChartId, ChartInput, ChartKind, ChartSpec, OrbScheme, check_links};
use geo_time::{LocalResolution, Zones};
use serde::{Deserialize, Serialize};

use crate::file::{read_text, write_whole};
use crate::{ClientDraft, StoreError, TimeChoice, kind_file};

/// A saved moment may be finer than the clock reading, which has whole seconds.
const CLOCK_ERROR_DAYS: f64 = 1.0 / 86400.0;

const FORMAT: &str = "asterion-charts";
/// What the program writes. docs/chart-set-format.md describes it.
const VERSION: u32 = 3;
/// Kinds of charts were written as the code called them. Such files are still read.
const FIRST_VERSION: u32 = 1;

/// Why a file with a chart like this cannot be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChartFault {
    #[error("unknown kind {kind}")]
    UnknownKind { kind: String },
    /// It is missing, unexpected or outside of its limits.
    #[error("bad parameter {name}")]
    BadParameter { name: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartDraft {
    /// Never changes, whatever the place of the chart in the set is.
    pub id: ChartId,
    pub kind: ChartKind,
    pub bases: Vec<ChartId>,
    /// The chart whose clock time this one always has. The place and the offset are its own.
    #[serde(default)]
    pub source: Option<ChartId>,
    pub converse: bool,
    pub draft: ClientDraft,
    /// The moment of the record in the database. Empty when the clock reading is all there is.
    pub jd_ut: Option<f64>,
    pub cross_orbs: OrbScheme,
}

impl ChartDraft {
    pub fn spec(&self) -> Result<ChartSpec, StoreError> {
        let time = &self.draft.time;
        let place = &self.draft.place;
        let clock = geo_time::jd_of(time.local, time.offset_seconds)?.jd_ut;
        if self
            .jd_ut
            .is_some_and(|jd| (jd - clock).abs() > CLOCK_ERROR_DAYS)
        {
            return Err(StoreError::BadSet);
        }
        if !(-90.0..=90.0).contains(&place.latitude) || !(-180.0..=180.0).contains(&place.longitude)
        {
            return Err(StoreError::BadPlace);
        }
        Ok(ChartSpec {
            id: self.id,
            kind: self.kind,
            bases: self.bases.clone(),
            source: self.source,
            converse: self.converse,
            event: ChartInput {
                jd_ut: self.jd_ut.unwrap_or(clock),
                latitude: place.latitude,
                longitude: place.longitude,
            },
            settings: self.draft.settings.clone(),
        })
    }
}

pub fn specs(charts: &[ChartDraft]) -> Result<Vec<ChartSpec>, StoreError> {
    charts.iter().map(ChartDraft::spec).collect()
}

/// Gives every chart with a source the clock time of that source, also through others. A chart whose
/// chain is broken keeps what it has; the calculation says what is wrong with it.
pub fn follow_sources(charts: &mut [ChartDraft], zones: &Zones) -> Result<(), StoreError> {
    let places: HashMap<_, _> = charts.iter().enumerate().map(|(i, c)| (c.id, i)).collect();
    let mut settled: Vec<_> = charts.iter().map(|c| c.source.is_none()).collect();
    // Every pass but the last settles at least one chart.
    loop {
        let next = (0..charts.len()).find_map(|i| {
            let source = *places.get(&charts[i].source?)?;
            (!settled[i] && settled[source]).then_some((i, source))
        });
        let Some((i, source)) = next else {
            return Ok(());
        };
        let from = charts[source].clone();
        take_time(&mut charts[i], &from, zones)?;
        settled[i] = true;
    }
}

fn take_time(chart: &mut ChartDraft, source: &ChartDraft, zones: &Zones) -> Result<(), StoreError> {
    let from = &source.draft.time;
    let own = &mut chart.draft.time;
    if own.local != from.local {
        own.local = from.local;
        own.offset_seconds = offset_there(own, from, zones)?;
    }
    let difference = f64::from(from.offset_seconds - own.offset_seconds) / 86400.0;
    chart.jd_ut = source.jd_ut.map(|jd| jd + difference);
    Ok(())
}

/// The offset of the new clock reading in the zone of the chart. Without a zone it stays.
fn offset_there(own: &TimeChoice, from: &TimeChoice, zones: &Zones) -> Result<i32, StoreError> {
    let Some(zone) = &own.zone else {
        return Ok(own.offset_seconds);
    };
    if own.zone == from.zone {
        return Ok(from.offset_seconds);
    }
    Ok(match zones.resolve(zone, own.local)? {
        LocalResolution::Unique(there) => there.offset_seconds,
        // One of the two, or no such hour at all: the offset the chart had is as good as any.
        LocalResolution::Repeated { first, second }
            if own.offset_seconds != second.offset_seconds =>
        {
            first.offset_seconds
        }
        _ => own.offset_seconds,
    })
}

/// Charts in the order of the rings, from the inner one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartSet {
    pub charts: Vec<ChartDraft>,
}

#[derive(Deserialize)]
struct Header {
    format: String,
    version: u32,
}

#[derive(Serialize)]
struct Written<'a> {
    format: &'static str,
    version: u32,
    charts: Vec<WrittenChart<'a>>,
}

#[derive(Serialize)]
struct WrittenChart<'a> {
    id: ChartId,
    kind: serde_json::Value,
    bases: &'a [ChartId],
    source: Option<ChartId>,
    converse: bool,
    draft: &'a ClientDraft,
    jd_ut: Option<f64>,
    cross_orbs: &'a OrbScheme,
}

impl<'a> From<&'a ChartDraft> for WrittenChart<'a> {
    fn from(chart: &'a ChartDraft) -> Self {
        Self {
            id: chart.id,
            kind: kind_file::write(chart.kind),
            bases: &chart.bases,
            source: chart.source,
            converse: chart.converse,
            draft: &chart.draft,
            jd_ut: chart.jd_ut,
            cross_orbs: &chart.cross_orbs,
        }
    }
}

#[derive(Deserialize)]
struct ReadSet {
    charts: Vec<ReadChart>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadChart {
    id: ChartId,
    kind: serde_json::Value,
    bases: Vec<ChartId>,
    /// Since version 3.
    #[serde(default)]
    source: Option<ChartId>,
    converse: bool,
    draft: ClientDraft,
    jd_ut: Option<f64>,
    cross_orbs: OrbScheme,
}

impl TryFrom<ReadChart> for ChartDraft {
    type Error = StoreError;

    fn try_from(chart: ReadChart) -> Result<Self, StoreError> {
        let kind = kind_file::read(&chart.kind).map_err(|fault| StoreError::BadChart {
            name: name(chart.id, &chart.draft),
            fault,
        })?;
        Ok(Self {
            id: chart.id,
            kind,
            bases: chart.bases,
            source: chart.source,
            converse: chart.converse,
            draft: chart.draft,
            jd_ut: chart.jd_ut,
            cross_orbs: chart.cross_orbs,
        })
    }
}

/// What tells the chart from the others of its file.
fn name(id: ChartId, draft: &ClientDraft) -> String {
    if draft.name.is_empty() {
        format!("№ {id}")
    } else {
        draft.name.clone()
    }
}

fn header(text: &str) -> Result<Header, StoreError> {
    let header: Header = serde_json::from_str(text).map_err(|_| StoreError::BadSet)?;
    if header.format != FORMAT || header.version < FIRST_VERSION {
        return Err(StoreError::BadSet);
    }
    if header.version > VERSION {
        return Err(StoreError::TooNew);
    }
    Ok(header)
}

/// Whether saving over the file makes it unreadable for older builds that can open it now.
pub fn is_old_set(file: &Path) -> bool {
    let header = read_text(file, StoreError::BadSet).and_then(|text| header(&text));
    header.is_ok_and(|h| h.version < VERSION)
}

impl ChartSet {
    pub(crate) fn check(&self) -> Result<(), StoreError> {
        if self.charts.is_empty() {
            return Err(StoreError::BadSet);
        }
        for chart in &self.charts {
            kind_file::check(chart.kind).map_err(|fault| StoreError::BadChart {
                name: name(chart.id, &chart.draft),
                fault,
            })?;
        }
        Ok(check_links(&specs(&self.charts)?)?)
    }

    /// The file appears whole or not at all.
    pub fn write(&self, file: &Path) -> Result<(), StoreError> {
        self.check()?;
        let written = Written {
            format: FORMAT,
            version: VERSION,
            charts: self.charts.iter().map(WrittenChart::from).collect(),
        };
        let text = serde_json::to_string_pretty(&written)?;
        write_whole(file, &text)
    }

    pub fn read(file: &Path) -> Result<Self, StoreError> {
        let text = read_text(file, StoreError::BadSet)?;
        let set = if header(&text)?.version == FIRST_VERSION {
            serde_json::from_str(&text).map_err(|_| StoreError::BadSet)?
        } else {
            let read: ReadSet = serde_json::from_str(&text).map_err(|_| StoreError::BadSet)?;
            let charts = read.charts.into_iter().map(ChartDraft::try_from);
            Self {
                charts: charts.collect::<Result<_, _>>()?,
            }
        };
        set.check()?;
        Ok(set)
    }
}

#[cfg(test)]
mod tests {
    use astro_core::{Body, LinkError, Settings};
    use geo_time::Civil;

    use super::*;
    use crate::{Place, Sex, TimeChoice};

    fn chart(
        id: ChartId,
        kind: ChartKind,
        bases: &[ChartId],
        date: [i8; 3],
        hours: i32,
    ) -> ChartDraft {
        let [year, month, day] = date;
        ChartDraft {
            id,
            kind,
            bases: bases.to_vec(),
            source: None,
            converse: id == 2,
            draft: ClientDraft {
                name: format!("Карта «{id}»"),
                sex: Sex::Female,
                comment: "две\nстроки".into(),
                time: TimeChoice {
                    local: Civil {
                        year: 2000 + i16::from(year),
                        month,
                        day,
                        hour: 14,
                        minute: 0,
                        second: 0,
                    },
                    zone: Some("Europe/Moscow".into()),
                    offset_seconds: hours * 3600,
                },
                place: Place {
                    name: "Москва".into(),
                    latitude: 55.752_222_222_222_22,
                    longitude: 37.615_555_555_555_56,
                },
                settings: Settings {
                    orbs: kind.inner_orbs(),
                    ..Settings::default()
                },
            },
            jd_ut: None,
            cross_orbs: kind.cross_orbs(),
        }
    }

    fn set() -> ChartSet {
        let solar = ChartKind::Return {
            planet: Body::Sun,
            skip: -1,
        };
        ChartSet {
            charts: vec![
                chart(7, solar, &[3], [24, 7, 15], 3),
                chart(3, ChartKind::Natal, &[], [6, 6, 21], 4),
                chart(2, ChartKind::Rudhyar, &[7], [24, 2, 29], 3),
            ],
        }
    }

    #[test]
    fn a_set_comes_back_with_the_same_clock_and_utc() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Набор.asterion");
        let set = set();
        set.write(&file).unwrap();
        // Over the old file too.
        set.write(&file).unwrap();
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
        let again = ChartSet::read(&file).unwrap();
        assert_eq!(again, set);

        // Moscow, 15.07.2024 14:00 is 11:00 UTC; 21.06.2006 14:00 is 10:00 UTC.
        let specs = specs(&again.charts).unwrap();
        for (spec, hour) in specs.iter().zip([11.0, 10.0]) {
            assert!(((spec.event.jd_ut + 0.5).fract() * 24.0 - hour).abs() < 1e-6);
        }
        assert_eq!(again.charts[0].draft.time.local.hour, 14);
    }

    #[test]
    fn a_bad_file_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("set.asterion");
        set().write(&file).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        let read = |text: String| {
            std::fs::write(&file, text).unwrap();
            ChartSet::read(&file)
        };
        let value = |edit: fn(&mut serde_json::Value)| {
            let mut v = serde_json::from_str(&text).unwrap();
            edit(&mut v);
            v.to_string()
        };
        let twice = value(|v| v["charts"][0]["id"] = 3.into());
        assert!(matches!(
            read(twice),
            Err(StoreError::Links(LinkError::Repeated { id: 3 }))
        ));
        // Three hours between the clock and the saved moment.
        let shifted = value(|v| v["charts"][0]["jd_ut"] = 2_460_507.083_333.into());
        assert!(matches!(read(shifted), Err(StoreError::BadSet)));
        assert!(matches!(
            read(value(|v| v["version"] = (VERSION + 1).into())),
            Err(StoreError::TooNew)
        ));
        assert!(matches!(
            read(text[..text.len() / 2].into()),
            Err(StoreError::BadSet)
        ));
        assert!(matches!(read("{}".into()), Err(StoreError::BadSet)));
        let new = value(|v| v["charts"][2]["kind"]["id"] = "progression.new".into());
        let Err(StoreError::BadChart { name, fault }) = read(new) else {
            panic!("an unknown kind is refused");
        };
        assert_eq!(name, "Карта «2»");
        let kind = "progression.new".into();
        assert_eq!(fault, ChartFault::UnknownKind { kind });
        assert!(read(text.clone()).is_ok());
    }

    /// 1 → 2 → 3 by the clock; 2 is in Moscow like 1, and 3 is in Novosibirsk.
    fn chain() -> ChartSet {
        let mut charts = vec![
            chart(1, ChartKind::Natal, &[], [6, 6, 21], 4),
            chart(2, ChartKind::Natal, &[], [24, 1, 1], 3),
            chart(3, ChartKind::Natal, &[], [24, 1, 1], 7),
        ];
        charts[1].source = Some(1);
        charts[2].source = Some(2);
        charts[2].draft.time.zone = Some("Asia/Novosibirsk".into());
        ChartSet { charts }
    }

    #[test]
    fn a_chain_of_sources_survives_the_file_and_follows_its_first_chart() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("set.asterion");
        let zones = Zones::default();
        let mut first = chain();
        follow_sources(&mut first.charts, &zones).unwrap();
        first.write(&file).unwrap();
        let mut set = ChartSet::read(&file).unwrap();
        assert_eq!(set, first);

        // From summer to winter: Moscow loses an hour, and so does Novosibirsk.
        let offsets = |set: &ChartSet| -> Vec<_> {
            let times = set.charts.iter().map(|c| &c.draft.time);
            times.map(|t| t.offset_seconds / 3600).collect()
        };
        assert_eq!(offsets(&set), [4, 4, 7]);
        let time = &mut set.charts[0].draft.time;
        (time.local.month, time.local.hour, time.offset_seconds) = (12, 9, 3 * 3600);
        follow_sources(&mut set.charts, &zones).unwrap();
        assert_eq!(offsets(&set), [3, 3, 6]);
        for c in &set.charts {
            assert_eq!(c.draft.time.local, set.charts[0].draft.time.local);
        }
        // The same clock three hours further east is three hours earlier.
        let jd: Vec<_> = specs(&set.charts).unwrap();
        assert!(((jd[0].event.jd_ut - jd[2].event.jd_ut) * 24.0 - 3.0).abs() < 1e-6);
    }

    #[test]
    fn a_broken_chain_is_kept_and_changes_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("set.asterion");
        for (from, to) in [(1, 9), (1, 1), (1, 2), (1, 3)] {
            let mut set = chain();
            set.charts[from - 1].source = Some(to);
            let before = set.clone();
            follow_sources(&mut set.charts, &Zones::default()).unwrap();
            assert_eq!(set.charts, before.charts);
            set.write(&file).unwrap();
            assert_eq!(ChartSet::read(&file).unwrap(), before);
        }
    }

    #[test]
    fn older_versions_are_read_and_a_new_field_is_not_hidden_in_them() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("set.asterion");
        set().write(&file).unwrap();
        let mut old: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        old["version"] = 2.into();
        for chart in old["charts"].as_array_mut().unwrap() {
            chart.as_object_mut().unwrap().remove("source");
        }
        std::fs::write(&file, old.to_string()).unwrap();
        assert!(is_old_set(&file));
        assert_eq!(ChartSet::read(&file).unwrap(), set());
    }
}
