//! `.sdb`, the exchange file of Sotis: one JSON text with whole databases.
//! The format was read from the code of the program, see docs/stage-2-findings.md.

use std::fmt::Write as _;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use geo_time::{Civil, Moment, civil_at, jd_of};
use rusqlite::Connection;
use serde_json::Value;

use crate::queries as q;
use crate::sotis::{SotisDatabase, SotisRecord};
use crate::store::{one, read_client};
use crate::{Client, ClientId, Sex, Store, StoreError};

const FORMAT: &str = "SotisBaseExport";
/// The version that Sotis 3.11 writes.
const VERSION: u8 = 2;

/// Sotis refuses a database whose checksum does not fit its header.
fn signature(name: &str, marker: i64, id: &str, author: &str, uid: i64) -> String {
    let text = format!("{name}{marker}{id}:234ewr9057823{{-}}4972309:{author}{uid}");
    format!("{:x}", md5::compute(text))
}

/// Up to five decimals without trailing zeros, as Sotis writes numbers.
fn number(value: f64) -> String {
    let text = format!("{value:.5}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0" } else { text }.to_owned()
}

fn quoted(text: &str) -> String {
    let lines = text.replace("\r\n", "\n").replace('\r', "\n");
    Value::from(lines.replace('\n', "\r\n")).to_string()
}

fn date_text(c: Civil) -> String {
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        c.year, c.month, c.day, c.hour, c.minute, c.second
    )
}

fn date_parse(text: &str) -> Option<Civil> {
    let numbers: Vec<i16> = text
        .split(['-', ' ', ':', 'T'])
        .map(|n| n.trim().parse().ok())
        .collect::<Option<_>>()?;
    let [year, rest @ ..] = numbers.as_slice() else {
        return None;
    };
    let rest: Vec<i8> = rest
        .iter()
        .map(|n| i8::try_from(*n).ok())
        .collect::<Option<_>>()?;
    let [month, day, hour, minute, second] = rest[..] else {
        return None;
    };
    Some(Civil {
        year: *year,
        month,
        day,
        hour,
        minute,
        second,
    })
}

#[derive(Debug, Clone, PartialEq)]
struct Item {
    id: String,
    parent: String,
    name: String,
    chart: Option<ItemChart>,
}

#[derive(Debug, Clone, PartialEq)]
struct ItemChart {
    local: Civil,
    latitude: String,
    longitude: String,
    /// Hours, east positive.
    gmt: String,
    sex: i64,
    city: String,
    comment: String,
}

#[derive(Debug, Clone, PartialEq)]
struct Base {
    id: String,
    name: String,
    items: Vec<Item>,
}

fn write(bases: &[Base]) -> String {
    let mut out = format!(r#"{{"type":"{FORMAT}","vers":{VERSION},"bases":["#);
    for (i, b) in bases.iter().enumerate() {
        let comma = if i > 0 { "," } else { "" };
        let sign = signature(&b.name, 0, &b.id, "", 0);
        let _ = write!(
            out,
            r#"{comma}{{"vers":{VERSION},"id":{},"name":{},"marker":0,"uid":0,"sign":"{sign}","comment":"","items":["#,
            quoted(&b.id),
            quoted(&b.name),
        );
        for (i, item) in b.items.iter().enumerate() {
            let comma = if i > 0 { "," } else { "" };
            let _ = write!(
                out,
                r#"{comma}{{"id":{},"prnt":{},"name":{}"#,
                quoted(&item.id),
                quoted(&item.parent),
                quoted(&item.name),
            );
            if let Some(c) = &item.chart {
                let _ = write!(
                    out,
                    r#","dt":"{}","lat":{},"lon":{},"gmt":{},"sex":{},"cityname":{}"#,
                    date_text(c.local),
                    c.latitude,
                    c.longitude,
                    c.gmt,
                    c.sex,
                    quoted(&c.city),
                );
                if !c.comment.is_empty() {
                    let _ = write!(out, r#","comment":{}"#, quoted(&c.comment));
                }
            }
            out.push('}');
        }
        out.push_str("]}");
    }
    out.push_str("]}");
    out
}

/// Reads one object of the file and names the field that cannot be understood.
struct Fields<'a> {
    value: &'a Value,
    record: String,
}

impl Fields<'_> {
    fn bad(&self, column: &'static str, found: &Value) -> StoreError {
        StoreError::BadSource {
            record: self.record.clone(),
            column,
            found: found.to_string(),
        }
    }

    fn text(&self, column: &'static str) -> Result<String, StoreError> {
        match self.value.get(column) {
            None | Some(Value::Null) => Ok(String::new()),
            Some(Value::String(s)) => Ok(s.clone()),
            Some(Value::Number(n)) => Ok(n.to_string()),
            Some(other) => Err(self.bad(column, other)),
        }
    }

    fn number(&self, column: &'static str) -> Result<Option<f64>, StoreError> {
        let number = match self.value.get(column) {
            None | Some(Value::Null) => return Ok(None),
            Some(Value::Number(n)) => n.as_f64(),
            Some(Value::String(s)) if s.is_empty() => return Ok(None),
            Some(Value::String(s)) => s.trim().replace(',', ".").parse().ok(),
            Some(_) => None,
        };
        number
            .filter(|n| n.is_finite())
            .map(Some)
            .ok_or_else(|| self.bad(column, &self.value[column]))
    }

    fn key(&self, column: &'static str) -> Result<String, StoreError> {
        let text = self.text(column)?;
        if text.is_empty() {
            return Err(self.bad(column, &Value::Null));
        }
        Ok(text)
    }
}

fn list<'a>(value: &'a Value, name: &str) -> &'a [Value] {
    value
        .get(name)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

pub(crate) fn read(text: &str) -> Result<(Vec<SotisDatabase>, Vec<SotisRecord>), StoreError> {
    let text = text.trim_start_matches('\u{feff}');
    let root: Value = serde_json::from_str(text).map_err(|_| StoreError::NotSotis)?;
    if root.get("type").and_then(Value::as_str) != Some(FORMAT) {
        return Err(StoreError::NotSotis);
    }
    let mut databases = Vec::new();
    let mut records = Vec::new();
    for base in list(&root, "bases") {
        let fields = Fields {
            value: base,
            record: String::new(),
        };
        let ids = fields.key("id")?;
        let name = fields.text("name")?;
        let whole = |column| Ok::<_, StoreError>(fields.number(column)?.unwrap_or(0.0) as i64);
        let (marker, uid) = (whole("marker")?, whole("uid")?);
        let author = if uid > 0 {
            fields.text("author")?
        } else {
            String::new()
        };
        let sign = fields.text("sign")?;
        if sign != signature(&name, marker, &ids, &author, uid) {
            return Err(StoreError::BadSignature(name));
        }
        for item in list(base, "items") {
            let mut fields = Fields {
                value: item,
                record: String::new(),
            };
            fields.record = fields.key("id")?;
            let date = fields.text("dt")?;
            let mut record = SotisRecord {
                database: ids.clone(),
                ids: fields.record.clone(),
                parent: fields.text("prnt")?,
                name: fields.text("name")?,
                sex: None,
                comment: String::new(),
                place: String::new(),
                jd: None,
                gmt: None,
                latitude: None,
                longitude: None,
            };
            if !date.is_empty() {
                let hours = fields.number("gmt")?.unwrap_or(0.0);
                let local = date_parse(&date).ok_or_else(|| fields.bad("dt", &item["dt"]))?;
                // Whole seconds: five decimals of an hour are finer than that.
                let moment = jd_of(local, (hours * 3600.0).round() as i32)?;
                record.jd = Some(moment.jd_ut);
                record.gmt = Some(f64::from(moment.offset_seconds) / 86400.0);
                record.latitude = fields.number("lat")?;
                record.longitude = fields.number("lon")?;
                record.sex = fields.number("sex")?.map(|n| n as i64);
                record.place = fields.text("cityname")?;
                record.comment = fields.text("comment")?;
            }
            records.push(record);
        }
        databases.push(SotisDatabase { ids, name });
    }
    Ok((databases, records))
}

/// Sotis names records by milliseconds and three letters.
struct NewIds {
    milliseconds: u128,
    count: u32,
}

impl NewIds {
    fn new() -> Self {
        Self {
            milliseconds: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_millis()),
            count: 0,
        }
    }

    fn next(&mut self) -> String {
        let n = self.count;
        self.count += 1;
        let letter = |i: u32| char::from(b'A' + (i % 26) as u8);
        let milliseconds = self.milliseconds + u128::from(n / 17576);
        format!(
            "{milliseconds:013}{}{}{}",
            letter(n / 676),
            letter(n / 26),
            letter(n)
        )
    }
}

fn record_id(db: &Connection, id: ClientId, new: &mut NewIds) -> Result<String, StoreError> {
    let row = q::GetClient::builder().id(id).build().query_opt(db)?;
    let row = row.ok_or(StoreError::NotFound)?;
    if let Some(known) = row.source_record.or(row.exchange_id) {
        return Ok(known);
    }
    let made = new.next();
    one(q::SetClientExchange::builder()
        .exchange_id(Some(&made))
        .id(id)
        .build()
        .execute(db)?)?;
    Ok(made)
}

fn collection_id(db: &Connection, id: i64, new: &mut NewIds) -> Result<String, StoreError> {
    let row = q::GetCollectionKeys::builder().id(id).build();
    let row = row.query_opt(db)?.ok_or(StoreError::NotFound)?;
    if let Some(known) = row.source_id.or(row.exchange_id) {
        return Ok(known);
    }
    let made = new.next();
    one(q::SetCollectionExchange::builder()
        .exchange_id(Some(&made))
        .id(id)
        .build()
        .execute(db)?)?;
    Ok(made)
}

fn chart_of(c: &Client) -> Result<Option<ItemChart>, StoreError> {
    let (Some(jd_ut), Some(offset_seconds), Some(place)) = (c.jd_ut, c.offset_seconds, &c.place)
    else {
        return Ok(None);
    };
    Ok(Some(ItemChart {
        local: civil_at(Moment {
            jd_ut,
            offset_seconds,
        })?,
        latitude: number(place.latitude),
        longitude: number(place.longitude),
        gmt: number(f64::from(offset_seconds) / 3600.0),
        sex: match c.sex {
            Sex::Female => 0,
            Sex::Male => 1,
            Sex::Unspecified => 2,
        },
        city: place.name.clone(),
        comment: c.comment.clone(),
    }))
}

/// Children of a record, or of the first level, after their parent.
fn items(
    db: &Connection,
    clients: &[Client],
    parent: Option<(ClientId, &str)>,
    new: &mut NewIds,
    out: &mut Vec<Item>,
) -> Result<(), StoreError> {
    for c in clients
        .iter()
        .filter(|c| c.parent_id == parent.map(|p| p.0))
    {
        let id = record_id(db, c.id, new)?;
        out.push(Item {
            id: id.clone(),
            parent: parent.map_or("", |p| p.1).to_owned(),
            name: c.name.clone(),
            chart: chart_of(c)?,
        });
        items(db, clients, Some((c.id, &id)), new, out)?;
    }
    Ok(())
}

/// The finished file must say the same as the records it was made from.
fn check(file: &Path, bases: &[Base]) -> Result<(), StoreError> {
    let (databases, records) = read(&std::fs::read_to_string(file)?)?;
    let plain = |s: &str| s.replace("\r\n", "\n").replace('\r', "\n");
    let names = databases.iter().map(|d| (&d.ids, plain(&d.name)));
    let same_names = names.eq(bases.iter().map(|b| (&b.id, plain(&b.name))));
    let expected: Vec<_> = bases
        .iter()
        .flat_map(|b| b.items.iter().map(move |i| (b, i)))
        .collect();
    let same_items = expected.len() == records.len()
        && expected.iter().zip(&records).all(|((b, i), r)| {
            let keys = (&b.id, &i.id, &i.parent, plain(&i.name))
                == (&r.database, &r.ids, &r.parent, plain(&r.name));
            let chart = match &i.chart {
                None => r.jd.is_none(),
                Some(c) => {
                    let offset_seconds = (r.gmt.unwrap_or(0.0) * 86400.0).round() as i32;
                    let local = r.jd.and_then(|jd_ut| {
                        civil_at(Moment {
                            jd_ut,
                            offset_seconds,
                        })
                        .ok()
                    });
                    local == Some(c.local)
                        && number(f64::from(offset_seconds) / 3600.0) == c.gmt
                        && r.latitude.map(number).as_ref() == Some(&c.latitude)
                        && r.longitude.map(number).as_ref() == Some(&c.longitude)
                        && r.sex == Some(c.sex)
                        && plain(&r.place) == plain(&c.city)
                        && plain(&r.comment) == plain(&c.comment)
                }
            };
            keys && chart
        });
    if same_names && same_items {
        Ok(())
    } else {
        Err(StoreError::WrittenWrong)
    }
}

fn save(file: &Path, bases: &[Base]) -> Result<(), StoreError> {
    let mut partial = file.as_os_str().to_owned();
    partial.push(".partial");
    let partial = Path::new(&partial);
    let result = (|| {
        std::fs::write(partial, write(bases))?;
        check(partial, bases)?;
        Ok(std::fs::rename(partial, file)?)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(partial);
    }
    result
}

impl Store {
    /// Writes whole databases for Sotis. An existing file is replaced only by a finished one that
    /// was read again and compared. Returns the number of records in it.
    pub fn export_collections(&mut self, ids: &[i64], file: &Path) -> Result<u32, StoreError> {
        let known = self.collections()?;
        let mut parts = Vec::new();
        for id in ids {
            let collection = known.iter().find(|c| c.id == *id);
            let name = collection.ok_or(StoreError::NotFound)?.name.clone();
            parts.push((name, self.clients(*id)?));
        }
        let mut new = NewIds::new();
        let tx = self.write()?;
        let mut bases = Vec::new();
        for (id, (name, clients)) in ids.iter().zip(parts) {
            let mut base = Base {
                id: collection_id(&tx, *id, &mut new)?,
                name,
                items: Vec::new(),
            };
            items(&tx, &clients, None, &mut new, &mut base.items)?;
            bases.push(base);
        }
        save(file, &bases)?;
        tx.commit()?;
        Ok(bases.iter().map(|b| b.items.len() as u32).sum())
    }

    /// Writes a folder as a database of its own. The folder stays here.
    pub fn export_folder(&mut self, id: ClientId, file: &Path) -> Result<u32, StoreError> {
        let folder = self.client(id)?;
        let clients = self.clients(folder.collection_id)?;
        if !clients.iter().any(|c| c.parent_id == Some(id)) {
            return Err(StoreError::EmptyFolder);
        }
        let mut new = NewIds::new();
        let tx = self.write()?;
        let mut base = Base {
            id: record_id(&tx, id, &mut new)?,
            name: read_client(&tx, id)?.name,
            items: Vec::new(),
        };
        items(&tx, &clients, Some((id, "")), &mut new, &mut base.items)?;
        let count = base.items.len() as u32;
        save(file, &[base])?;
        tx.commit()?;
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_look_as_in_sotis() {
        for (value, text) in [
            (3.0, "3"),
            (-4.5, "-4.5"),
            (55.752_222_2, "55.75222"),
            (0.0, "0"),
            (-0.000_001, "0"),
            (100.0, "100"),
        ] {
            assert_eq!(number(value), text);
        }
    }

    #[test]
    fn the_checksum_is_md5_of_the_header() {
        // `printf 'База0ID:234ewr9057823{-}4972309:0' | md5`
        let expected = md5::compute("База0ID:234ewr9057823{-}4972309:0".as_bytes());
        assert_eq!(signature("База", 0, "ID", "", 0), format!("{expected:x}"));
        assert_eq!(
            format!("{:x}", md5::compute("abc")),
            "900150983cd24fb0d6963f7d28e17f72"
        );
    }

    #[test]
    fn new_ids_have_the_shape_of_sotis_and_differ() {
        let mut ids = NewIds::new();
        let made: std::collections::HashSet<_> = (0..20_000).map(|_| ids.next()).collect();
        assert_eq!(made.len(), 20_000);
        assert!(made.iter().all(|id| id.len() == 16
            && id[..13].bytes().all(|b| b.is_ascii_digit())
            && id[13..].bytes().all(|b| b.is_ascii_uppercase())));
    }
}
