//! Text files of this program.

use std::io::Write;
use std::path::Path;

use crate::StoreError;

/// `wrong` is what to say about a file that is not a text.
pub(crate) fn read_text(file: &Path, wrong: StoreError) -> Result<String, StoreError> {
    std::fs::read_to_string(file).map_err(|e| match e.kind() {
        std::io::ErrorKind::InvalidData => wrong,
        _ => e.into(),
    })
}

/// The file appears whole or not at all.
pub(crate) fn write_whole(file: &Path, text: &str) -> Result<(), StoreError> {
    let mut name = file
        .file_name()
        .ok_or(std::io::ErrorKind::InvalidFilename)
        .map_err(std::io::Error::from)?
        .to_os_string();
    name.push(".new");
    let new = file.with_file_name(name);
    let result = write_synced(&new, text).and_then(|()| std::fs::rename(&new, file));
    if result.is_err() {
        // The first error says more than a failed cleaning.
        let _ = std::fs::remove_file(&new);
    }
    Ok(result?)
}

fn write_synced(file: &Path, text: &str) -> std::io::Result<()> {
    let mut f = std::fs::File::create(file)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()
}
