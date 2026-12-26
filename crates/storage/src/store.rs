use std::path::Path;

use astro_core::Settings;
use geo_time::{Civil, Moment, Zones, civil_at, jd_of, tzdb_version};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, TransactionBehavior, params};

use crate::sotis::SotisRecord;
use crate::{
    Client, ClientDraft, ClientId, Collection, Place, SourceTime, SourceVersion, StoreError,
    TimeChoice, TimeStatus, VersionState,
};

pub(crate) const APPLICATION_ID: i32 = 0x534F_5449; // "SOTI"
pub(crate) const SCHEMA_VERSION: i32 = 1;
const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");
const DEFAULT_SETTINGS: &str = "default_settings";

pub struct Store {
    pub(crate) db: Connection,
}

pub(crate) fn configure(db: &Connection) -> Result<(), StoreError> {
    db.busy_timeout(std::time::Duration::from_secs(5))?;
    db.pragma_update(None, "foreign_keys", true)?;
    db.pragma_update(None, "synchronous", "FULL")?;
    Ok(())
}

pub(crate) fn pragma(db: &Connection, name: &str) -> Result<i32, StoreError> {
    Ok(db.pragma_query_value(None, name, |r| r.get(0))?)
}

impl Store {
    pub fn open(file: &Path) -> Result<Self, StoreError> {
        let mut db = Connection::open(file)?;
        configure(&db)?;
        let version = pragma(&db, "user_version")?;
        if version > SCHEMA_VERSION {
            return Err(StoreError::TooNew);
        }
        if version == 0 {
            let tx = db.transaction_with_behavior(TransactionBehavior::Exclusive)?;
            tx.execute_batch(include_str!("schema.sql"))?;
            tx.pragma_update(None, "application_id", APPLICATION_ID)?;
            tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
            tx.execute("INSERT INTO collection(name) VALUES ('Мои клиенты')", [])?;
            tx.commit()?;
        }
        Ok(Self { db })
    }

    pub(crate) fn write(&mut self) -> Result<Transaction<'_>, StoreError> {
        Ok(self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?)
    }

    /// Settings given to new and imported records. Existing records keep their own.
    pub fn default_settings(&self) -> Result<Settings, StoreError> {
        read_default_settings(&self.db)
    }

    pub fn set_default_settings(&mut self, settings: &Settings) -> Result<(), StoreError> {
        self.db.execute(
            "INSERT INTO app_setting VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![DEFAULT_SETTINGS, serde_json::to_string(settings)?],
        )?;
        Ok(())
    }

    pub fn collections(&self) -> Result<Vec<Collection>, StoreError> {
        let mut statement = self.db.prepare(
            "SELECT id, name, (SELECT count(*) FROM client
                WHERE collection_id = collection.id AND NOT deleted AND NOT is_folder)
             FROM collection ORDER BY id",
        )?;
        let rows = statement.query_map([], |r| {
            Ok(Collection {
                id: r.get(0)?,
                name: r.get(1)?,
                count: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn add_collection(&mut self, name: &str) -> Result<i64, StoreError> {
        self.db
            .execute("INSERT INTO collection(name) VALUES (?1)", [name.trim()])?;
        Ok(self.db.last_insert_rowid())
    }

    pub fn rename_collection(&mut self, id: i64, name: &str) -> Result<(), StoreError> {
        one(self.db.execute(
            "UPDATE collection SET name=?2 WHERE id=?1",
            params![id, name.trim()],
        )?)
    }

    /// Records and folders of a collection, by name.
    pub fn clients(&self, collection_id: i64) -> Result<Vec<Client>, StoreError> {
        let mut statement = self.db.prepare(&format!(
            "{SELECT_CLIENT} WHERE c.collection_id = ?1 AND NOT c.deleted"
        ))?;
        let rows = statement.query_map([collection_id], client_row)?;
        let mut clients: Vec<Client> = rows
            .map(|r| r?.into_client())
            .collect::<Result<_, StoreError>>()?;
        // SQLite compares only ASCII without case.
        clients.sort_by_cached_key(|c| (c.name.to_lowercase(), c.id));
        Ok(clients)
    }

    pub fn client(&self, id: ClientId) -> Result<Client, StoreError> {
        read_client(&self.db, id)
    }

    pub fn add_client(
        &mut self,
        collection_id: i64,
        parent_id: Option<ClientId>,
        draft: &ClientDraft,
    ) -> Result<ClientId, StoreError> {
        let jd = check_draft(draft)?;
        let tx = self.write()?;
        check_parent(&tx, collection_id, parent_id, None)?;
        tx.execute(
            "INSERT INTO client(collection_id, parent_id, name, sex, comment, local_time, zone,
                offset_seconds, jd_ut, time_status, place, latitude, longitude, settings,
                tzdb_version, engine_version, user_edited)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,1)",
            params![
                collection_id,
                parent_id,
                draft.name.trim(),
                draft.sex,
                draft.comment,
                civil_text(draft.time.local),
                draft.time.zone,
                draft.time.offset_seconds,
                jd,
                TimeStatus::Confirmed,
                draft.place.name,
                draft.place.latitude,
                draft.place.longitude,
                serde_json::to_string(&draft.settings)?,
                tzdb_version(),
                ENGINE_VERSION,
            ],
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok(id)
    }

    pub fn add_folder(
        &mut self,
        collection_id: i64,
        parent_id: Option<ClientId>,
        name: &str,
    ) -> Result<ClientId, StoreError> {
        let settings = serde_json::to_string(&self.default_settings()?)?;
        let tx = self.write()?;
        check_parent(&tx, collection_id, parent_id, None)?;
        tx.execute(
            "INSERT INTO client(collection_id, parent_id, is_folder, name, time_status, settings,
                tzdb_version, engine_version, user_edited)
             VALUES (?1,?2,1,?3,?4,?5,?6,?7,1)",
            params![
                collection_id,
                parent_id,
                name.trim(),
                TimeStatus::Missing,
                settings,
                tzdb_version(),
                ENGINE_VERSION
            ],
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok(id)
    }

    /// Saves an edit. The time counts as confirmed only when the user changed it or it already
    /// was; editing a name does not confirm anything.
    pub fn update_client(&mut self, id: ClientId, draft: &ClientDraft) -> Result<(), StoreError> {
        let tx = self.write()?;
        let old = read_client(&tx, id)?;
        let same_time = old.local == Some(draft.time.local)
            && old.zone == draft.time.zone
            && old.offset_seconds == Some(draft.time.offset_seconds);
        let jd = check_draft(draft)?;
        // An imported moment may hold fractions of a second that the form does not show.
        let jd = if same_time {
            old.jd_ut.unwrap_or(jd)
        } else {
            jd
        };
        let status = if same_time {
            old.time_status
        } else {
            TimeStatus::Confirmed
        };
        let tzdb = if same_time {
            old.tzdb_version
        } else {
            tzdb_version()
        };
        tx.execute(
            "UPDATE client SET is_folder=0, name=?2, sex=?3, comment=?4, local_time=?5, zone=?6,
                offset_seconds=?7, jd_ut=?8, time_status=?9, place=?10, latitude=?11, longitude=?12,
                settings=?13, tzdb_version=?14, engine_version=?15, user_edited=1
             WHERE id=?1",
            params![
                id,
                draft.name.trim(),
                draft.sex,
                draft.comment,
                civil_text(draft.time.local),
                draft.time.zone,
                draft.time.offset_seconds,
                jd,
                status,
                draft.place.name,
                draft.place.latitude,
                draft.place.longitude,
                serde_json::to_string(&draft.settings)?,
                tzdb,
                ENGINE_VERSION,
            ],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn rename(&mut self, id: ClientId, name: &str) -> Result<(), StoreError> {
        one(self.db.execute(
            "UPDATE client SET name=?2, user_edited=1 WHERE id=?1 AND NOT deleted",
            params![id, name.trim()],
        )?)
    }

    pub fn move_client(
        &mut self,
        id: ClientId,
        parent_id: Option<ClientId>,
    ) -> Result<(), StoreError> {
        let tx = self.write()?;
        let client = read_client(&tx, id)?;
        check_parent(&tx, client.collection_id, parent_id, Some(id))?;
        tx.execute(
            "UPDATE client SET parent_id=?2, user_edited=1 WHERE id=?1",
            params![id, parent_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Hides a record; its children move one level up. Imported records stay known, so a repeated
    /// import does not bring them back.
    pub fn delete_client(&mut self, id: ClientId) -> Result<(), StoreError> {
        let tx = self.write()?;
        let client = read_client(&tx, id)?;
        tx.execute(
            "UPDATE client SET parent_id=?2 WHERE parent_id=?1",
            params![id, client.parent_id],
        )?;
        tx.execute(
            "UPDATE client SET deleted=1 WHERE id=?1 AND source_db IS NOT NULL",
            [id],
        )?;
        tx.execute("DELETE FROM client WHERE id=?1 AND source_db IS NULL", [id])?;
        tx.commit()?;
        Ok(())
    }

    /// Remembers which ephemeris produced the chart of a record.
    pub fn record_ephemeris(&mut self, id: ClientId, version: &str) -> Result<(), StoreError> {
        self.db.execute(
            "UPDATE client SET ephemeris_version=?2, engine_version=?3
             WHERE id=?1 AND (ephemeris_version, engine_version) IS NOT (?2, ?3)",
            params![id, version, ENGINE_VERSION],
        )?;
        Ok(())
    }

    /// Confirms the time of a record. `version` selects one of the source versions; without it
    /// the current source moment is meant. UTC is kept exactly as in the source.
    pub fn confirm_time(
        &mut self,
        id: ClientId,
        version: Option<i64>,
        zones: &Zones,
    ) -> Result<(), StoreError> {
        let tx = self.write()?;
        confirm(&tx, id, version, zones)?;
        tx.commit()?;
        Ok(())
    }

    /// Confirms several records with a lost offset at once. All or nothing.
    pub fn confirm_lost_offsets(
        &mut self,
        ids: &[ClientId],
        zones: &Zones,
    ) -> Result<(), StoreError> {
        let tx = self.write()?;
        for &id in ids {
            // Only this group has a confirmed UTC; the others are reviewed one by one.
            if read_client(&tx, id)?.time_status != TimeStatus::OffsetLost {
                return Err(StoreError::NotFound);
            }
            confirm(&tx, id, None, zones)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Marks the shown moment of a provisional record as checked by the user.
    pub fn confirm_shown_time(&mut self, id: ClientId) -> Result<(), StoreError> {
        one(self.db.execute(
            "UPDATE client SET time_status=?2, user_edited=1 WHERE id=?1 AND time_status=?3",
            params![id, TimeStatus::Confirmed, TimeStatus::Unverified],
        )?)
    }

    /// Everything Sotis ever said about a record, the accepted version first.
    pub fn source_versions(
        &self,
        id: ClientId,
        zones: &Zones,
    ) -> Result<Vec<SourceVersion>, StoreError> {
        let mut statement = self.db.prepare(&format!(
            "{SELECT_VERSION} WHERE client_id=?1 ORDER BY state <> 'accepted', id"
        ))?;
        let rows = statement
            .query_map([id], version_row)?
            .collect::<Result<Vec<_>, _>>()?;
        rows.into_iter()
            .map(|v| {
                let place = v.place();
                let time = match v.jd {
                    Some(jd) => source_time(jd, v.gmt.unwrap_or(0.0), place.as_ref(), zones).ok(),
                    None => None,
                };
                Ok(SourceVersion {
                    id: v.id,
                    file: v.file,
                    state: v.state,
                    name: v.name,
                    comment: v.comment,
                    place,
                    time,
                })
            })
            .collect()
    }

    /// Answers a question about a changed source record.
    /// Accepting copies the source values; rejecting keeps the current ones.
    pub fn resolve_version(
        &mut self,
        version: i64,
        accept: bool,
        zones: &Zones,
    ) -> Result<(), StoreError> {
        let tx = self.write()?;
        let v = tx
            .query_row(
                &format!("{SELECT_VERSION} WHERE id=?1 AND state='pending'"),
                [version],
                version_row,
            )
            .optional()?
            .ok_or(StoreError::NotFound)?;
        if accept {
            let old = read_accepted(&tx, v.client_id)?;
            tx.execute(
                "UPDATE source_version SET state='rejected' WHERE client_id=?1 AND state='accepted'",
                [v.client_id],
            )?;
            tx.execute(
                "UPDATE source_version SET state='accepted' WHERE id=?1",
                [version],
            )?;
            tx.execute(
                "UPDATE client SET name=?2, comment=?3, deleted=0 WHERE id=?1",
                params![v.client_id, v.name, v.comment],
            )?;
            if (old.jd, old.gmt, old.latitude, old.longitude)
                != (v.jd, v.gmt, v.latitude, v.longitude)
            {
                // A new moment cancels an earlier confirmation.
                set_source_moment(&tx, &v, zones)?;
            }
        } else {
            tx.execute(
                "UPDATE source_version SET state='rejected' WHERE id=?1",
                [version],
            )?;
        }
        refresh_conflict(&tx, v.client_id, zones)?;
        tx.commit()?;
        Ok(())
    }
}

fn one(changed: usize) -> Result<(), StoreError> {
    if changed == 1 {
        Ok(())
    } else {
        Err(StoreError::NotFound)
    }
}

pub(crate) fn read_default_settings(db: &Connection) -> Result<Settings, StoreError> {
    let saved: Option<String> = db
        .query_row(
            "SELECT value FROM app_setting WHERE key=?1",
            [DEFAULT_SETTINGS],
            |r| r.get(0),
        )
        .optional()?;
    Ok(saved
        .map(|s| serde_json::from_str(&s))
        .transpose()?
        .unwrap_or_default())
}

fn check_draft(draft: &ClientDraft) -> Result<f64, StoreError> {
    let Place {
        latitude,
        longitude,
        ..
    } = draft.place;
    if !(-90.0..=90.0).contains(&latitude) || !(-180.0..=180.0).contains(&longitude) {
        return Err(StoreError::BadPlace);
    }
    let TimeChoice {
        local,
        offset_seconds,
        ..
    } = draft.time;
    Ok(jd_of(local, offset_seconds)?.jd_ut)
}

fn check_parent(
    db: &Connection,
    collection_id: i64,
    parent_id: Option<ClientId>,
    child: Option<ClientId>,
) -> Result<(), StoreError> {
    let mut next = parent_id;
    while let Some(id) = next {
        if Some(id) == child {
            return Err(StoreError::BadParent);
        }
        let parent = read_client(db, id)?;
        if parent.collection_id != collection_id {
            return Err(StoreError::BadParent);
        }
        next = parent.parent_id;
    }
    Ok(())
}

fn civil_text(c: Civil) -> String {
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        c.year, c.month, c.day, c.hour, c.minute, c.second
    )
}

fn civil_parse(text: &str) -> Option<Civil> {
    let n = |range: std::ops::Range<usize>| text.get(range)?.parse::<i16>().ok();
    let small = |range| i8::try_from(n(range)?).ok();
    Some(Civil {
        year: n(0..4)?,
        month: small(5..7)?,
        day: small(8..10)?,
        hour: small(11..13)?,
        minute: small(14..16)?,
        second: small(17..19)?,
    })
}

const SELECT_CLIENT: &str = "SELECT c.*, (SELECT count(*) FROM source_version v
    WHERE v.client_id = c.id AND v.state = 'pending') AS pending FROM client c";

/// A row whose settings are not parsed yet.
struct ClientRow {
    client: Client,
    settings: String,
}

impl ClientRow {
    fn into_client(self) -> Result<Client, StoreError> {
        Ok(Client {
            settings: serde_json::from_str(&self.settings)?,
            ..self.client
        })
    }
}

fn client_row(r: &Row<'_>) -> rusqlite::Result<ClientRow> {
    let place = match (r.get("latitude")?, r.get("longitude")?) {
        (Some(latitude), Some(longitude)) => Some(Place {
            name: r.get("place")?,
            latitude,
            longitude,
        }),
        _ => None,
    };
    let local: Option<String> = r.get("local_time")?;
    Ok(ClientRow {
        settings: r.get("settings")?,
        client: Client {
            id: r.get("id")?,
            collection_id: r.get("collection_id")?,
            parent_id: r.get("parent_id")?,
            is_folder: r.get("is_folder")?,
            name: r.get("name")?,
            sex: r.get("sex")?,
            comment: r.get("comment")?,
            local: local.as_deref().and_then(civil_parse),
            zone: r.get("zone")?,
            offset_seconds: r.get("offset_seconds")?,
            jd_ut: r.get("jd_ut")?,
            time_status: r.get("time_status")?,
            place,
            settings: Settings::default(),
            tzdb_version: r.get("tzdb_version")?,
            engine_version: r.get("engine_version")?,
            ephemeris_version: r.get("ephemeris_version")?,
            from_sotis: r.get::<_, Option<String>>("source_db")?.is_some(),
            pending: r.get("pending")?,
        },
    })
}

pub(crate) fn read_client(db: &Connection, id: ClientId) -> Result<Client, StoreError> {
    db.query_row(
        &format!("{SELECT_CLIENT} WHERE c.id=?1 AND NOT c.deleted"),
        [id],
        client_row,
    )
    .optional()?
    .ok_or(StoreError::NotFound)?
    .into_client()
}

const SELECT_VERSION: &str = "SELECT id, client_id, file, state, time_confirmed, name, comment,
    place, jd, gmt, latitude, longitude FROM source_version";

pub(crate) struct VersionRow {
    pub id: i64,
    pub client_id: ClientId,
    pub file: String,
    pub state: VersionState,
    pub time_confirmed: bool,
    pub name: String,
    pub comment: String,
    pub place_name: String,
    pub jd: Option<f64>,
    pub gmt: Option<f64>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
}

impl VersionRow {
    fn place(&self) -> Option<Place> {
        Some(Place {
            name: self.place_name.clone(),
            latitude: self.latitude?,
            longitude: self.longitude?,
        })
    }
}

fn version_row(r: &Row<'_>) -> rusqlite::Result<VersionRow> {
    Ok(VersionRow {
        id: r.get(0)?,
        client_id: r.get(1)?,
        file: r.get(2)?,
        state: r.get(3)?,
        time_confirmed: r.get(4)?,
        name: r.get(5)?,
        comment: r.get(6)?,
        place_name: r.get(7)?,
        jd: r.get(8)?,
        gmt: r.get(9)?,
        latitude: r.get(10)?,
        longitude: r.get(11)?,
    })
}

fn read_accepted(db: &Connection, client: ClientId) -> Result<VersionRow, StoreError> {
    db.query_row(
        &format!("{SELECT_VERSION} WHERE client_id=?1 AND state='accepted'"),
        [client],
        version_row,
    )
    .optional()?
    .ok_or(StoreError::NotFound)
}

fn gmt_seconds(gmt: f64) -> i32 {
    (gmt * 86400.0).round() as i32
}

fn source_time(
    jd_ut: f64,
    gmt: f64,
    place: Option<&Place>,
    zones: &Zones,
) -> Result<SourceTime, StoreError> {
    let source_offset_seconds = gmt_seconds(gmt);
    let zone = place.and_then(|p| zones.at(p.latitude, p.longitude));
    let proposed_offset_seconds = match &zone {
        Some(z) => zones.offset_at(z, jd_ut)?,
        None => source_offset_seconds,
    };
    let local = |offset_seconds| {
        civil_at(Moment {
            jd_ut,
            offset_seconds,
        })
    };
    Ok(SourceTime {
        jd_ut,
        source_offset_seconds,
        source_local: local(source_offset_seconds)?,
        zone,
        proposed_offset_seconds,
        proposed_local: local(proposed_offset_seconds)?,
    })
}

/// Rules 3, 4, 7 and 8 of docs/stage-0/import-rules.md.
fn classify(record: &VersionRow, zones: &Zones) -> TimeStatus {
    let Some(place) = record.place() else {
        return TimeStatus::Missing;
    };
    let Some(jd) = record.jd else {
        return TimeStatus::Missing;
    };
    let Ok(time) = source_time(jd, record.gmt.unwrap_or(0.0), Some(&place), zones) else {
        return TimeStatus::NeedsReview;
    };
    // Historical offsets differ by seconds between databases.
    let fits = (time.source_offset_seconds - time.proposed_offset_seconds).abs() < 60;
    let lost = time.source_offset_seconds == 0 && !fits;
    match (fits, record.time_confirmed) {
        _ if time.zone.is_none() => TimeStatus::NeedsReview,
        (true, true) => TimeStatus::Verified,
        (true, false) => TimeStatus::Unverified,
        (false, true) if lost => TimeStatus::OffsetLost,
        (false, _) => TimeStatus::NeedsReview,
    }
}

/// Puts the moment of a source version into the working fields, as Sotis stored it.
fn set_source_moment(
    db: &Connection,
    version: &VersionRow,
    zones: &Zones,
) -> Result<(), StoreError> {
    let status = classify(version, zones);
    let place = version.place();
    let time = version
        .jd
        .and_then(|jd| source_time(jd, version.gmt.unwrap_or(0.0), place.as_ref(), zones).ok());
    // The zone is written only when it agrees with the stored offset.
    let zone = time
        .as_ref()
        .filter(|_| status.allows_chart())
        .and_then(|t| t.zone.clone());
    db.execute(
        "UPDATE client SET local_time=?2, zone=?3, offset_seconds=?4, jd_ut=?5, time_status=?6,
            place=?7, latitude=?8, longitude=?9, tzdb_version=?10 WHERE id=?1",
        params![
            version.client_id,
            time.as_ref().map(|t| civil_text(t.source_local)),
            zone,
            time.as_ref().map(|t| t.source_offset_seconds),
            version.jd,
            status,
            version.place_name,
            version.latitude,
            version.longitude,
            tzdb_version(),
        ],
    )?;
    Ok(())
}

/// Blocks the chart while sources disagree about the moment and the user has not decided;
/// unblocks it when no such question is left.
pub(crate) fn refresh_conflict(
    db: &Connection,
    client: ClientId,
    zones: &Zones,
) -> Result<(), StoreError> {
    let status: TimeStatus = db.query_row(
        "SELECT time_status FROM client WHERE id=?1",
        [client],
        |r| r.get(0),
    )?;
    if status == TimeStatus::Confirmed {
        return Ok(());
    }
    let accepted = read_accepted(db, client)?;
    let disputed: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM source_version WHERE client_id=?1 AND state='pending'
            AND (jd, gmt, latitude, longitude) IS NOT (?2, ?3, ?4, ?5))",
        params![
            client,
            accepted.jd,
            accepted.gmt,
            accepted.latitude,
            accepted.longitude
        ],
        |r| r.get(0),
    )?;
    let status = if disputed {
        TimeStatus::Conflict
    } else {
        classify(&accepted, zones)
    };
    db.execute(
        "UPDATE client SET time_status=?2 WHERE id=?1",
        params![client, status],
    )?;
    Ok(())
}

fn confirm(
    db: &Connection,
    id: ClientId,
    version: Option<i64>,
    zones: &Zones,
) -> Result<(), StoreError> {
    let accepted = read_accepted(db, id)?;
    let chosen = match version {
        None => accepted,
        Some(v) => db
            .query_row(
                &format!("{SELECT_VERSION} WHERE id=?1 AND client_id=?2"),
                [v, id],
                version_row,
            )
            .optional()?
            .ok_or(StoreError::NotFound)?,
    };
    let place = chosen.place().ok_or(StoreError::BadPlace)?;
    let jd = chosen.jd.ok_or(StoreError::NotFound)?;
    let time = source_time(jd, chosen.gmt.unwrap_or(0.0), Some(&place), zones)?;
    // Every version about the moment is answered by this choice.
    db.execute(
        "UPDATE source_version SET state='rejected' WHERE client_id=?1 AND id<>?2",
        [id, chosen.id],
    )?;
    db.execute(
        "UPDATE source_version SET state='accepted' WHERE id=?1",
        [chosen.id],
    )?;
    db.execute(
        "UPDATE client SET local_time=?2, zone=?3, offset_seconds=?4, jd_ut=?5, time_status=?6,
            place=?7, latitude=?8, longitude=?9, tzdb_version=?10, user_edited=1 WHERE id=?1",
        params![
            id,
            civil_text(time.proposed_local),
            time.zone,
            time.proposed_offset_seconds,
            jd,
            TimeStatus::Confirmed,
            place.name,
            place.latitude,
            place.longitude,
            tzdb_version(),
        ],
    )?;
    Ok(())
}

/// Adds a record seen for the first time.
pub(crate) fn insert_source(
    db: &Connection,
    collection: i64,
    record: &SotisRecord,
    version: &VersionSource<'_>,
    settings: &str,
    zones: &Zones,
) -> Result<ClientId, StoreError> {
    let sex = match record.sex {
        Some(0) => crate::Sex::Female,
        Some(1) => crate::Sex::Male,
        _ => crate::Sex::Unspecified,
    };
    // Sotis keeps folders in the same table, without a moment and a place.
    let folder = record.jd.is_none() && record.latitude.is_none();
    db.execute(
        "INSERT INTO client(collection_id, is_folder, name, sex, comment, time_status, settings,
            tzdb_version, engine_version, source_db, source_record)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
        params![
            collection,
            folder,
            record.name,
            sex,
            record.comment,
            TimeStatus::Missing,
            settings,
            tzdb_version(),
            ENGINE_VERSION,
            record.database,
            record.ids,
        ],
    )?;
    let id = db.last_insert_rowid();
    insert_version(db, id, record, version, VersionState::Accepted)?;
    set_source_moment(db, &read_accepted(db, id)?, zones)?;
    Ok(id)
}

pub(crate) struct VersionSource<'a> {
    pub file: &'a str,
    pub time_confirmed: bool,
}

pub(crate) fn insert_version(
    db: &Connection,
    client: ClientId,
    record: &SotisRecord,
    source: &VersionSource<'_>,
    state: VersionState,
) -> Result<(), StoreError> {
    db.execute(
        "INSERT INTO source_version(client_id, file, state, time_confirmed, name, sex, comment,
            place, jd, gmt, latitude, longitude, parent)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
        params![
            client,
            source.file,
            state,
            source.time_confirmed,
            record.name,
            record.sex,
            record.comment,
            record.place,
            record.jd,
            record.gmt,
            record.latitude,
            record.longitude,
            record.parent,
        ],
    )?;
    Ok(())
}
