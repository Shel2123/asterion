use std::path::{Path, PathBuf};

use astro_core::{HouseSystem, Settings};
use geo_time::{Civil, Zones};
use rusqlite::{Connection, params};
use storage::{
    Client, ClientDraft, ImportReport, Place, Sex, Store, StoreError, TimeChoice, TimeStatus,
    VersionState,
};
use tempfile::TempDir;

const MOSCOW: (f64, f64) = (55.7522, 37.6156);
const LONDON: (f64, f64) = (51.5, -0.17);
const NOON: f64 = 2_458_929.0; // 20.03.2020 12:00 UTC
const HOUR: f64 = 1.0 / 24.0;

struct Bench {
    dir: TempDir,
    zones: Zones,
    store: Store,
}

/// A record of the synthetic Sotis database.
struct Rec<'a>(&'a str, &'a str, Option<f64>, f64, (f64, f64));

fn sotis_db(file: &Path, database: &str, records: &[Rec]) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let db = Connection::open(file).unwrap();
    db.execute_batch(
        "CREATE TABLE baser(ids TEXT PRIMARY KEY, uid INTEGER, name TEXT);
         CREATE TABLE base(base_ids TEXT, ids TEXT PRIMARY KEY, prnts TEXT, name TEXT, sex INTEGER,
            jd REAL, gmt REAL, city TEXT, lat REAL, lon REAL, comm TEXT);",
    )
    .unwrap();
    db.execute("INSERT INTO baser VALUES (?1, 0, 'База')", [database])
        .unwrap();
    for Rec(ids, name, jd, gmt_hours, (lat, lon)) in records {
        let place = jd.map(|_| (*lat, *lon));
        db.execute(
            "INSERT INTO base VALUES (?1, ?2, '', ?3, 1, ?4, ?5, 'Город', ?6, ?7, '')",
            params![
                database,
                ids,
                name,
                jd,
                jd.map(|_| gmt_hours * HOUR),
                place.map(|p| p.0),
                place.map(|p| p.1)
            ],
        )
        .unwrap();
    }
}

impl Bench {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("app.sqlite")).unwrap();
        Self {
            dir,
            zones: Zones::default(),
            store,
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn import(&mut self, name: &str) -> ImportReport {
        let file = self.path(name);
        self.store.import_sotis(&file, &self.zones).unwrap()
    }

    fn all(&self) -> Vec<Client> {
        let collections = self.store.collections().unwrap();
        collections
            .iter()
            .flat_map(|c| self.store.clients(c.id).unwrap())
            .collect()
    }

    fn named(&self, name: &str) -> Client {
        self.all()
            .into_iter()
            .find(|c| c.name == name)
            .unwrap_or_else(|| panic!("no {name}"))
    }
}

fn draft(client: &Client, hour: i8) -> ClientDraft {
    ClientDraft {
        name: client.name.clone(),
        sex: client.sex,
        comment: "моя правка".into(),
        time: TimeChoice {
            local: Civil {
                year: 2020,
                month: 3,
                day: 20,
                hour,
                minute: 0,
                second: 0,
            },
            zone: Some("Europe/Moscow".into()),
            offset_seconds: 10_800,
        },
        place: client.place.clone().unwrap(),
        settings: client.settings.clone(),
    }
}

/// Edits one record and confirms another, then returns both for comparison.
fn edit_and_confirm(b: &mut Bench) -> (Client, Client) {
    let edited = b.named("Правка");
    b.store
        .update_client(edited.id, &draft(&edited, 10))
        .unwrap();
    let review = b.named("Подтверждение");
    assert_eq!(review.time_status, TimeStatus::NeedsReview);
    b.store.confirm_time(review.id, None, &b.zones).unwrap();
    (b.named("Правка"), b.named("Подтверждение"))
}

fn base_records() -> Vec<Rec<'static>> {
    vec![
        Rec("A", "Правка", Some(NOON), 3.0, MOSCOW),
        Rec("B", "Подтверждение", Some(NOON), 0.0, MOSCOW),
        Rec("C", "Третья", Some(NOON), 3.0, MOSCOW),
    ]
}

#[test]
fn moment_of_each_kind_of_record() {
    let mut b = Bench::new();
    sotis_db(
        &b.path("bank/Sotis.db"),
        "DB",
        &[
            Rec("1", "Верная", Some(NOON), 3.0, MOSCOW),
            Rec("2", "Потеряно", Some(NOON), 0.0, MOSCOW),
            Rec("3", "Лондон", Some(NOON), 0.0, LONDON),
            Rec("4", "Папка", None, 0.0, MOSCOW),
        ],
    );
    assert_eq!(b.import("bank/Sotis.db").added, 4);
    let status = |n: &str| b.named(n).time_status;
    assert_eq!(status("Верная"), TimeStatus::Unverified);
    assert_eq!(status("Потеряно"), TimeStatus::NeedsReview);
    // A real zero: England in winter.
    assert_eq!(status("Лондон"), TimeStatus::Unverified);
    assert_eq!(status("Папка"), TimeStatus::Missing);
    assert!(b.named("Папка").is_folder);
    assert!(!status("Потеряно").allows_chart());
    assert!(!TimeStatus::OffsetLost.allows_chart() && !TimeStatus::Conflict.allows_chart());
}

#[test]
fn list_beside_the_database_confirms_utc() {
    let mut b = Bench::new();
    sotis_db(
        &b.path("bank/Sotis.db"),
        "DB",
        &[
            Rec("1", "Full", Some(NOON), 3.0, MOSCOW),
            Rec("2", "Lost", Some(NOON), 0.0, MOSCOW),
        ],
    );
    std::fs::write(
        b.path("bank/Example.txt"),
        "Full; 20.03.2020; 15:00; +3; x\nLost; 20.03.2020; 15:00; +3; x\n",
    )
    .unwrap();
    b.import("bank/Sotis.db");
    assert_eq!(b.named("Full").time_status, TimeStatus::Verified);
    let lost = b.named("Lost");
    assert_eq!(lost.time_status, TimeStatus::OffsetLost);

    b.store.confirm_lost_offsets(&[lost.id], &b.zones).unwrap();
    let fixed = b.named("Lost");
    assert_eq!(fixed.time_status, TimeStatus::Confirmed);
    assert_eq!(fixed.jd_ut, Some(NOON), "UTC does not change");
    assert_eq!(fixed.offset_seconds, Some(10_800));
    assert_eq!(fixed.local.unwrap().hour, 15);
    assert_eq!(fixed.zone.as_deref(), Some("Europe/Moscow"));
}

#[test]
fn recovered_offset_moves_the_date_over_midnight() {
    let mut b = Bench::new();
    let jd = geo_time::jd_of(
        Civil {
            year: 2025,
            month: 12,
            day: 31,
            hour: 22,
            minute: 30,
            second: 0,
        },
        0,
    )
    .unwrap()
    .jd_ut;
    sotis_db(
        &b.path("s.db"),
        "DB",
        &[Rec("1", "Ночь", Some(jd), 0.0, MOSCOW)],
    );
    b.import("s.db");
    let id = b.named("Ночь").id;
    let shown = b.store.source_versions(id, &b.zones).unwrap()[0]
        .time
        .clone()
        .unwrap();
    assert_eq!(
        (shown.source_local.year, shown.source_local.hour),
        (2025, 22)
    );
    assert_eq!(
        (shown.proposed_local.year, shown.proposed_local.hour),
        (2026, 1)
    );
    assert_eq!((shown.proposed_offset_seconds, shown.jd_ut), (10_800, jd));
    b.store.confirm_time(id, None, &b.zones).unwrap();
    let local = b.named("Ночь").local.unwrap();
    assert_eq!(
        (local.year, local.month, local.day, local.hour, local.minute),
        (2026, 1, 1, 1, 30)
    );
}

#[test]
fn group_confirmation_refuses_unconfirmed_utc() {
    let mut b = Bench::new();
    sotis_db(&b.path("s.db"), "DB", &base_records());
    b.import("s.db");
    let id = b.named("Подтверждение").id;
    assert!(b.store.confirm_lost_offsets(&[id], &b.zones).is_err());
    assert_eq!(
        b.named("Подтверждение").time_status,
        TimeStatus::NeedsReview
    );
}

#[test]
fn same_renamed_and_copied_file_change_nothing() {
    let mut b = Bench::new();
    sotis_db(&b.path("bank/Sotis.db"), "DB", &base_records());
    assert_eq!(b.import("bank/Sotis.db").added, 3);
    edit_and_confirm(&mut b);
    let before = b.all();
    std::fs::copy(b.path("bank/Sotis.db"), b.path("renamed.sqlite")).unwrap();
    std::fs::create_dir(b.path("other")).unwrap();
    std::fs::copy(b.path("bank/Sotis.db"), b.path("other/Sotis.db")).unwrap();
    for file in ["bank/Sotis.db", "renamed.sqlite", "other/Sotis.db"] {
        let report = b.import(file);
        assert_eq!(
            report,
            ImportReport {
                unchanged: 3,
                ..Default::default()
            },
            "{file}"
        );
        assert_eq!(b.all(), before, "{file}");
    }
}

#[test]
fn edited_source_asks_and_keeps_edits_and_confirmations() {
    let mut b = Bench::new();
    sotis_db(&b.path("s.db"), "DB", &base_records());
    b.import("s.db");
    let (edited, confirmed) = edit_and_confirm(&mut b);

    // The same database after changes of time, name and place in Sotis, with one new record.
    let db = Connection::open(b.path("s.db")).unwrap();
    db.execute(
        "UPDATE base SET jd = jd + 1, name = 'Новое имя' WHERE ids = 'A'",
        [],
    )
    .unwrap();
    db.execute(
        "UPDATE base SET lat = 59.94, lon = 30.31, city = 'Другой' WHERE ids = 'B'",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO base SELECT base_ids, 'D', prnts, 'Новая', sex, jd, gmt, city, lat, lon, comm
         FROM base WHERE ids = 'C'",
        [],
    )
    .unwrap();
    db.execute("DELETE FROM base WHERE ids = 'C'", []).unwrap();
    db.close().unwrap();
    assert_eq!(
        b.import("s.db"),
        ImportReport {
            added: 1,
            changed: 2,
            ..Default::default()
        }
    );

    // Only the question mark is new.
    assert_eq!(
        b.named("Правка"),
        Client {
            pending: 1,
            ..edited.clone()
        }
    );
    assert_eq!(
        b.named("Подтверждение"),
        Client {
            pending: 1,
            ..confirmed.clone()
        }
    );
    b.named("Третья");
    assert_eq!(
        b.import("s.db").changed,
        0,
        "the same question is not asked twice"
    );

    let versions = b.store.source_versions(edited.id, &b.zones).unwrap();
    assert_eq!(
        versions.iter().map(|v| v.state).collect::<Vec<_>>(),
        [VersionState::Accepted, VersionState::Pending]
    );
    // Rejecting keeps the edit, accepting a new moment cancels the confirmation.
    b.store
        .resolve_version(versions[1].id, false, &b.zones)
        .unwrap();
    assert_eq!(b.named("Правка"), edited);
    let question = b.store.source_versions(confirmed.id, &b.zones).unwrap()[1].id;
    b.store.resolve_version(question, true, &b.zones).unwrap();
    let accepted = b.named("Подтверждение");
    assert_eq!(accepted.time_status, TimeStatus::NeedsReview);
    assert_eq!(accepted.place.unwrap().name, "Другой");
}

#[test]
fn another_database_with_the_same_record_ids_is_separate() {
    let mut b = Bench::new();
    sotis_db(&b.path("one.db"), "DB1", &base_records());
    sotis_db(
        &b.path("two.db"),
        "DB2",
        &[
            Rec("A", "Чужая A", Some(NOON + 5.0), 3.0, MOSCOW),
            Rec("B", "Чужая B", Some(NOON + 6.0), 3.0, MOSCOW),
        ],
    );
    b.import("one.db");
    let (edited, confirmed) = edit_and_confirm(&mut b);
    assert_eq!(
        b.import("two.db"),
        ImportReport {
            added: 2,
            ..Default::default()
        }
    );
    assert_eq!(b.named("Правка"), edited);
    assert_eq!(b.named("Подтверждение"), confirmed);
    assert_eq!(b.named("Чужая A").jd_ut, Some(NOON + 5.0));
    assert_eq!(b.all().len(), 5);
}

#[test]
fn two_files_with_one_key_keep_both_values_in_any_order() {
    for files in [["one.db", "two.db"], ["two.db", "one.db"]] {
        let mut b = Bench::new();
        sotis_db(
            &b.path("one.db"),
            "DB",
            &[Rec("A", "Спор", Some(NOON), 3.0, MOSCOW)],
        );
        sotis_db(
            &b.path("two.db"),
            "DB",
            &[Rec("A", "Спор", Some(NOON - 0.125), 3.0, MOSCOW)],
        );
        b.import(files[0]);
        assert_eq!(b.import(files[1]).changed, 1);
        let client = b.named("Спор");
        assert_eq!(client.time_status, TimeStatus::Conflict);
        let versions = b.store.source_versions(client.id, &b.zones).unwrap();
        let mut values: Vec<_> = versions
            .iter()
            .map(|v| (v.file.as_str(), v.time.as_ref().unwrap().jd_ut))
            .collect();
        values.sort_by_key(|v| v.0);
        assert_eq!(values, [("one.db", NOON), ("two.db", NOON - 0.125)]);
        // Importing either file again changes nothing.
        assert_eq!(b.import("one.db").unchanged, 1);
        assert_eq!(b.import("two.db").unchanged, 1);
        assert_eq!(b.named("Спор"), client);

        let chosen = versions.iter().find(|v| v.file == "two.db").unwrap();
        b.store
            .confirm_time(client.id, Some(chosen.id), &b.zones)
            .unwrap();
        let client = b.named("Спор");
        assert_eq!(client.time_status, TimeStatus::Confirmed);
        assert_eq!((client.jd_ut, client.pending), (Some(NOON - 0.125), 0));
        // Nothing is thrown away after the choice.
        assert_eq!(
            b.store.source_versions(client.id, &b.zones).unwrap().len(),
            2
        );
    }
}

#[test]
fn different_time_in_a_backup_beside_the_database_is_a_conflict() {
    let mut b = Bench::new();
    sotis_db(
        &b.path("bank/Sotis.db"),
        "DB",
        &[Rec("A", "Сдвиг", Some(NOON - 0.125), 0.0, MOSCOW)],
    );
    sotis_db(
        &b.path("bank/Sotis_20261201.backup"),
        "DB",
        &[Rec("A", "Сдвиг", Some(NOON), 0.0, MOSCOW)],
    );
    b.import("bank/Sotis.db");
    let client = b.named("Сдвиг");
    assert_eq!(
        (client.time_status, client.pending),
        (TimeStatus::Conflict, 1)
    );
}

#[test]
fn deleted_record_does_not_come_back() {
    let mut b = Bench::new();
    sotis_db(&b.path("s.db"), "DB", &base_records());
    b.import("s.db");
    let id = b.named("Третья").id;
    b.store.delete_client(id).unwrap();
    let report = b.import("s.db");
    assert_eq!(
        (report.added, report.deleted_here, report.unchanged),
        (0, 1, 2)
    );
    assert_eq!(b.all().len(), 2);
}

#[test]
fn failed_import_leaves_no_trace() {
    let mut b = Bench::new();
    sotis_db(&b.path("s.db"), "DB", &base_records());
    let db = Connection::open(b.path("s.db")).unwrap();
    // The last record points to a database that is not in the file.
    db.execute(
        "INSERT INTO base(base_ids, ids, name) VALUES ('NONE', 'Z', 'x')",
        [],
    )
    .unwrap();
    db.close().unwrap();
    let before = b.store.collections().unwrap();
    let file = b.path("s.db");
    assert!(b.store.import_sotis(&file, &b.zones).is_err());
    assert_eq!(b.store.collections().unwrap(), before);
    assert!(b.all().is_empty());
    let db = Connection::open(&file).unwrap();
    db.execute("DELETE FROM base WHERE ids='Z'", []).unwrap();
    db.close().unwrap();
    assert_eq!(b.import("s.db").added, 3);

    std::fs::write(b.path("junk.db"), b"not a database at all, just text").unwrap();
    let junk = b.path("junk.db");
    assert!(b.store.import_sotis(&junk, &b.zones).is_err());
}

#[test]
fn source_values_of_other_types_are_read_or_refused() {
    let mut b = Bench::new();
    sotis_db(&b.path("s.db"), "DB", &base_records());
    let file = b.path("s.db");
    let run = |sql: &str| Connection::open(&file).unwrap().execute_batch(sql).unwrap();
    // Columns without a type keep whatever was written, as a foreign file may.
    run(
        "CREATE TABLE loose(base_ids, ids, prnts, name, sex, jd, gmt, city, lat, lon, comm);
         INSERT INTO loose SELECT * FROM base; DROP TABLE base; ALTER TABLE loose RENAME TO base;
         UPDATE base SET jd = 2458929, gmt = 0, lat = 51, lon = 0, name = 1984 WHERE ids = 'A';
         UPDATE base SET jd = NULL, gmt = '', lat = NULL, lon = NULL, name = NULL, sex = NULL
            WHERE ids = 'B';",
    );
    assert_eq!(b.import("s.db").added, 3);
    let whole = b.named("1984");
    assert_eq!((whole.jd_ut, whole.offset_seconds), (Some(NOON), Some(0)));
    let empty = b.named("");
    assert_eq!(
        (empty.jd_ut, empty.sex, empty.is_folder),
        (None, Sex::Unspecified, true)
    );

    let before = b.all();
    for (column, bad, good) in [
        ("jd", "'завтра'", "2458929.0"),
        ("lat", "x'00'", "55.7522"),
        ("sex", "1.5", "1"),
        ("ids", "NULL", "'C'"),
    ] {
        run(&format!(
            "UPDATE base SET {column} = {bad} WHERE name = 'Третья'"
        ));
        match b.store.import_sotis(&file, &b.zones) {
            Err(StoreError::BadSource { column: c, .. }) => assert_eq!(c, column),
            other => panic!("{column}: {other:?}"),
        }
        assert_eq!(b.all(), before);
        run(&format!(
            "UPDATE base SET {column} = {good} WHERE name = 'Третья'"
        ));
    }
    assert_eq!(b.import("s.db").unchanged, 3);
}

/// The generated code reads real columns as f64 and would fail on an integer. STRICT tables turn
/// 13 into 13.0 in a REAL column; a NUMERIC column would not, so the schema must have none.
#[test]
fn whole_numbers_survive_in_our_real_columns() {
    let mut b = Bench::new();
    sotis_db(
        &b.path("s.db"),
        "DB",
        &[Rec("1", "Целые", Some(NOON), 0.0, (51.0, 0.0))],
    );
    b.import("s.db");
    let app = Connection::open(b.path("app.sqlite")).unwrap();
    app.execute(
        "UPDATE client SET latitude = 52, longitude = 1, jd_ut = 2458929",
        [],
    )
    .unwrap();
    let place = b.named("Целые").place.unwrap();
    assert_eq!((place.latitude, place.longitude), (52.0, 1.0));
    let count = |sql: &str| app.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!(
        count(
            "SELECT count(*) FROM pragma_table_list WHERE schema='main' AND name NOT LIKE 'sqlite_%' AND NOT strict"
        ),
        0
    );
    assert_eq!(
        count(
            "SELECT count(*) FROM sqlite_master m, pragma_table_xinfo(m.name) c WHERE m.type='table' AND c.type NOT IN ('INTEGER','REAL','TEXT')"
        ),
        0
    );
}

#[test]
fn import_does_not_write_to_the_source_folder() {
    let mut b = Bench::new();
    sotis_db(&b.path("bank/Sotis.db"), "DB", &base_records());
    let state = |b: &Bench| {
        let mut files: Vec<_> = std::fs::read_dir(b.path("bank"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .map(|p| (p.clone(), std::fs::read(p).unwrap()))
            .collect();
        files.sort();
        files
    };
    let before = state(&b);
    b.import("bank/Sotis.db");
    assert_eq!(state(&b), before);
}

#[test]
fn backup_restores_edits_confirmations_sources_and_settings() {
    let mut b = Bench::new();
    sotis_db(&b.path("s.db"), "DB", &base_records());
    b.import("s.db");
    let (edited, _) = edit_and_confirm(&mut b);
    let mut with_settings = draft(&edited, 10);
    with_settings.settings.house_system = HouseSystem::Koch;
    with_settings.settings.topocentric = false;
    b.store.update_client(edited.id, &with_settings).unwrap();
    let sources = |b: &Bench| {
        b.all()
            .iter()
            .map(|c| b.store.source_versions(c.id, &b.zones).unwrap())
            .collect::<Vec<_>>()
    };
    let (clients, versions) = (b.all(), sources(&b));
    b.store.backup_to(&b.path("copy.asterionbackup")).unwrap();

    for client in b.all() {
        b.store.delete_client(client.id).unwrap();
    }
    b.store
        .set_default_settings(&Settings {
            topocentric: false,
            ..Default::default()
        })
        .unwrap();
    let (copy, safety) = (
        b.path("copy.asterionbackup"),
        b.path("before-restore.asterionbackup"),
    );
    b.store.restore_from(&copy, &safety).unwrap();
    assert_eq!(b.all(), clients);
    assert_eq!(sources(&b), versions);
    assert_eq!(b.store.default_settings().unwrap(), Settings::default());
    // The import still recognises every record, and the restored data survives a restart.
    assert_eq!(b.import("s.db").unchanged, 3);
    drop(std::mem::replace(&mut b.store, Store::open(&copy).unwrap()));
    b.store = Store::open(&b.path("app.sqlite")).unwrap();
    assert_eq!(b.all(), clients);
    assert!(Store::open(&safety).unwrap().clients(1).unwrap().is_empty());
}

#[test]
fn damaged_backup_is_refused_and_data_stays() {
    let mut b = Bench::new();
    sotis_db(&b.path("s.db"), "DB", &base_records());
    b.import("s.db");
    let before = b.all();
    let safety = b.path("safety");
    std::fs::write(b.path("text"), "hello").unwrap();
    for file in ["text", "s.db", "missing"] {
        let file = b.path(file);
        assert!(matches!(
            b.store.restore_from(&file, &safety),
            Err(StoreError::BadBackup)
        ));
    }
    let good = b.path("good");
    b.store.backup_to(&good).unwrap();
    let bytes = std::fs::read(&good).unwrap();
    std::fs::write(&good, &bytes[..bytes.len() / 2]).unwrap();
    assert!(b.store.restore_from(&good, &safety).is_err());
    assert_eq!(b.all(), before);
}

#[test]
fn new_defaults_do_not_change_saved_records() {
    let mut b = Bench::new();
    let new = ClientDraft {
        name: "Новая".into(),
        sex: Sex::Female,
        comment: String::new(),
        time: TimeChoice {
            local: Civil {
                year: 2020,
                month: 3,
                day: 20,
                hour: 15,
                minute: 0,
                second: 0,
            },
            zone: Some("Europe/Moscow".into()),
            offset_seconds: 10_800,
        },
        place: Place {
            name: "Москва".into(),
            latitude: MOSCOW.0,
            longitude: MOSCOW.1,
        },
        settings: b.store.default_settings().unwrap(),
    };
    let id = b.store.add_client(1, None, &new).unwrap();
    let before = b.store.client(id).unwrap();
    assert_eq!(before.jd_ut, Some(NOON));
    b.store
        .set_default_settings(&Settings {
            house_system: HouseSystem::Koch,
            ..Default::default()
        })
        .unwrap();
    b.store = Store::open(&b.path("app.sqlite")).unwrap();
    assert_eq!(b.store.client(id).unwrap(), before);
    assert_eq!(
        b.store.default_settings().unwrap().house_system,
        HouseSystem::Koch
    );
}

#[test]
fn name_edit_does_not_confirm_a_doubtful_time() {
    let mut b = Bench::new();
    sotis_db(&b.path("s.db"), "DB", &base_records());
    b.import("s.db");
    let c = b.named("Подтверждение");
    let same = ClientDraft {
        name: "Другое имя".into(),
        sex: c.sex,
        comment: String::new(),
        time: TimeChoice {
            local: c.local.unwrap(),
            zone: c.zone.clone(),
            offset_seconds: c.offset_seconds.unwrap(),
        },
        place: c.place.clone().unwrap(),
        settings: c.settings.clone(),
    };
    b.store.update_client(c.id, &same).unwrap();
    assert_eq!(b.named("Другое имя").time_status, TimeStatus::NeedsReview);
}

#[test]
fn folder_cannot_be_moved_into_itself() {
    let mut b = Bench::new();
    let outer = b.store.add_folder(1, None, "Внешняя").unwrap();
    let inner = b.store.add_folder(1, Some(outer), "Внутренняя").unwrap();
    assert!(matches!(
        b.store.move_client(outer, 1, Some(inner)),
        Err(StoreError::BadParent)
    ));
    assert!(matches!(
        b.store.move_client(outer, 1, Some(outer)),
        Err(StoreError::BadParent)
    ));
    b.store.delete_client(outer).unwrap();
    assert_eq!(b.store.client(inner).unwrap().parent_id, None);
}

/// Local check against the real files, which are personal and never enter the repository:
/// SOTIS_ORIGINAL='../!SotisNew' cargo test -p storage real_database -- --ignored
#[test]
#[ignore = "needs the original program"]
fn real_database_has_the_expected_groups() {
    let root = PathBuf::from(std::env::var("SOTIS_ORIGINAL").unwrap());
    let file = root.join("bank/Sotis.db");
    let source =
        Connection::open_with_flags(&file, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let mut b = Bench::new();
    assert_eq!(b.store.import_sotis(&file, &b.zones).unwrap().added, 44);

    let app = Connection::open(b.path("app.sqlite")).unwrap();
    let rows_with = |status: &str| -> Vec<i64> {
        let ids: Vec<(String, String)> = app
            .prepare("SELECT source_db, source_record FROM client WHERE time_status=?1")
            .unwrap()
            .query_map([status], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        let mut rows: Vec<i64> = ids
            .iter()
            .map(|(d, i)| {
                source
                    .query_row(
                        "SELECT rowid FROM base WHERE base_ids=?1 AND ids=?2",
                        [d, i],
                        |r| r.get(0),
                    )
                    .unwrap()
            })
            .collect();
        rows.sort();
        rows
    };
    assert_eq!(
        rows_with("verified"),
        [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 18, 20]
    );
    assert_eq!(
        rows_with("offset_lost"),
        [25, 40, 41, 42, 44, 45, 46, 47, 48, 60]
    );
    assert_eq!(rows_with("unverified"), [14, 15, 16, 17, 43, 61]);
    assert_eq!(
        rows_with("needs_review"),
        [23, 24, 27, 31, 32, 37, 38, 39, 59]
    );
    assert_eq!(rows_with("conflict"), [26, 30]);
    assert_eq!(rows_with("missing"), [29, 35]);

    // Every proposed offset of the lost group is +3, and the group is confirmed at once.
    let lost: Vec<Client> = b
        .all()
        .into_iter()
        .filter(|c| c.time_status == TimeStatus::OffsetLost)
        .collect();
    let ids: Vec<_> = lost.iter().map(|c| c.id).collect();
    b.store.confirm_lost_offsets(&ids, &b.zones).unwrap();
    for old in lost {
        let new = b.store.client(old.id).unwrap();
        assert_eq!((new.offset_seconds, new.jd_ut), (Some(10_800), old.jd_ut));
    }
    let nested = b.all().iter().filter(|c| c.parent_id.is_some()).count();
    assert_eq!(nested, 10);

    let before = b.all();
    let mut backups: Vec<_> = std::fs::read_dir(root.join("bank"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "backup"))
        .collect();
    backups.sort();
    assert_eq!(b.store.import_sotis(&file, &b.zones).unwrap().unchanged, 44);
    assert_eq!(b.all(), before);
    assert_eq!(backups.len(), 7);
}
