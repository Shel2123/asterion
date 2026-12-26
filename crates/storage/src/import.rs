use std::path::Path;

use geo_time::Zones;
use rusqlite::Connection;

use crate::queries as q;
use crate::sotis::{Evidence, SotisRecord, backups_beside, read_database};
use crate::store::{
    VersionSource, insert_source, insert_version, read_default_settings, read_versions,
    refresh_conflict,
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
            q::AddSourceCollection::builder()
                .name(&d.name)
                .source_id(Some(&d.ids))
                .build()
                .execute(&tx)?;
        }

        let mut report = ImportReport::default();
        let mut fresh = Vec::new();
        let source = file_name(file);
        for record in &records {
            let version = VersionSource {
                file: &source,
                time_confirmed: evidence.confirms(record),
            };
            let client = match find(&tx, &record.database, &record.ids)? {
                None => {
                    let collection = q::FindSourceCollection::builder()
                        .source_id(Some(&record.database))
                        .build()
                        .query_opt(&tx)?
                        .ok_or(StoreError::NotSotis)?;
                    let id = insert_source(&tx, collection.id, record, &version, &settings, zones)?;
                    report.added += 1;
                    fresh.push((id, record));
                    id
                }
                Some((id, deleted)) => {
                    let known = seen(&tx, id, record)?;
                    if !known {
                        insert_version(&tx, id, record, &version, VersionState::Pending)?;
                    }
                    match (deleted, known) {
                        (true, _) => report.deleted_here += 1,
                        (false, true) => report.unchanged += 1,
                        (false, false) => report.changed += 1,
                    }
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
            if let Some((parent, false)) = find(&tx, &record.database, &record.parent)?
                && parent != id
            {
                q::SetParent::builder()
                    .parent_id(Some(parent))
                    .id(id)
                    .build()
                    .execute(&tx)?;
            }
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
/// Returns the client and whether it is deleted here.
fn find(
    db: &Connection,
    database: &str,
    record: &str,
) -> Result<Option<(ClientId, bool)>, StoreError> {
    let row = q::FindImported::builder()
        .source_db(Some(database))
        .source_record(Some(record))
        .build()
        .query_opt(db)?;
    Ok(row.map(|r| (r.id, r.deleted)))
}

/// Whether exactly this content was already imported, answered or not.
fn seen(db: &Connection, client: ClientId, r: &SotisRecord) -> Result<bool, StoreError> {
    Ok(read_versions(db, client)?.iter().any(|v| {
        (&v.name, v.sex, &v.comment, &v.place, &v.parent)
            == (&r.name, r.sex, &r.comment, &r.place, &r.parent)
            && [v.jd, v.gmt, v.latitude, v.longitude] == [r.jd, r.gmt, r.latitude, r.longitude]
    }))
}
