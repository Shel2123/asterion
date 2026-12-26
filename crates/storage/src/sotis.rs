//! Read-only access to the files of the original program.

use std::path::{Path, PathBuf};

use geo_time::Civil;
use rusqlite::{Connection, OpenFlags};

use crate::StoreError;

#[derive(Debug, Clone, PartialEq)]
pub struct SotisDatabase {
    pub ids: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SotisRecord {
    pub database: String,
    pub ids: String,
    pub parent: String,
    pub name: String,
    pub sex: Option<i64>,
    pub comment: String,
    pub place: String,
    pub jd: Option<f64>,
    /// Fraction of a day, east positive.
    pub gmt: Option<f64>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
}

impl SotisRecord {
    pub fn moment(&self) -> Option<(f64, f64, f64, f64)> {
        Some((
            self.jd?,
            self.gmt.unwrap_or(0.0),
            self.latitude?,
            self.longitude?,
        ))
    }

    pub fn same_moment(&self, other: &Self) -> bool {
        (self.jd, self.gmt, self.latitude, self.longitude)
            == (other.jd, other.gmt, other.latitude, other.longitude)
    }
}

pub fn read_database(file: &Path) -> Result<(Vec<SotisDatabase>, Vec<SotisRecord>), StoreError> {
    if !file.is_file() {
        return Err(std::io::Error::from(std::io::ErrorKind::NotFound).into());
    }
    let db = Connection::open_with_flags(
        file,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    let tables: i64 = db
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name IN ('base','baser')",
            [],
            |r| r.get(0),
        )
        .map_err(|_| StoreError::NotSotis)?;
    if tables != 2 {
        return Err(StoreError::NotSotis);
    }
    // One transaction, so both reads see the same state even if Sotis is running.
    let read = db.unchecked_transaction()?;
    let databases = read
        .prepare("SELECT ids, coalesce(name,'') FROM baser ORDER BY rowid")?
        .query_map([], |r| {
            Ok(SotisDatabase {
                ids: r.get(0)?,
                name: r.get(1)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    let records = read
        .prepare(
            "SELECT base_ids, ids, coalesce(prnts,''), coalesce(name,''), sex, coalesce(comm,''),
                    coalesce(city,''), jd, gmt, lat, lon
             FROM base ORDER BY rowid",
        )?
        .query_map([], |r| {
            Ok(SotisRecord {
                database: r.get(0)?,
                ids: r.get(1)?,
                parent: r.get(2)?,
                name: r.get(3)?,
                sex: r.get(4)?,
                comment: r.get(5)?,
                place: r.get(6)?,
                jd: r.get(7)?,
                gmt: r.get(8)?,
                latitude: r.get(9)?,
                longitude: r.get(10)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok((databases, records))
}

/// Moments saved outside the database: `.smh` charts and the text list `Example.txt`.
#[derive(Debug, Default)]
pub struct Evidence {
    /// (jd, latitude, longitude) from `.smh` files, written independently of the database.
    charts: Vec<(f64, f64, f64)>,
    /// (name, jd) from the text list, precise to a minute.
    list: Vec<(String, f64)>,
}

impl Evidence {
    /// Looks around a database at `<Sotis>/bank/Sotis.db`. Unreadable files give no evidence.
    pub fn collect(database_file: &Path) -> Self {
        let mut found = Self::default();
        let Some(bank) = database_file.parent() else {
            return found;
        };
        if let Ok(bytes) = std::fs::read(bank.join("Example.txt")) {
            found.list = decode_cp1251(&bytes)
                .lines()
                .filter_map(example_line)
                .collect();
        }
        let Some(root) = bank.parent() else {
            return found;
        };
        for dir in [root.to_owned(), root.join("save")] {
            for file in files_with(&dir, |n| n.to_lowercase().ends_with(".smh")) {
                if let Ok(bytes) = std::fs::read(file) {
                    found.charts.extend(smh_moments(&bytes));
                }
            }
        }
        found
    }

    pub fn confirms(&self, record: &SotisRecord) -> bool {
        let Some((jd, _, lat, lon)) = record.moment() else {
            return false;
        };
        self.charts.iter().any(|c| {
            (c.0 - jd).abs() < 2.0 / 86400.0 && (c.1 - lat).abs() < 0.02 && (c.2 - lon).abs() < 0.02
        }) || self
            .list
            .iter()
            .any(|(name, t)| *name == record.name && (t - jd).abs() < 1.0 / 1440.0)
    }
}

/// Backups made by Sotis next to its database, oldest first.
pub fn backups_beside(database_file: &Path) -> Vec<PathBuf> {
    database_file.parent().map_or_else(Vec::new, |bank| {
        files_with(bank, |n| n.starts_with("Sotis_") && n.ends_with(".backup"))
    })
}

fn files_with(dir: &Path, accept: impl Fn(&str) -> bool) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<_> = entries
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(&accept))
        .map(|e| e.path())
        .collect();
    files.sort();
    files
}

/// "Name; 17.11.1944; 10:20; -4; place; ...". Returns the name and the UTC Julian day.
fn example_line(line: &str) -> Option<(String, f64)> {
    let fields: Vec<_> = line.split(';').map(str::trim).collect();
    let numbers = |text: &str, by: char| -> Option<Vec<i16>> {
        text.split(by).map(|n| n.parse().ok()).collect()
    };
    let date = numbers(fields.get(1)?, '.')?;
    let time = numbers(fields.get(2)?, ':')?;
    let offset: f64 = fields.get(3)?.parse().ok()?;
    let local = Civil {
        year: *date.get(2)?,
        month: i8::try_from(*date.get(1)?).ok()?,
        day: i8::try_from(*date.first()?).ok()?,
        hour: i8::try_from(*time.first()?).ok()?,
        minute: i8::try_from(*time.get(1)?).ok()?,
        second: 0,
    };
    let moment = geo_time::jd_of(local, (offset * 3600.0).round() as i32).ok()?;
    Some((fields[0].to_owned(), moment.jd_ut))
}

fn smh_moments(bytes: &[u8]) -> Vec<(f64, f64, f64)> {
    let Some(text) = decode_ini(bytes) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut current = [None; 4];
    // The extra section header closes the last section.
    for line in text.lines().chain(std::iter::once("[")) {
        if line.starts_with('[') {
            // A chart without an offset may have been saved from an already damaged record.
            if let [Some(jd), Some(lat), Some(lon), Some(_offset)] = std::mem::take(&mut current) {
                found.push((jd, lat, lon));
            }
        } else if let Some((key, value)) = line.split_once('=') {
            let slot = match key.trim() {
                "CD.JD" => 0,
                "CD.Lat" => 1,
                "CD.Lon" => 2,
                "CD.Grinv" => 3,
                _ => continue,
            };
            current[slot] = value.trim().replace(',', ".").parse::<f64>().ok();
        }
    }
    found
}

/// Encoded INI file of Sotis: 8 header bytes, length, data. See docs/stage-0/file-formats.md.
fn decode_ini(bytes: &[u8]) -> Option<String> {
    let mut key = 0xC1_u8;
    let mut header = [0_u8; 8];
    for (plain, byte) in header.iter_mut().zip(bytes.get(..8)?) {
        *plain = byte ^ key;
        key = key.wrapping_add(*plain);
    }
    let length = u32::from_le_bytes(bytes.get(8..12)?.try_into().ok()?) as usize;
    let data = bytes.get(12..12_usize.checked_add(length)?)?;
    if !matches!(header[3], 2 | 3) {
        return None;
    }
    let step = header[0].wrapping_add(0x9E);
    let plain: Vec<u8> = data
        .iter()
        .map(|byte| {
            let p = byte ^ key;
            key = key.wrapping_add(step);
            p
        })
        .collect();
    // Only keys and numbers are used, and they are ASCII in every encoding.
    Some(String::from_utf8_lossy(&plain).into_owned())
}

fn decode_cp1251(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| match b {
            0..=0x7F => char::from(b),
            0xC0..=0xFF => char::from_u32(0x410 + u32::from(b) - 0xC0).unwrap_or('?'),
            0xA8 => 'Ё',
            0xB8 => 'ё',
            0xB0 => '°',
            _ => '?',
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn encode_ini(text: &str) -> Vec<u8> {
        let header = [0x29_u8, 0xC4, 0x55, 0x02, 0, 0, 0, 0];
        let mut key = 0xC1_u8;
        let mut out = Vec::new();
        for plain in header {
            out.push(plain ^ key);
            key = key.wrapping_add(plain);
        }
        out.extend((text.len() as u32).to_le_bytes());
        for plain in text.bytes() {
            out.push(plain ^ key);
            key = key.wrapping_add(header[0].wrapping_add(0x9E));
        }
        out
    }

    #[test]
    fn reads_encoded_charts() {
        let bytes = encode_ini(
            "[CARD0]\r\nCD.JD=2458929,5\r\nCD.Lat=55.75\r\nCD.Lon=37.6\r\nCD.Grinv=0,125\r\n\
             [NO OFFSET]\r\nCD.JD=1\r\nCD.Lat=1\r\nCD.Lon=1\r\n",
        );
        assert_eq!(smh_moments(&bytes), [(2_458_929.5, 55.75, 37.6)]);
        assert!(smh_moments(b"short").is_empty());
        assert!(smh_moments(&bytes[..40]).is_empty());
    }

    #[test]
    fn reads_example_list() {
        let (name, jd) = example_line("Имя; 20.03.2020; 15:00; +3; Москва; x").unwrap();
        assert_eq!((name.as_str(), jd), ("Имя", 2_458_929.0));
        assert!(example_line("broken").is_none());
    }
}
