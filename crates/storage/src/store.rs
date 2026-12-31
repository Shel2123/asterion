use std::path::Path;

use astro_core::Settings;
use geo_time::{Civil, Moment, Zones, civil_at, jd_of, tzdb_version};
use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::queries::{self as q, GetClientRow, GetVersionRow};
use crate::sotis::SotisRecord;
use crate::{
    Client, ClientDraft, ClientId, Collection, Place, RecordFilter, Sex, SourceTime, SourceVersion,
    StoreError, TimeChoice, TimeStatus, VersionState,
};

pub(crate) const APPLICATION_ID: i32 = 0x534F_5449; // "SOTI"
pub(crate) const SCHEMA_VERSION: i32 = 2;
const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");
const DEFAULT_SETTINGS: &str = "default_settings";
const STYLE: &str = "style";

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

/// Creates the tables or brings them from an older version, all or nothing.
pub(crate) fn update_schema(db: &mut Connection) -> Result<(), StoreError> {
    let version = pragma(db, "user_version")?;
    if version > SCHEMA_VERSION {
        return Err(StoreError::TooNew);
    }
    if version == SCHEMA_VERSION {
        return Ok(());
    }
    let tx = db.transaction_with_behavior(TransactionBehavior::Exclusive)?;
    if version < 1 {
        tx.execute_batch(include_str!("schema.sql"))?;
        tx.pragma_update(None, "application_id", APPLICATION_ID)?;
        q::AddCollection::builder()
            .name("Мои клиенты")
            .build()
            .execute(&tx)?;
    }
    tx.execute_batch(include_str!("schema_2.sql"))?;
    tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    tx.commit()?;
    Ok(())
}

impl Store {
    pub fn open(file: &Path) -> Result<Self, StoreError> {
        let mut db = Connection::open(file)?;
        configure(&db)?;
        update_schema(&mut db)?;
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
        let value = serde_json::to_string(settings)?;
        q::SetSetting::builder()
            .key(DEFAULT_SETTINGS)
            .value(&value)
            .build()
            .execute(&self.db)?;
        Ok(())
    }

    /// The name of the chosen style. Nothing when there is none.
    pub fn chosen_style(&self) -> Result<Option<String>, StoreError> {
        let name = q::GetSetting::builder()
            .key(STYLE)
            .build()
            .query_opt(&self.db)?
            .map(|r| r.value);
        Ok(name.filter(|n| !n.is_empty()))
    }

    pub fn choose_style(&mut self, name: Option<&str>) -> Result<(), StoreError> {
        q::SetSetting::builder()
            .key(STYLE)
            .value(name.unwrap_or_default())
            .build()
            .execute(&self.db)?;
        Ok(())
    }

    pub fn collections(&self) -> Result<Vec<Collection>, StoreError> {
        let rows = q::ListCollections.query_many(&self.db)?;
        Ok(rows
            .into_iter()
            .map(|r| Collection {
                id: r.id,
                name: r.name,
                count: r.client_count as u32,
                sorts_by_date: r.sort_by_date,
            })
            .collect())
    }

    pub fn add_collection(&mut self, name: &str) -> Result<i64, StoreError> {
        q::AddCollection::builder()
            .name(name.trim())
            .build()
            .execute(&self.db)?;
        Ok(self.db.last_insert_rowid())
    }

    pub fn rename_collection(&mut self, id: i64, name: &str) -> Result<(), StoreError> {
        one(q::RenameCollection::builder()
            .name(name.trim())
            .id(id)
            .build()
            .execute(&self.db)?)
    }

    /// Records and folders of a collection, by name.
    pub fn clients(&self, collection_id: i64) -> Result<Vec<Client>, StoreError> {
        let query = q::ListClients::builder()
            .collection_id(collection_id)
            .build();
        // Both queries select every column of one table, so they share a row type.
        let rows = query
            .prepare(&self.db)?
            .query_map(query.as_params(), GetClientRow::from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        let mut clients = rows
            .into_iter()
            .map(|r| into_client(&self.db, r))
            .collect::<Result<Vec<_>, _>>()?;
        // SQLite ignores case only for ASCII, so names are sorted here.
        clients.sort_by_cached_key(|c| (c.name.to_lowercase(), c.id));
        Ok(clients)
    }

    /// Records with a moment that fit the filter, database by database.
    pub fn filter(&self, filter: &RecordFilter) -> Result<Vec<Client>, StoreError> {
        let comment = filter.comment.trim().to_lowercase();
        let mut found = Vec::new();
        for id in &filter.collections {
            found.extend(self.clients(*id)?.into_iter().filter(|c| {
                c.jd_ut.is_some()
                    && (filter.sexes.is_empty() || filter.sexes.contains(&c.sex))
                    && c.comment.to_lowercase().contains(&comment)
            }));
        }
        Ok(found)
    }

    pub fn client(&self, id: ClientId) -> Result<Client, StoreError> {
        read_client(&self.db, id)
    }

    /// Places of the newest records entered or edited here, without repeats.
    pub fn recent_places(&self, limit: u32) -> Result<Vec<Place>, StoreError> {
        let mut places: Vec<Place> = Vec::new();
        for r in q::ListRecentPlaces.query_many(&self.db)? {
            let (Some(latitude), Some(longitude)) = (r.latitude, r.longitude) else {
                continue;
            };
            let place = Place {
                name: r.place,
                latitude,
                longitude,
            };
            if places.len() < limit as usize && !places.contains(&place) {
                places.push(place);
            }
        }
        Ok(places)
    }

    pub fn add_client(
        &mut self,
        collection_id: i64,
        parent_id: Option<ClientId>,
        draft: &ClientDraft,
    ) -> Result<ClientId, StoreError> {
        let jd = check_draft(draft)?;
        let settings = serde_json::to_string(&draft.settings)?;
        let tx = self.write()?;
        check_parent(&tx, collection_id, parent_id, None)?;
        q::AddClient::builder()
            .collection_id(collection_id)
            .parent_id(parent_id)
            .is_folder(false)
            .name(draft.name.trim())
            .sex(draft.sex)
            .comment(&draft.comment)
            .settings(&settings)
            .tzdb_version(&tzdb_version())
            .engine_version(ENGINE_VERSION)
            .source_db(None)
            .source_record(None)
            .user_edited(true)
            .build()
            .execute(&tx)?;
        let id = tx.last_insert_rowid();
        Working::from_draft(draft, jd, TimeStatus::Confirmed, tzdb_version()).save(&tx, id)?;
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
        q::AddClient::builder()
            .collection_id(collection_id)
            .parent_id(parent_id)
            .is_folder(true)
            .name(name.trim())
            .sex(Sex::Unspecified)
            .comment("")
            .settings(&settings)
            .tzdb_version(&tzdb_version())
            .engine_version(ENGINE_VERSION)
            .source_db(None)
            .source_record(None)
            .user_edited(true)
            .build()
            .execute(&tx)?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok(id)
    }

    /// Saves an edit. The time counts as confirmed only when the user changed it or it already
    /// was; editing a name does not confirm anything.
    pub fn update_client(&mut self, id: ClientId, draft: &ClientDraft) -> Result<(), StoreError> {
        let entered = check_draft(draft)?;
        let settings = serde_json::to_string(&draft.settings)?;
        let tx = self.write()?;
        let old = read_client(&tx, id)?;
        let same_time = old.local == Some(draft.time.local)
            && old.zone == draft.time.zone
            && old.offset_seconds == Some(draft.time.offset_seconds);
        let moment = if same_time {
            // An imported moment may hold fractions of a second that the form does not show.
            let jd = old.jd_ut.unwrap_or(entered);
            Working::from_draft(draft, jd, old.time_status, old.tzdb_version)
        } else {
            Working::from_draft(draft, entered, TimeStatus::Confirmed, tzdb_version())
        };
        q::UpdateText::builder()
            .name(draft.name.trim())
            .sex(draft.sex)
            .comment(&draft.comment)
            .settings(&settings)
            .engine_version(ENGINE_VERSION)
            .id(id)
            .build()
            .execute(&tx)?;
        moment.save(&tx, id)?;
        tx.commit()?;
        Ok(())
    }

    pub fn rename(&mut self, id: ClientId, name: &str) -> Result<(), StoreError> {
        one(q::RenameClient::builder()
            .name(name.trim())
            .id(id)
            .build()
            .execute(&self.db)?)
    }

    /// Hides a record; its children move one level up. Imported records stay known, so a repeated
    /// import does not bring them back.
    pub fn delete_client(&mut self, id: ClientId) -> Result<(), StoreError> {
        let tx = self.write()?;
        let client = read_client(&tx, id)?;
        q::MoveChildren::builder()
            .new_parent(client.parent_id)
            .old_parent(Some(id))
            .build()
            .execute(&tx)?;
        q::HideImported::builder().id(id).build().execute(&tx)?;
        q::DeleteOwn::builder().id(id).build().execute(&tx)?;
        tx.commit()?;
        Ok(())
    }

    /// Remembers which ephemeris produced the chart of a record.
    pub fn record_ephemeris(&mut self, id: ClientId, version: &str) -> Result<(), StoreError> {
        one(q::SetEphemeris::builder()
            .ephemeris_version(version)
            .engine_version(ENGINE_VERSION)
            .id(id)
            .build()
            .execute(&self.db)?)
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
        let tx = self.write()?;
        if read_client(&tx, id)?.time_status != TimeStatus::Unverified {
            return Err(StoreError::NotFound);
        }
        set_status(&tx, id, TimeStatus::Confirmed)?;
        q::MarkEdited::builder().id(id).build().execute(&tx)?;
        tx.commit()?;
        Ok(())
    }

    /// Everything Sotis ever said about a record, the accepted version first.
    pub fn source_versions(
        &self,
        id: ClientId,
        zones: &Zones,
    ) -> Result<Vec<SourceVersion>, StoreError> {
        let versions = read_versions(&self.db, id)?;
        Ok(versions
            .into_iter()
            .map(|v| SourceVersion {
                id: v.id,
                state: v.state,
                place: place_of(&v),
                time: source_time(&v, zones).ok(),
                file: v.file,
                name: v.name,
                comment: v.comment,
            })
            .collect())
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
        let new = q::GetVersion::builder()
            .id(version)
            .build()
            .query_opt(&tx)?
            .filter(|v| v.state == VersionState::Pending)
            .ok_or(StoreError::NotFound)?;
        if accept {
            let old = read_accepted(&tx, new.client_id)?;
            set_state(&tx, old.id, VersionState::Rejected)?;
            set_state(&tx, new.id, VersionState::Accepted)?;
            q::SetSourceText::builder()
                .name(&new.name)
                .comment(&new.comment)
                .id(new.client_id)
                .build()
                .execute(&tx)?;
            if raw_moment(&old) != raw_moment(&new) {
                // A new moment cancels an earlier confirmation.
                Working::from_source(&new, zones).save(&tx, new.client_id)?;
            }
        } else {
            set_state(&tx, new.id, VersionState::Rejected)?;
        }
        refresh_conflict(&tx, new.client_id, zones)?;
        tx.commit()?;
        Ok(())
    }
}

pub(crate) fn one(changed: usize) -> Result<(), StoreError> {
    if changed == 1 {
        Ok(())
    } else {
        Err(StoreError::NotFound)
    }
}

fn set_state(db: &Connection, version: i64, state: VersionState) -> Result<(), StoreError> {
    one(q::SetVersionState::builder()
        .state(state)
        .id(version)
        .build()
        .execute(db)?)
}

fn set_status(db: &Connection, id: ClientId, status: TimeStatus) -> Result<(), StoreError> {
    one(q::SetTimeStatus::builder()
        .time_status(status)
        .id(id)
        .build()
        .execute(db)?)
}

pub(crate) fn read_default_settings(db: &Connection) -> Result<Settings, StoreError> {
    let saved = q::GetSetting::builder()
        .key(DEFAULT_SETTINGS)
        .build()
        .query_opt(db)?;
    Ok(saved
        .map(|s| serde_json::from_str(&s.value))
        .transpose()?
        .unwrap_or_default())
}

/// Returns UTC of the entered time.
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

pub(crate) fn check_parent(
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

/// The moment and place a chart is built from.
#[derive(Default)]
struct Working {
    local: Option<Civil>,
    zone: Option<String>,
    offset_seconds: Option<i32>,
    jd_ut: Option<f64>,
    place: Option<Place>,
    status: Option<TimeStatus>,
    tzdb_version: String,
}

impl Working {
    fn from_draft(draft: &ClientDraft, jd_ut: f64, status: TimeStatus, tzdb: String) -> Self {
        Self {
            local: Some(draft.time.local),
            zone: draft.time.zone.clone(),
            offset_seconds: Some(draft.time.offset_seconds),
            jd_ut: Some(jd_ut),
            place: Some(draft.place.clone()),
            status: Some(status),
            tzdb_version: tzdb,
        }
    }

    /// Exactly what Sotis stored, with the trust it deserves.
    fn from_source(version: &GetVersionRow, zones: &Zones) -> Self {
        let status = classify(version, zones);
        let time = source_time(version, zones).ok();
        Self {
            local: time.as_ref().map(|t| t.source_local),
            offset_seconds: time.as_ref().map(|t| t.source_offset_seconds),
            // The zone is written only when it agrees with the stored offset.
            zone: time.filter(|_| status.allows_chart()).and_then(|t| t.zone),
            jd_ut: version.jd,
            place: place_of(version),
            status: Some(status),
            tzdb_version: tzdb_version(),
        }
    }

    /// The source moment with the offset proposed by the program and approved by the user.
    fn confirmed(place: Place, time: SourceTime) -> Self {
        Self {
            local: Some(time.proposed_local),
            zone: time.zone,
            offset_seconds: Some(time.proposed_offset_seconds),
            jd_ut: Some(time.jd_ut),
            place: Some(place),
            status: Some(TimeStatus::Confirmed),
            tzdb_version: tzdb_version(),
        }
    }

    fn save(&self, db: &Connection, id: ClientId) -> Result<(), StoreError> {
        let place = self.place.as_ref();
        one(q::SetMoment::builder()
            .local_time(self.local.map(civil_text).as_deref())
            .zone(self.zone.as_deref())
            .offset_seconds(self.offset_seconds.map(i64::from))
            .jd_ut(self.jd_ut)
            .time_status(self.status.unwrap_or(TimeStatus::Missing))
            .place(place.map_or("", |p| &p.name))
            .latitude(place.map(|p| p.latitude))
            .longitude(place.map(|p| p.longitude))
            .tzdb_version(&self.tzdb_version)
            .id(id)
            .build()
            .execute(db)?)
    }
}

fn into_client(db: &Connection, r: GetClientRow) -> Result<Client, StoreError> {
    let pending = q::CountPending::builder()
        .client_id(r.id)
        .build()
        .query_one(db)?
        .pending;
    let place = match (r.latitude, r.longitude) {
        (Some(latitude), Some(longitude)) => Some(Place {
            name: r.place,
            latitude,
            longitude,
        }),
        _ => None,
    };
    Ok(Client {
        id: r.id,
        collection_id: r.collection_id,
        parent_id: r.parent_id,
        is_folder: r.is_folder,
        name: r.name,
        sex: r.sex,
        comment: r.comment,
        local: r.local_time.as_deref().and_then(civil_parse),
        zone: r.zone,
        offset_seconds: r.offset_seconds.map(|s| s as i32),
        jd_ut: r.jd_ut,
        time_status: r.time_status,
        place,
        settings: serde_json::from_str(&r.settings)?,
        tzdb_version: r.tzdb_version,
        engine_version: r.engine_version,
        ephemeris_version: r.ephemeris_version,
        from_sotis: r.source_db.is_some(),
        sorts_by_date: r.sort_by_date,
        pending: pending as u32,
    })
}

pub(crate) fn read_client(db: &Connection, id: ClientId) -> Result<Client, StoreError> {
    let row = q::GetClient::builder().id(id).build().query_opt(db)?;
    into_client(db, row.ok_or(StoreError::NotFound)?)
}

/// Every version of a record, the accepted one first.
pub(crate) fn read_versions(
    db: &Connection,
    client: ClientId,
) -> Result<Vec<GetVersionRow>, StoreError> {
    let query = q::ListVersions::builder().client_id(client).build();
    let rows = query
        .prepare(db)?
        .query_map(query.as_params(), GetVersionRow::from_row)?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

fn read_accepted(db: &Connection, client: ClientId) -> Result<GetVersionRow, StoreError> {
    let first = read_versions(db, client)?.into_iter().next();
    first
        .filter(|v| v.state == VersionState::Accepted)
        .ok_or(StoreError::NotFound)
}

fn place_of(v: &GetVersionRow) -> Option<Place> {
    Some(Place {
        name: v.place.clone(),
        latitude: v.latitude?,
        longitude: v.longitude?,
    })
}

fn raw_moment(v: &GetVersionRow) -> [Option<f64>; 4] {
    [v.jd, v.gmt, v.latitude, v.longitude]
}

fn source_time(version: &GetVersionRow, zones: &Zones) -> Result<SourceTime, StoreError> {
    let jd_ut = version.jd.ok_or(StoreError::NotFound)?;
    let source_offset_seconds = (version.gmt.unwrap_or(0.0) * 86400.0).round() as i32;
    let zone = place_of(version).and_then(|p| zones.at(p.latitude, p.longitude));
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
fn classify(version: &GetVersionRow, zones: &Zones) -> TimeStatus {
    if version.jd.is_none() || place_of(version).is_none() {
        return TimeStatus::Missing;
    }
    let Ok(time) = source_time(version, zones) else {
        return TimeStatus::NeedsReview;
    };
    if time.zone.is_none() {
        return TimeStatus::NeedsReview;
    }
    // Historical offsets differ by seconds between databases.
    let fits = (time.source_offset_seconds - time.proposed_offset_seconds).abs() < 60;
    match (fits, version.time_confirmed) {
        (true, true) => TimeStatus::Verified,
        (true, false) => TimeStatus::Unverified,
        (false, true) if time.source_offset_seconds == 0 => TimeStatus::OffsetLost,
        (false, _) => TimeStatus::NeedsReview,
    }
}

/// Blocks the chart while sources disagree about the moment and the user has not decided;
/// unblocks it when no such question is left.
pub(crate) fn refresh_conflict(
    db: &Connection,
    client: ClientId,
    zones: &Zones,
) -> Result<(), StoreError> {
    let status = q::GetTimeStatus::builder()
        .id(client)
        .build()
        .query_one(db)?
        .time_status;
    if status == TimeStatus::Confirmed {
        return Ok(());
    }
    let versions = read_versions(db, client)?;
    let (accepted, others) = versions.split_first().ok_or(StoreError::NotFound)?;
    let disputed = others
        .iter()
        .any(|v| v.state == VersionState::Pending && raw_moment(v) != raw_moment(accepted));
    set_status(
        db,
        client,
        if disputed {
            TimeStatus::Conflict
        } else {
            classify(accepted, zones)
        },
    )
}

fn confirm(
    db: &Connection,
    id: ClientId,
    version: Option<i64>,
    zones: &Zones,
) -> Result<(), StoreError> {
    let chosen = match version {
        None => read_accepted(db, id)?,
        Some(v) => q::GetVersion::builder()
            .id(v)
            .build()
            .query_opt(db)?
            .filter(|v| v.client_id == id)
            .ok_or(StoreError::NotFound)?,
    };
    let place = place_of(&chosen).ok_or(StoreError::BadPlace)?;
    let time = source_time(&chosen, zones)?;
    // Every version about the moment is answered by this choice.
    q::RejectVersions::builder()
        .client_id(id)
        .build()
        .execute(db)?;
    set_state(db, chosen.id, VersionState::Accepted)?;
    Working::confirmed(place, time).save(db, id)?;
    q::MarkEdited::builder().id(id).build().execute(db)?;
    Ok(())
}

pub(crate) struct VersionSource<'a> {
    pub file: &'a str,
    pub time_confirmed: bool,
}

/// Adds a record seen for the first time.
pub(crate) fn insert_source(
    db: &Connection,
    collection: i64,
    record: &SotisRecord,
    source: &VersionSource<'_>,
    settings: &str,
    zones: &Zones,
) -> Result<ClientId, StoreError> {
    let sex = match record.sex {
        Some(0) => Sex::Female,
        Some(1) => Sex::Male,
        _ => Sex::Unspecified,
    };
    q::AddClient::builder()
        .collection_id(collection)
        .parent_id(None)
        // Sotis keeps folders in the same table, without a moment and a place.
        .is_folder(record.jd.is_none() && record.latitude.is_none())
        .name(&record.name)
        .sex(sex)
        .comment(&record.comment)
        .settings(settings)
        .tzdb_version(&tzdb_version())
        .engine_version(ENGINE_VERSION)
        .source_db(Some(&record.database))
        .source_record(Some(&record.ids))
        .user_edited(false)
        .build()
        .execute(db)?;
    let id = db.last_insert_rowid();
    insert_version(db, id, record, source, VersionState::Accepted)?;
    Working::from_source(&read_accepted(db, id)?, zones).save(db, id)?;
    Ok(id)
}

pub(crate) fn insert_version(
    db: &Connection,
    client: ClientId,
    record: &SotisRecord,
    source: &VersionSource<'_>,
    state: VersionState,
) -> Result<(), StoreError> {
    q::AddVersion::builder()
        .client_id(client)
        .file(source.file)
        .state(state)
        .time_confirmed(source.time_confirmed)
        .name(&record.name)
        .sex(record.sex)
        .comment(&record.comment)
        .place(&record.place)
        .jd(record.jd)
        .gmt(record.gmt)
        .latitude(record.latitude)
        .longitude(record.longitude)
        .parent(&record.parent)
        .build()
        .execute(db)?;
    Ok(())
}
