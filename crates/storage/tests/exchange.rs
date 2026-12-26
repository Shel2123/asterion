//! `.sdb` files. Only our own reading and writing is proved here, not the agreement with Sotis.

use std::path::{Path, PathBuf};

use astro_core::Settings;
use geo_time::{Civil, Moment, Zones, civil_at};
use storage::{ClientDraft, ImportReport, Place, RecordFilter, Sex, Store, StoreError, TimeChoice};
use tempfile::TempDir;

struct Bench {
    dir: TempDir,
    store: Store,
}

fn civil(year: i16, month: i8, day: i8, hour: i8, minute: i8, second: i8) -> Civil {
    Civil {
        year,
        month,
        day,
        hour,
        minute,
        second,
    }
}

fn draft(name: &str, local: Civil, offset_seconds: i32) -> ClientDraft {
    ClientDraft {
        name: name.into(),
        sex: Sex::Female,
        comment: "Первая \"строка\"\nвторая \\ строка".into(),
        time: TimeChoice {
            local,
            zone: None,
            offset_seconds,
        },
        place: Place {
            name: "Москва".into(),
            latitude: 55.752_22,
            longitude: 37.615_56,
        },
        settings: Settings::default(),
    }
}

impl Bench {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("app.sqlite")).unwrap();
        Self { dir, store }
    }

    /// A folder with two charts, one of them inside the other, and a chart beside.
    fn filled() -> Self {
        let mut b = Self::new();
        let s = &mut b.store;
        let folder = s.add_folder(1, None, "Папка \"А\"").unwrap();
        let moscow = 3 * 3600;
        let first = draft("Снимок", civil(2026, 12, 25, 6, 54, 28), moscow);
        let first = s.add_client(1, Some(folder), &first).unwrap();
        let second = draft("Новый год", civil(2026, 1, 1, 1, 30, 0), moscow);
        s.add_client(1, Some(first), &second).unwrap();
        let third = draft("Местное время", civil(1900, 5, 6, 7, 8, 9), 2 * 3600 + 1817);
        s.add_client(1, None, &third).unwrap();
        b
    }

    fn file(&self) -> PathBuf {
        self.dir.path().join("обмен.sdb")
    }

    fn import(&mut self, file: &Path) -> Result<ImportReport, StoreError> {
        self.store.import_sotis(file, &Zones::default())
    }

    /// Name, name of the parent, local time, UTC, place and comment of every record.
    fn records(&self) -> Vec<String> {
        let mut all: Vec<_> = self
            .store
            .collections()
            .unwrap()
            .iter()
            .flat_map(|c| self.store.clients(c.id).unwrap())
            .collect();
        all.sort_by(|a, b| a.name.cmp(&b.name));
        let name = |id| all.iter().find(|c| Some(c.id) == id).map(|c| &c.name);
        all.iter()
            .map(|c| {
                let utc = c.jd_ut.map(|jd_ut| {
                    civil_at(Moment {
                        jd_ut,
                        offset_seconds: 0,
                    })
                });
                format!(
                    "{} in {:?}: {:?} {:?} {utc:?} {:?} {:?}",
                    c.name,
                    name(c.parent_id),
                    c.local,
                    c.offset_seconds,
                    c.place,
                    c.comment.replace("\r\n", "\n"),
                )
            })
            .collect()
    }
}

#[test]
fn another_copy_of_the_program_reads_the_same_records() {
    let mut from = Bench::filled();
    let file = from.file();
    assert_eq!(from.store.export_collections(&[1], &file).unwrap(), 4);
    let mut to = Bench::new();
    assert_eq!(to.import(&file).unwrap().added, 4);
    assert_eq!(to.records(), from.records());
    let text = to.records().join("\n");
    // 01:30 on the first of January in Moscow is still December in UTC.
    let utc = format!("{:?}", civil(2025, 12, 31, 22, 30, 0));
    assert!(text.contains(&utc), "{text}");
    let utc = format!("{:?}", civil(2026, 12, 25, 3, 54, 28));
    assert!(text.contains(&utc), "{text}");
    // A repeat finds everything in place.
    let again = to.import(&file).unwrap();
    assert_eq!((again.added, again.changed, again.unchanged), (0, 0, 4));
}

#[test]
fn own_records_are_recognised_and_ids_do_not_change() {
    let mut b = Bench::filled();
    let file = b.file();
    b.store.export_collections(&[1], &file).unwrap();
    let first = std::fs::read(&file).unwrap();
    let before = b.records();
    let report = b.import(&file).unwrap();
    assert_eq!((report.added, report.changed), (0, 0));
    assert_eq!(b.records(), before);
    assert_eq!(b.store.collections().unwrap().len(), 1);
    b.store.export_collections(&[1], &file).unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), first);
}

#[test]
fn a_changed_own_record_waits_for_an_answer() {
    let mut b = Bench::filled();
    let file = b.file();
    b.store.export_collections(&[1], &file).unwrap();
    let id = b.store.clients(1).unwrap()[0].id;
    b.store.rename(id, "Другое имя").unwrap();
    let report = b.import(&file).unwrap();
    assert_eq!((report.added, report.changed, report.unchanged), (0, 1, 3));
    assert_eq!(b.store.client(id).unwrap().name, "Другое имя");
    let zones = Zones::default();
    let versions = b.store.source_versions(id, &zones).unwrap();
    assert_eq!(versions.len(), 2);
    b.store
        .resolve_version(versions[1].id, true, &zones)
        .unwrap();
    assert_ne!(b.store.client(id).unwrap().name, "Другое имя");
}

#[test]
fn moved_records_do_not_return_to_the_old_database() {
    let mut from = Bench::filled();
    let file = from.file();
    from.store.export_collections(&[1], &file).unwrap();
    let mut to = Bench::new();
    to.import(&file).unwrap();
    let folder = to
        .store
        .collections()
        .unwrap()
        .iter()
        .flat_map(|c| to.store.clients(c.id).unwrap())
        .find(|c| c.is_folder)
        .unwrap();
    to.store.move_client(folder.id, 1, None).unwrap();
    let before = to.records();
    assert_eq!(to.import(&file).unwrap().unchanged, 4);
    assert_eq!(to.records(), before);
    // Exported from its new database and read again, it is still the same record.
    let second = to.dir.path().join("second.sdb");
    to.store.export_collections(&[1], &second).unwrap();
    let report = to.import(&second).unwrap();
    assert_eq!((report.added, report.unchanged), (0, 3));
    assert_eq!(to.records(), before);
}

#[test]
fn a_folder_goes_to_a_file_and_stays_here() {
    let mut b = Bench::filled();
    let file = b.file();
    let before = b.records();
    let folder = b
        .store
        .clients(1)
        .unwrap()
        .into_iter()
        .find(|c| c.is_folder)
        .unwrap();
    assert_eq!(b.store.export_folder(folder.id, &file).unwrap(), 2);
    assert_eq!(b.records(), before);
    let mut to = Bench::new();
    to.import(&file).unwrap();
    assert_eq!(to.store.collections().unwrap()[1].name, folder.name);
    assert_eq!(to.records().len(), 2);
    let empty = b.store.add_folder(1, None, "Пустая").unwrap();
    assert!(matches!(
        b.store.export_folder(empty, &file),
        Err(StoreError::EmptyFolder)
    ));
}

#[test]
fn damaged_files_change_nothing() {
    let mut b = Bench::filled();
    let file = b.file();
    b.store.export_collections(&[1], &file).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    let mut to = Bench::new();
    let cases = [
        text.replace("Мои клиенты", "Чужие клиенты"),
        text[..text.len() - 40].to_owned(),
        text.replace("2026-12-25", "2026-13-25"),
        r#"{"type":"Other"}"#.to_owned(),
    ];
    for case in cases {
        let bad = to.dir.path().join("bad.sdb");
        std::fs::write(&bad, &case).unwrap();
        assert!(to.import(&bad).is_err());
        assert!(to.records().is_empty());
        assert_eq!(to.store.collections().unwrap().len(), 1);
    }
}

#[test]
fn a_file_that_cannot_be_written_leaves_the_old_one() {
    let mut b = Bench::filled();
    let missing = b.dir.path().join("нет папки/x.sdb");
    assert!(b.store.export_collections(&[1], &missing).is_err());
    assert!(b.store.export_collections(&[77], &b.file()).is_err());
    assert!(!b.file().exists());
}

#[test]
fn the_filter_takes_databases_sex_and_comment() {
    let mut b = Bench::filled();
    let second = b.store.add_collection("Вторая").unwrap();
    let mut other = draft("Событие", civil(2020, 1, 1, 0, 0, 0), 0);
    (other.sex, other.comment) = (Sex::Unspecified, "ВАЖНОЕ событие".into());
    b.store.add_client(second, None, &other).unwrap();
    let names = |collections: &[i64], sexes: &[Sex], comment: &str| {
        let filter = RecordFilter {
            collections: collections.to_vec(),
            sexes: sexes.to_vec(),
            comment: comment.into(),
        };
        let found = b.store.filter(&filter).unwrap();
        found.into_iter().map(|c| c.name).collect::<Vec<_>>()
    };
    // The folder has no moment, so it is never found.
    assert_eq!(names(&[1], &[], "").len(), 3);
    assert_eq!(names(&[1, second], &[], "").len(), 4);
    assert!(names(&[], &[], "").is_empty());
    assert_eq!(names(&[1, second], &[Sex::Unspecified], ""), ["Событие"]);
    assert_eq!(names(&[1, second], &[Sex::Female], "").len(), 3);
    assert_eq!(names(&[1, second], &[], "важное"), ["Событие"]);
    assert!(names(&[1], &[], "важное").is_empty());
}
