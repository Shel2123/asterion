use std::path::Path;

use geo_time::Zones;
use rusqlite::{Connection, OptionalExtension, params};

use crate::sotis::{Evidence, SotisRecord, backups_beside, read_database};
use crate::store::{
    VersionSource, insert_source, insert_version, read_default_settings, refresh_conflict,
};
use crate::{ClientId, Store, StoreError, VersionState};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ImportReport {
    pub added: u32,
    pub unchanged: u32,
    /// Changed in the source; waits for the user.
    pub changed: u32,
    /// Deleted here earlier and not brought back.
    pub deleted_here: u32,
}

impl Store {
    /// Imports `Sotis.db` in one transaction. The source is only read.
    /// Backups and saved charts beside it serve as evidence about the time.
    pub fn import_sotis(&mut self, file: &Path, zones: &Zones) -> Result<ImportReport, StoreError> {
        let (databases, records) = read_database(file)?;
        let evidence = Evidence::collect(file);
        // A backup that cannot be read is no reason to refuse the main file.
        let backups: Vec<_> = backups_beside(file)
            .into_iter()
            .filter(|b| b != file)
            .filter_map(|b| Some((file_name(&b), read_database(&b).ok()?.1)))
            .collect();

        let tx = self.write()?;
        let settings = serde_json::to_string(&read_default_settings(&tx)?)?;
        for d in &databases {
            tx.execute(
                "INSERT INTO collection(name, source_id) VALUES (?1, ?2)
                 ON CONFLICT(source_id) DO NOTHING",
                params![d.name, d.ids],
            )?;
        }

        let mut report = ImportReport::default();
        let mut fresh = Vec::new();
        let source = file_name(file);
        for record in &records {
            let version = VersionSource {
                file: &source,
                time_confirmed: evidence.confirms(record),
            };
            let known = find(&tx, record)?;
            let client = match known {
                None => {
                    let collection: i64 = tx
                        .query_row(
                            "SELECT id FROM collection WHERE source_id=?1",
                            [&record.database],
                            |r| r.get(0),
                        )
                        .optional()?
                        .ok_or(StoreError::NotSotis)?;
                    report.added += 1;
                    let id = insert_source(&tx, collection, record, &version, &settings, zones)?;
                    fresh.push((id, record));
                    id
                }
                Some((id, deleted)) => {
                    if seen(&tx, id, record)? {
                        report.unchanged += u32::from(!deleted);
                    } else {
                        insert_version(&tx, id, record, &version, VersionState::Pending)?;
                        report.changed += u32::from(!deleted);
                    }
                    report.deleted_here += u32::from(deleted);
                    id
                }
            };
            // Old backups are not asked about names; only another moment matters.
            for (name, old) in &backups {
                for other in old.iter().filter(|o| {
                    (&o.database, &o.ids) == (&record.database, &record.ids)
                        && !o.same_moment(record)
                }) {
                    if !seen(&tx, client, other)? {
                        let version = VersionSource {
                            file: name,
                            time_confirmed: evidence.confirms(other),
                        };
                        insert_version(&tx, client, other, &version, VersionState::Pending)?;
                    }
                }
            }
            refresh_conflict(&tx, client, zones)?;
        }
        // Parents are linked after all records exist, because a child may come first.
        for (id, record) in fresh {
            tx.execute(
                "UPDATE client SET parent_id=(SELECT id FROM client
                    WHERE source_db=?2 AND source_record=?3 AND id<>?1 AND NOT deleted)
                 WHERE id=?1",
                params![id, record.database, record.parent],
            )?;
        }
        tx.commit()?;
        Ok(report)
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// The key is baser.ids + base.ids. Sotis reuses row numbers, so they never identify a record.
fn find(db: &Connection, r: &SotisRecord) -> Result<Option<(ClientId, bool)>, StoreError> {
    Ok(db
        .query_row(
            "SELECT id, deleted FROM client WHERE source_db=?1 AND source_record=?2",
            [&r.database, &r.ids],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?)
}

/// Whether exactly this content was already imported, answered or not.
fn seen(db: &Connection, client: ClientId, r: &SotisRecord) -> Result<bool, StoreError> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM source_version WHERE client_id=?1
            AND (name, sex, comment, place, jd, gmt, latitude, longitude, parent)
             IS (?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10))",
        params![
            client,
            r.name,
            r.sex,
            r.comment,
            r.place,
            r.jd,
            r.gmt,
            r.latitude,
            r.longitude,
            r.parent
        ],
        |row| row.get(0),
    )?)
}
