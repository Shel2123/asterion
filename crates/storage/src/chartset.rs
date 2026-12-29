//! A set of linked charts and its file. The file holds everything the charts are calculated from
//! and no calculated numbers, so nothing in it can go stale.

use std::io::Write;
use std::path::Path;

use astro_core::{ChartId, ChartInput, ChartKind, ChartSpec, OrbScheme, check_links};
use serde::{Deserialize, Serialize};

use crate::{ClientDraft, StoreError};

/// A saved moment may be finer than the clock reading, which has whole seconds.
const CLOCK_ERROR_DAYS: f64 = 1.0 / 86400.0;

const FORMAT: &str = "asterion-charts";
const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartDraft {
    /// Never changes, whatever the place of the chart in the set is.
    pub id: ChartId,
    pub kind: ChartKind,
    pub bases: Vec<ChartId>,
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
    #[serde(flatten)]
    set: &'a ChartSet,
}

impl ChartSet {
    pub(crate) fn check(&self) -> Result<(), StoreError> {
        if self.charts.is_empty() {
            return Err(StoreError::BadSet);
        }
        Ok(check_links(&specs(&self.charts)?)?)
    }

    /// The file appears whole or not at all.
    pub fn write(&self, file: &Path) -> Result<(), StoreError> {
        self.check()?;
        let written = Written {
            format: FORMAT,
            version: VERSION,
            set: self,
        };
        let text = serde_json::to_string_pretty(&written)?;
        let mut name = file.file_name().ok_or(StoreError::BadSet)?.to_os_string();
        name.push(".new");
        let new = file.with_file_name(name);
        let result = write_synced(&new, &text).and_then(|()| std::fs::rename(&new, file));
        if result.is_err() {
            // The first error says more than a failed cleaning.
            let _ = std::fs::remove_file(&new);
        }
        Ok(result?)
    }

    pub fn read(file: &Path) -> Result<Self, StoreError> {
        let text = std::fs::read_to_string(file).map_err(|e| match e.kind() {
            std::io::ErrorKind::InvalidData => StoreError::BadSet,
            _ => e.into(),
        })?;
        let header: Header = serde_json::from_str(&text).map_err(|_| StoreError::BadSet)?;
        if header.format != FORMAT {
            return Err(StoreError::BadSet);
        }
        if header.version > VERSION {
            return Err(StoreError::TooNew);
        }
        let set: Self = serde_json::from_str(&text).map_err(|_| StoreError::BadSet)?;
        set.check()?;
        Ok(set)
    }
}

fn write_synced(file: &Path, text: &str) -> std::io::Result<()> {
    let mut f = std::fs::File::create(file)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()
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
        let mut cycle = set();
        cycle.charts[0].bases = vec![2];
        assert!(matches!(
            cycle.write(&file),
            Err(StoreError::Links(LinkError::Cycle { .. }))
        ));
        assert!(!file.exists());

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
        let looped = value(|v| v["charts"][0]["bases"][0] = 2.into());
        assert!(matches!(
            read(looped),
            Err(StoreError::Links(LinkError::Cycle { .. }))
        ));
        // Three hours between the clock and the saved moment.
        let shifted = value(|v| v["charts"][0]["jd_ut"] = 2_460_507.083_333.into());
        assert!(matches!(read(shifted), Err(StoreError::BadSet)));
        assert!(matches!(
            read(value(|v| v["version"] = 2.into())),
            Err(StoreError::TooNew)
        ));
        assert!(matches!(
            read(text[..text.len() / 2].into()),
            Err(StoreError::BadSet)
        ));
        assert!(matches!(read("{}".into()), Err(StoreError::BadSet)));
        assert!(read(text.clone()).is_ok());
    }
}
