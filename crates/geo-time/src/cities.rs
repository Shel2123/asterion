use std::path::Path;
use std::sync::Mutex;

use rusqlite::{Connection, OpenFlags, params};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

#[derive(Debug, thiserror::Error)]
pub enum CityError {
    #[error("city database: {0}")]
    Database(#[from] rusqlite::Error),
}

#[derive(Debug, Clone, PartialEq)]
pub struct City {
    pub id: i64,
    /// Russian name when GeoNames has one.
    pub name: String,
    pub latin: String,
    pub region: String,
    pub country: String,
    pub latitude: f64,
    pub longitude: f64,
    pub population: i64,
}

/// Read-only city database built by `scripts/make-cities.py`.
pub struct Cities(Mutex<Connection>);

/// Must equal `fold` in `scripts/make-cities.py`.
fn fold(text: &str) -> String {
    let clean: String = text
        .to_lowercase()
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    clean.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Cities {
    pub fn open(file: &Path) -> Result<Self, CityError> {
        let db = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        // Fail now rather than at the first search.
        db.query_row("SELECT count(*) FROM city LIMIT 1", [], |_| Ok(()))?;
        Ok(Self(Mutex::new(db)))
    }

    /// Cities with a name that starts with `query`. Exact names first, then by population.
    pub fn search(&self, query: &str, limit: u32) -> Result<Vec<City>, CityError> {
        let folded = fold(query);
        if folded.is_empty() {
            return Ok(Vec::new());
        }
        let end = format!("{folded}\u{10FFFF}");
        let db = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut statement = db.prepare_cached(
            "SELECT c.id, c.name, c.latin, c.region, c.country, c.lat, c.lon, c.population
             FROM city_name n JOIN city c ON c.id = n.city_id
             WHERE n.folded >= ?1 AND n.folded < ?2
             GROUP BY c.id
             ORDER BY max(n.folded = ?1) DESC, c.population DESC, c.id
             LIMIT ?3",
        )?;
        let rows = statement.query_map(params![folded, end, limit], |r| {
            Ok(City {
                id: r.get(0)?,
                name: r.get(1)?,
                latin: r.get(2)?,
                region: r.get(3)?,
                country: r.get(4)?,
                latitude: r.get(5)?,
                longitude: r.get(6)?,
                population: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}
