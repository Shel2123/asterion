use astro_core::Settings;
use geo_time::Civil;
use serde::{Deserialize, Serialize};

pub type ClientId = i64;

macro_rules! text_enum {
    ($(#[$meta:meta])* $name:ident { $($(#[$vmeta:meta])* $variant:ident = $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        pub enum $name { $($(#[$vmeta])* $variant),+ }

        impl rusqlite::ToSql for $name {
            fn to_sql(&self, target: rusqlite::types::Assign<'_>) -> rusqlite::Result<()> {
                match self { $(Self::$variant => $text),+ }.to_sql(target)
            }
        }
        impl rusqlite::types::FromSql for $name {
            fn column_result(
                value: rusqlite::types::ValueRef<'_>,
            ) -> rusqlite::types::FromSqlResult<Self> {
                match value.as_str()? {
                    $($text => Ok(Self::$variant),)+
                    _ => Err(rusqlite::types::FromSqlError::InvalidType),
                }
            }
        }
    };
}

text_enum! {
    Sex { Male = "male", Female = "female", Unspecified = "unspecified" }
}

text_enum! {
    /// How far the moment of a record can be trusted.
    TimeStatus {
        /// Offset fits the place and UTC is confirmed by another source.
        Verified = "verified",
        /// Entered or confirmed by the user.
        Confirmed = "confirmed",
        /// Offset fits the place, UTC has no independent source. A chart carries a warning.
        Unverified = "unverified",
        /// UTC is confirmed, the offset was lost. Can be confirmed as a group.
        OffsetLost = "offset_lost",
        /// Neither UTC nor the offset can be trusted.
        NeedsReview = "needs_review",
        /// Sources give different moments.
        Conflict = "conflict",
        /// No moment or no place.
        Missing = "missing",
    }
}

impl TimeStatus {
    /// Whether a chart may be calculated before the user confirms the time.
    pub fn allows_chart(self) -> bool {
        matches!(self, Self::Verified | Self::Confirmed | Self::Unverified)
    }
}

text_enum! {
    VersionState { Accepted = "accepted", Pending = "pending", Rejected = "rejected" }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Collection {
    pub id: i64,
    pub name: String,
    pub count: u32,
    /// Order of the first level.
    pub sorts_by_date: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
}

/// A chosen moment. `zone` is empty when the user gave a fixed offset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimeChoice {
    pub local: Civil,
    pub zone: Option<String>,
    pub offset_seconds: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Client {
    pub id: ClientId,
    pub collection_id: i64,
    pub parent_id: Option<ClientId>,
    pub is_folder: bool,
    pub name: String,
    pub sex: Sex,
    pub comment: String,
    pub local: Option<Civil>,
    pub zone: Option<String>,
    pub offset_seconds: Option<i32>,
    pub jd_ut: Option<f64>,
    pub time_status: TimeStatus,
    pub place: Option<Place>,
    pub settings: Settings,
    pub tzdb_version: String,
    pub engine_version: String,
    pub ephemeris_version: String,
    pub from_sotis: bool,
    /// Order of the records inside this one.
    pub sorts_by_date: bool,
    /// Number of source versions that wait for a decision.
    pub pending: u32,
}

/// What the user fills in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientDraft {
    pub name: String,
    pub sex: Sex,
    pub comment: String,
    pub time: TimeChoice,
    pub place: Place,
    pub settings: Settings,
}

/// The moment as stored by Sotis and what the program proposes for it.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceTime {
    pub jd_ut: f64,
    pub source_offset_seconds: i32,
    pub source_local: Civil,
    pub zone: Option<String>,
    pub proposed_offset_seconds: i32,
    pub proposed_local: Civil,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceVersion {
    pub id: i64,
    pub file: String,
    pub state: VersionState,
    pub name: String,
    pub comment: String,
    pub place: Option<Place>,
    pub time: Option<SourceTime>,
}

/// Which records the search looks at, before any calculation.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordFilter {
    pub collections: Vec<i64>,
    /// No entries mean any.
    pub sexes: Vec<Sex>,
    /// Part of the comment, in any case. Empty means any.
    pub comment: String,
}
