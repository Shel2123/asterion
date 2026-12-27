//! Moving and copying records between databases. Everything lives in one SQLite file, so each
//! action is one transaction: after a failure or a crash the data is as it was before.

use rusqlite::Connection;

use crate::queries::{self as q, GetClientRow};
use crate::store::{check_parent, one, read_client, read_versions};
use crate::{ClientId, Store, StoreError};

/// A record with everything inside it, the record itself first.
fn family(db: &Connection, root: ClientId) -> Result<Vec<GetClientRow>, StoreError> {
    let query = q::ListFamily::builder().root(root).build();
    // Both queries select every column of one table, so they share a row type.
    let mut rows = query
        .prepare(db)?
        .query_map(query.as_params(), GetClientRow::from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    let mut found = vec![root];
    // Parents before children, whatever the numbers are.
    let mut next = 0;
    while let Some(&parent) = found.get(next) {
        found.extend(
            rows.iter()
                .filter(|r| r.parent_id == Some(parent) && r.id != root)
                .map(|r| r.id),
        );
        next += 1;
    }
    rows.sort_by_key(|r| found.iter().position(|id| *id == r.id));
    Ok(rows)
}

/// Everything about a record except its place in the databases, for comparison.
fn content(db: &Connection, r: &GetClientRow, is_copy: bool) -> Result<String, StoreError> {
    let versions: Vec<_> = read_versions(db, r.id)?
        .into_iter()
        .map(|v| {
            let keys = (!is_copy).then_some((v.id, v.client_id));
            let origin = (v.file, v.state, v.time_confirmed, v.parent);
            let text = (v.name, v.sex, v.comment, v.place);
            format!(
                "{keys:?} {origin:?} {text:?} {:?}",
                (v.jd, v.gmt, v.latitude, v.longitude)
            )
        })
        .collect();
    let own = (
        (r.is_folder, &r.name, r.sex, &r.comment, &r.place, r.deleted),
        (&r.local_time, &r.zone, r.offset_seconds, r.jd_ut),
        (r.time_status, r.latitude, r.longitude, &r.settings),
        (&r.tzdb_version, &r.engine_version, &r.ephemeris_version),
        r.sort_by_date,
    );
    let keys = (!is_copy).then_some((r.id, &r.source_db, &r.source_record, &r.exchange_id));
    Ok(format!("{own:?} {keys:?} {versions:?}"))
}

fn same(
    db: &Connection,
    before: &[String],
    after: &[GetClientRow],
    is_copy: bool,
) -> Result<(), StoreError> {
    let after = after
        .iter()
        .map(|r| content(db, r, is_copy))
        .collect::<Result<Vec<_>, _>>()?;
    if before == after {
        Ok(())
    } else {
        Err(StoreError::WrittenWrong)
    }
}

fn contents(
    db: &Connection,
    rows: &[GetClientRow],
    is_copy: bool,
) -> Result<Vec<String>, StoreError> {
    rows.iter().map(|r| content(db, r, is_copy)).collect()
}

/// Stops the program in the middle of a transfer when a test asks for it.
fn interruption_point() {
    #[cfg(test)]
    if std::env::var_os("ASTERION_TEST_CRASH").is_some() {
        std::process::abort();
    }
}

/// The record keeps its number, so repeating a move cannot make a second one.
fn relocate(
    db: &Connection,
    id: ClientId,
    collection_id: i64,
    parent_id: Option<ClientId>,
) -> Result<(), StoreError> {
    let before = family(db, id)?;
    let expected = contents(db, &before, false)?;
    for r in &before {
        one(q::SetCollection::builder()
            .collection_id(collection_id)
            .id(r.id)
            .build()
            .execute(db)?)?;
    }
    one(q::SetParent::builder()
        .parent_id(parent_id)
        .id(id)
        .build()
        .execute(db)?)?;
    q::MarkEdited::builder().id(id).build().execute(db)?;
    let after = family(db, id)?;
    same(db, &expected, &after, false)?;
    if after.iter().any(|r| r.collection_id != collection_id) {
        return Err(StoreError::WrittenWrong);
    }
    Ok(())
}

impl Store {
    /// Moves a record with everything inside it. The comment, the confirmations of time, the
    /// source versions and the key of the import go along, so a repeated import does not bring the
    /// record back to its old database.
    pub fn move_client(
        &mut self,
        id: ClientId,
        collection_id: i64,
        parent_id: Option<ClientId>,
    ) -> Result<(), StoreError> {
        let tx = self.write()?;
        read_client(&tx, id)?;
        check_parent(&tx, collection_id, parent_id, Some(id))?;
        relocate(&tx, id, collection_id, parent_id)?;
        interruption_point();
        tx.commit()?;
        Ok(())
    }

    /// Copies a record with everything inside it. Returns the new record.
    pub fn copy_client(
        &mut self,
        id: ClientId,
        collection_id: i64,
        parent_id: Option<ClientId>,
    ) -> Result<ClientId, StoreError> {
        let tx = self.write()?;
        read_client(&tx, id)?;
        // A copy may go inside the original.
        check_parent(&tx, collection_id, parent_id, None)?;
        let mut originals = family(&tx, id)?;
        originals.retain(|r| !r.deleted);
        let expected = contents(&tx, &originals, true)?;
        let mut copies: Vec<(ClientId, ClientId)> = Vec::new();
        for r in &originals {
            let parent = if r.id == id {
                parent_id
            } else {
                // The family lists parents first.
                let copy = copies.iter().find(|(old, _)| Some(*old) == r.parent_id);
                Some(copy.ok_or(StoreError::WrittenWrong)?.1)
            };
            q::CopyClient::builder()
                .collection_id(collection_id)
                .parent_id(parent)
                .id(r.id)
                .build()
                .execute(&tx)?;
            let copy = tx.last_insert_rowid();
            q::CopyVersions::builder()
                .copy(copy)
                .original(r.id)
                .build()
                .execute(&tx)?;
            copies.push((r.id, copy));
        }
        let new = copies[0].1;
        let mut written = family(&tx, new)?;
        written.sort_by_key(|r| r.id);
        same(&tx, &expected, &written, true)?;
        interruption_point();
        tx.commit()?;
        Ok(new)
    }

    /// Turns a folder into a database: its records move there, the folder itself disappears.
    pub fn folder_to_collection(&mut self, id: ClientId) -> Result<i64, StoreError> {
        let tx = self.write()?;
        let folder = read_client(&tx, id)?;
        let members = family(&tx, id)?;
        let children = members.iter().filter(|r| r.parent_id == Some(id));
        if !folder.is_folder || !children.clone().any(|r| !r.deleted) {
            return Err(StoreError::EmptyFolder);
        }
        q::AddCollection::builder()
            .name(&folder.name)
            .build()
            .execute(&tx)?;
        let collection = tx.last_insert_rowid();
        q::SortCollection::builder()
            .by_date(folder.sorts_by_date.into())
            .id(collection)
            .build()
            .execute(&tx)?;
        for child in children {
            relocate(&tx, child.id, collection, None)?;
        }
        q::HideImported::builder().id(id).build().execute(&tx)?;
        q::DeleteOwn::builder().id(id).build().execute(&tx)?;
        interruption_point();
        tx.commit()?;
        Ok(collection)
    }

    /// Order of records inside a record, or on the first level of a database.
    pub fn sort_level(
        &mut self,
        collection_id: i64,
        parent_id: Option<ClientId>,
        by_date: bool,
    ) -> Result<(), StoreError> {
        one(match parent_id {
            Some(id) => q::SortClient::builder()
                .by_date(by_date.into())
                .id(id)
                .build()
                .execute(&self.db)?,
            None => q::SortCollection::builder()
                .by_date(by_date.into())
                .id(collection_id)
                .build()
                .execute(&self.db)?,
        })
    }

    /// Deletes a database with all its records. The last database stays.
    pub fn delete_collection(&mut self, id: i64) -> Result<(), StoreError> {
        let tx = self.write()?;
        if q::ListCollections.query_many(&tx)?.len() < 2 {
            return Err(StoreError::LastCollection);
        }
        one(q::DeleteCollection::builder().id(id).build().execute(&tx)?)?;
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use rusqlite::Connection;

    use super::*;

    /// Every value of every table, to compare whole databases.
    fn dump(file: &Path) -> Vec<String> {
        let db = Connection::open(file).unwrap();
        let mut lines = Vec::new();
        for table in ["collection", "client", "source_version"] {
            let mut s = db
                .prepare(&format!("SELECT * FROM {table} ORDER BY id"))
                .unwrap();
            let columns = s.column_count();
            let mut rows = s.query([]).unwrap();
            while let Some(r) = rows.next().unwrap() {
                let values: Vec<_> = (0..columns).map(|i| r.get_ref(i).unwrap()).collect();
                lines.push(format!("{table} {values:?}"));
            }
        }
        lines
    }

    /// Outer(1) holds a folder(2) with a record(3); one more record(4) stays apart.
    fn filled(file: &Path) -> Store {
        let mut store = Store::open(file).unwrap();
        store.add_collection("Вторая").unwrap();
        let outer = store.add_folder(1, None, "Внешняя").unwrap();
        let inner = store.add_folder(1, Some(outer), "Внутренняя").unwrap();
        store.add_folder(1, Some(inner), "Запись").unwrap();
        store.add_folder(1, None, "Соседка").unwrap();
        store
            .db
            .execute_batch(
                "UPDATE client SET source_db = 'DB', source_record = 'R3', comment = 'слова',
                    time_status = 'confirmed' WHERE id = 3;
                 INSERT INTO source_version(client_id, file, state, name, comment, place, jd, parent)
                 VALUES (3, 'Sotis.db', 'accepted', 'Запись', 'слова', 'Город', 2458929.25, '');",
            )
            .unwrap();
        store
    }

    fn act(store: &mut Store, action: &str) {
        match action {
            "move" => store.move_client(1, 2, None).unwrap(),
            "copy" => drop(store.copy_client(1, 2, None).unwrap()),
            "folder" => drop(store.folder_to_collection(1).unwrap()),
            _ => unreachable!(),
        }
    }

    /// Runs only as the process that the next test kills.
    #[test]
    fn crashing_child() {
        if let Some(file) = std::env::var_os("ASTERION_TEST_CRASH") {
            let action = std::env::var("ASTERION_TEST_ACTION").unwrap();
            act(&mut Store::open(Path::new(&file)).unwrap(), &action);
        }
    }

    #[test]
    fn a_crash_before_the_end_changes_nothing_and_a_repeat_completes_the_work() {
        for action in ["move", "copy", "folder"] {
            let dir = tempfile::tempdir().unwrap();
            let file = dir.path().join("app.sqlite");
            drop(filled(&file));
            let before = dump(&file);
            let status = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "transfer::tests::crashing_child"])
                .env("ASTERION_TEST_CRASH", &file)
                .env("ASTERION_TEST_ACTION", action)
                .output()
                .unwrap()
                .status;
            assert!(!status.success(), "{action}: the process must be killed");
            let mut store = Store::open(&file).unwrap();
            assert_eq!(dump(&file), before, "{action}");

            act(&mut store, action);
            let untouched = filled(&dir.path().join("other.sqlite"));
            drop(untouched);
            let mut other = Store::open(&dir.path().join("other.sqlite")).unwrap();
            act(&mut other, action);
            drop((store, other));
            assert_eq!(
                dump(&file),
                dump(&dir.path().join("other.sqlite")),
                "{action}: the same as without the crash"
            );
        }
    }

    #[test]
    fn a_moved_record_takes_everything_along_and_a_repeat_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("app.sqlite");
        let mut store = filled(&file);
        let versions = |s: &Store| {
            let rows = family(&s.db, 3).unwrap();
            content(&s.db, &rows[0], false).unwrap()
        };
        let before = (store.client(3).unwrap(), versions(&store));
        store.move_client(1, 2, None).unwrap();
        let mut moved = store.client(3).unwrap();
        assert_eq!(moved.collection_id, 2);
        moved.collection_id = 1;
        assert_eq!((moved, versions(&store)), before);
        assert_eq!(store.clients(1).unwrap().len(), 1);
        assert_eq!(store.clients(2).unwrap().len(), 3);

        let once = dump(&file);
        store.move_client(1, 2, None).unwrap();
        assert_eq!(dump(&file), once);
        // The parent must be in the same database, and nothing goes into itself.
        assert!(matches!(
            store.move_client(1, 1, Some(2)),
            Err(StoreError::BadParent)
        ));
        assert!(matches!(
            store.move_client(1, 2, Some(3)),
            Err(StoreError::BadParent)
        ));
        assert_eq!(dump(&file), once);
    }

    #[test]
    fn a_copy_is_complete_and_apart_from_the_original() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = filled(&dir.path().join("app.sqlite"));
        let copy = store.copy_client(1, 1, Some(2)).unwrap();
        assert_eq!(store.client(copy).unwrap().parent_id, Some(2));
        let copies: Vec<_> = store
            .clients(1)
            .unwrap()
            .into_iter()
            .filter(|c| c.id >= copy)
            .collect();
        assert_eq!(copies.len(), 3);
        let record = copies.iter().find(|c| c.name == "Запись").unwrap();
        assert_eq!(record.comment, "слова");
        assert!(!record.from_sotis);
        assert_eq!(read_versions(&store.db, record.id).unwrap().len(), 1);
        store.delete_client(record.id).unwrap();
        assert_eq!(store.client(3).unwrap().comment, "слова");
    }

    #[test]
    fn a_folder_becomes_a_database() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = filled(&dir.path().join("app.sqlite"));
        let new = store.folder_to_collection(1).unwrap();
        let names: Vec<_> = store.collections().unwrap();
        assert_eq!(names.last().unwrap().name, "Внешняя");
        assert_eq!(store.clients(new).unwrap().len(), 2);
        assert_eq!(store.client(2).unwrap().parent_id, None);
        assert!(matches!(store.client(1), Err(StoreError::NotFound)));
        assert!(matches!(
            store.folder_to_collection(4),
            Err(StoreError::EmptyFolder)
        ));
    }

    #[test]
    fn the_last_database_cannot_be_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = filled(&dir.path().join("app.sqlite"));
        store.delete_collection(1).unwrap();
        assert!(matches!(
            store.delete_collection(2),
            Err(StoreError::LastCollection)
        ));
        assert!(matches!(store.client(3), Err(StoreError::NotFound)));
    }

    #[test]
    fn a_database_of_the_first_version_is_brought_up_to_date() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("old.sqlite");
        let old = Connection::open(&file).unwrap();
        old.execute_batch(include_str!("schema.sql")).unwrap();
        old.execute_batch(
            "PRAGMA user_version = 1; PRAGMA application_id = 0x534F5449;
             INSERT INTO collection(name) VALUES ('Старая');",
        )
        .unwrap();
        drop(old);
        let mut store = Store::open(&file).unwrap();
        assert_eq!(store.collections().unwrap()[0].name, "Старая");
        store.sort_level(1, None, true).unwrap();
        drop(store);
        assert!(Store::open(&file).unwrap().collections().unwrap()[0].sorts_by_date);
    }
}
