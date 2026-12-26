use jiff::tz::{TimeZone, TimeZoneDatabase};
use tzf_rs::DefaultFinder;

use crate::TimeError;

/// Time zones by coordinates and by IANA name, from data inside the program.
pub struct Zones {
    finder: DefaultFinder,
    database: TimeZoneDatabase,
}

impl Default for Zones {
    fn default() -> Self {
        Self {
            finder: DefaultFinder::new(),
            database: TimeZoneDatabase::bundled(),
        }
    }
}

/// Version of the bundled IANA rules, saved with each chart.
pub fn tzdb_version() -> String {
    jiff_tzdb::VERSION.to_owned()
}

impl Zones {
    /// IANA zone at a place, for example `Europe/Moscow`.
    pub fn at(&self, latitude: f64, longitude: f64) -> Option<String> {
        let name = self.finder.get_tz_name(longitude, latitude);
        // At sea the finder answers with fixed Etc/GMT zones, which are valid too.
        (!name.is_empty() && self.database.get(name).is_ok()).then(|| name.to_owned())
    }

    pub(crate) fn get(&self, name: &str) -> Result<TimeZone, TimeError> {
        self.database
            .get(name)
            .map_err(|_| TimeError::UnknownZone(name.to_owned()))
    }

    /// Every IANA name, sorted.
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<_> = self.database.available().map(|n| n.to_string()).collect();
        names.sort();
        names
    }
}
