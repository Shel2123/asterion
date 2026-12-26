use std::path::Path;
use std::time::Duration;

use rusqlite::backup::Backup;
use rusqlite::{Connection, OpenFlags};

use crate::store::{APPLICATION_ID, SCHEMA_VERSION, configure, pragma, update_schema};
use crate::{Store, StoreError};

fn copy(from: &Connection, to: &mut Connection) -> Result<(), StoreError> {
    Backup::new(from, to)?.run_to_completion(256, Duration::ZERO, None)?;
    Ok(())
}

fn check(db: &Connection) -> Result<(), StoreError> {
    let sound = || -> Result<bool, StoreError> {
        let result: String = db.pragma_query_value(None, "integrity_check", |r| r.get(0))?;
        Ok(result == "ok" && pragma(db, "application_id")? == APPLICATION_ID)
    };
    if !sound().unwrap_or(false) {
        return Err(StoreError::BadBackup);
    }
    match pragma(db, "user_version")? {
        v if v > SCHEMA_VERSION => Err(StoreError::TooNew),
        v if v < 1 => Err(StoreError::BadBackup),
        _ => Ok(()),
    }
}

impl Store {
    /// Writes a complete copy to `file`. An existing file is replaced only by a finished copy.
    pub fn backup_to(&self, file: &Path) -> Result<(), StoreError> {
        let mut partial = file.as_os_str().to_owned();
        partial.push(".partial");
        let partial = Path::new(&partial);
        let _ = std::fs::remove_file(partial);
        let result = (|| {
            let mut target = Connection::open(partial)?;
            copy(&self.db, &mut target)?;
            check(&target)?;
            target.close().map_err(|(_, e)| e)?;
            Ok(std::fs::rename(partial, file)?)
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(partial);
        }
        result
    }

    /// Replaces all data with a backup. The backup is checked first, and the current data is
    /// saved to `safety_copy`.
    pub fn restore_from(&mut self, file: &Path, safety_copy: &Path) -> Result<(), StoreError> {
        let source = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|_| StoreError::BadBackup)?;
        check(&source)?;
        self.backup_to(safety_copy)?;
        copy(&source, &mut self.db)?;
        configure(&self.db)?;
        // The copy may be older than the program.
        update_schema(&mut self.db)
    }
}
