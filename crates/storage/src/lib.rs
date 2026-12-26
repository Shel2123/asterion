//! Local database of clients, import from Sotis and backups.

mod backup;
mod client;
mod import;
mod sotis;
mod store;

pub use client::{
    Client, ClientDraft, ClientId, Collection, Place, Sex, SourceTime, SourceVersion, TimeChoice,
    TimeStatus, VersionState,
};
pub use import::ImportReport;
pub use store::Store;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("database: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("time: {0}")]
    Time(#[from] geo_time::TimeError),
    #[error("saved settings are damaged: {0}")]
    Settings(#[from] serde_json::Error),
    #[error("file: {0}")]
    Io(#[from] std::io::Error),
    #[error("record not found")]
    NotFound,
    #[error("this is not a Sotis database")]
    NotSotis,
    #[error("this is not a backup of this program, or the file is damaged")]
    BadBackup,
    #[error("the database was made by a newer version of the program")]
    TooNew,
    #[error("the place is out of range")]
    BadPlace,
    #[error("the record cannot be moved into itself")]
    BadParent,
}
