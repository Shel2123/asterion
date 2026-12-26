use std::io::Read;
use std::path::Path;

use geo_time::Zones;
use rusqlite::Connection;

use crate::queries as q;
use crate::sdb;
use crate::sotis::{Evidence, SotisDatabase, SotisRecord, backups_beside, read_database};
use crate::store::{
    VersionSource, insert_source, insert_version, read_client, read_default_settings,
    read_versions, refresh_conflict,
};
use crate::{ClientId, Sex, Store, StoreError, VersionState};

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
    /// Imports `Sotis.db` or an exported `.sdb` in one transaction. The source is only read.
    /// Backups and saved charts beside `Sotis.db` serve as evidence about the time.
    pub fn import_sotis(&mut self, file: &Path, zones: &Zones) -> Result<ImportReport, StoreError> {
        if !is_sqlite(file)? {
            let text = std::fs::read(file)?;
            let text = String::from_utf8(text).map_err(|_| StoreError::NotSotis)?;
            let source = Source {
                file: file_name(file),
                content: sdb::read(&text)?,
                evidence: Evidence::default(),
                backups: Vec::new(),
                rounded: true,
            };
            return self.merge(&source, zones);
        }
        let source = Source {
            file: file_name(file),
            content: read_database(file)?,
            evidence: Evidence::collect(file),
            // A backup that cannot be read is no reason to refuse the main file.
            backups: backups_beside(file)
                .into_iter()
                .filter(|b| b != file)
                .filter_map(|b| Some((file_name(&b), read_database(&b).ok()?.1)))
                .collect(),
            rounded: false,
        };
        self.merge(&source, zones)
    }

    fn merge(&mut self, from: &Source, zones: &Zones) -> Result<ImportReport, StoreError> {
        let (databases, records) = &from.content;
        let tx = self.write()?;
        let settings = serde_json::to_string(&read_default_settings(&tx)?)?;
        // An empty database is worth showing too; one whose records are all known elsewhere is not.
        for d in databases {
            if !records.iter().any(|r| r.database == d.ids) {
                collection_for(&tx, d)?;
            }
        }

        let mut report = ImportReport::default();
        let mut fresh = Vec::new();
        for record in records {
            let version = VersionSource {
                file: &from.file,
                time_confirmed: from.evidence.confirms(record),
            };
            let client = match find(&tx, &record.database, &record.ids, from.rounded)? {
                None => {
                    let database = databases.iter().find(|d| d.ids == record.database);
                    let collection = collection_for(&tx, database.ok_or(StoreError::NotSotis)?)?;
                    let id = insert_source(&tx, collection, record, &version, &settings, zones)?;
                    report.added += 1;
                    fresh.push((id, record));
                    id
                }
                Some(Found { id, deleted, .. }) => {
                    let known = seen(&tx, id, record, from.rounded)?
                        || (from.rounded && !deleted && is_current(&tx, id, record)?);
                    if !known {
                        if read_versions(&tx, id)?.is_empty() {
                            keep_current(&tx, id)?;
                        }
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
            for (name, old) in &from.backups {
                for other in old.iter().filter(|o| {
                    (&o.database, &o.ids) == (&record.database, &record.ids)
                        && !o.same_moment(record)
                }) {
                    if !seen(&tx, client, other, false)? {
                        let version = VersionSource {
                            file: name,
                            time_confirmed: from.evidence.confirms(other),
                        };
                        insert_version(&tx, client, other, &version, VersionState::Pending)?;
                    }
                }
            }
            if !read_versions(&tx, client)?.is_empty() {
                refresh_conflict(&tx, client, zones)?;
            }
        }
        // Parents are linked after all records exist, because a child may come first.
        for (id, record) in fresh {
            // The parent may have been moved to another database since the first import.
            if let Some(parent) = find(&tx, &record.database, &record.parent, from.rounded)?
                && !parent.deleted
                && parent.id != id
                && parent.collection == read_client(&tx, id)?.collection_id
            {
                q::SetParent::builder()
                    .parent_id(Some(parent.id))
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

/// What is being imported.
struct Source {
    file: String,
    content: (Vec<SotisDatabase>, Vec<SotisRecord>),
    evidence: Evidence,
    backups: Vec<(String, Vec<SotisRecord>)>,
    /// The file keeps whole seconds and five decimals of a degree.
    rounded: bool,
}

fn is_sqlite(file: &Path) -> Result<bool, StoreError> {
    let mut head = Vec::new();
    std::fs::File::open(file)?.take(16).read_to_end(&mut head)?;
    Ok(head == b"SQLite format 3\0")
}

/// The collection of a source database, made when it is not here yet.
fn collection_for(db: &Connection, d: &SotisDatabase) -> Result<i64, StoreError> {
    let own = q::FindExchangedCollection::builder()
        .exchange_id(Some(&d.ids))
        .build()
        .query_opt(db)?;
    if let Some(own) = own {
        return Ok(own.id);
    }
    q::AddSourceCollection::builder()
        .name(&d.name)
        .source_id(Some(&d.ids))
        .build()
        .execute(db)?;
    let found = q::FindSourceCollection::builder()
        .source_id(Some(&d.ids))
        .build()
        .query_one(db)?;
    Ok(found.id)
}

struct Found {
    id: ClientId,
    /// Deleted here, but still known.
    deleted: bool,
    collection: i64,
}

/// The key is baser.ids + base.ids. Sotis reuses row numbers, so they never identify a record.
/// A record of this program is recognised by the identifier it got when it was exported.
/// An exported file may hold it under the database it was moved to, so there the identifier of the
/// record is enough: Sotis makes it unique.
fn find(
    db: &Connection,
    database: &str,
    record: &str,
    exported: bool,
) -> Result<Option<Found>, StoreError> {
    if record.is_empty() {
        return Ok(None);
    }
    let imported = q::FindImported::builder()
        .source_db(Some(database))
        .source_record(Some(record))
        .build()
        .query_opt(db)?;
    if let Some(r) = imported {
        return Ok(Some(Found {
            id: r.id,
            deleted: r.deleted,
            collection: r.collection_id,
        }));
    }
    if !exported {
        return Ok(None);
    }
    let moved = q::FindSourceRecord::builder()
        .source_record(Some(record))
        .build()
        .query_opt(db)?;
    if let Some(r) = moved {
        return Ok(Some(Found {
            id: r.id,
            deleted: r.deleted,
            collection: r.collection_id,
        }));
    }
    let own = q::FindExchanged::builder()
        .exchange_id(Some(record))
        .build()
        .query_opt(db)?;
    Ok(own.map(|r| Found {
        id: r.id,
        deleted: r.deleted,
        collection: r.collection_id,
    }))
}

/// Whether exactly this content was already imported, answered or not.
fn seen(
    db: &Connection,
    client: ClientId,
    r: &SotisRecord,
    rounded: bool,
) -> Result<bool, StoreError> {
    Ok(read_versions(db, client)?.into_iter().any(|v| {
        let old = SotisRecord {
            database: String::new(),
            ids: String::new(),
            parent: v.parent,
            name: v.name,
            sex: v.sex,
            comment: v.comment,
            place: v.place,
            jd: v.jd,
            gmt: v.gmt,
            latitude: v.latitude,
            longitude: v.longitude,
        };
        same_content(&old, r, rounded)
    }))
}

fn same_content(old: &SotisRecord, new: &SotisRecord, rounded: bool) -> bool {
    let near = |a: Option<f64>, b: Option<f64>, tolerance: f64| match (a, b) {
        (Some(a), Some(b)) => a == b || (rounded && (a - b).abs() <= tolerance),
        (None, None) => true,
        _ => false,
    };
    let lines = |s: &str| s.replace("\r\n", "\n").replace('\r', "\n");
    // An exported record without a moment has only a name.
    let only_name = rounded && old.jd.is_none() && new.jd.is_none();
    old.name == new.name
        && (only_name
            || (old.sex, &old.place, lines(&old.comment))
                == (new.sex, &new.place, lines(&new.comment)))
        && (rounded || old.parent == new.parent)
        && near(old.jd, new.jd, 1.1 / 86400.0)
        && near(old.gmt, new.gmt, 1.1 / 86400.0)
        && (only_name || near(old.latitude, new.latitude, 1.1e-5))
        && (only_name || near(old.longitude, new.longitude, 1.1e-5))
}

/// The working values of a record in the form of a source.
fn as_source(db: &Connection, id: ClientId) -> Result<SotisRecord, StoreError> {
    let c = read_client(db, id)?;
    let sex = match c.sex {
        Sex::Female => 0,
        Sex::Male => 1,
        Sex::Unspecified => 2,
    };
    Ok(SotisRecord {
        database: String::new(),
        ids: String::new(),
        parent: String::new(),
        name: c.name,
        sex: c.jd_ut.map(|_| sex),
        comment: c.comment,
        place: c
            .place
            .as_ref()
            .map_or_else(String::new, |p| p.name.clone()),
        jd: c.jd_ut,
        gmt: c.offset_seconds.map(|s| f64::from(s) / 86400.0),
        latitude: c.place.as_ref().map(|p| p.latitude),
        longitude: c.place.as_ref().map(|p| p.longitude),
    })
}

/// Whether the file says what the record already holds after an edit here.
fn is_current(db: &Connection, id: ClientId, r: &SotisRecord) -> Result<bool, StoreError> {
    Ok(same_content(&as_source(db, id)?, r, true))
}

/// A record made here has no source versions; its own values become the accepted one, so the user
/// can compare them with the file.
fn keep_current(db: &Connection, id: ClientId) -> Result<(), StoreError> {
    let source = VersionSource {
        file: "",
        time_confirmed: true,
    };
    insert_version(db, id, &as_source(db, id)?, &source, VersionState::Accepted)
}
