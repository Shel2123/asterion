//! Fills a folder with fictional records of every kind, to look at the app without personal data.
//! cargo run -p asterion-ffi --example demo -- <folder>

use std::path::PathBuf;

use asterion_ffi::Engine;
use geo_time::{Civil, LocalResolution};
use rusqlite::{Connection, params};
use storage::{ClientDraft, Place, Sex, TimeChoice};

fn add(engine: &Engine, folder: Option<i64>, name: &str, city: &str, local: [i16; 6]) {
    let [year, month, day, hour, minute, second] = local;
    let small = |x: i16| i8::try_from(x).expect("small number");
    let local = Civil {
        year,
        month: small(month),
        day: small(day),
        hour: small(hour),
        minute: small(minute),
        second: small(second),
    };
    let city = engine
        .search_cities(city.into(), 1)
        .expect("cities")
        .remove(0);
    let zone = engine.zone_at(city.latitude, city.longitude).expect("zone");
    let LocalResolution::Unique(moment) = engine.resolve_local(zone.clone(), local).expect("time")
    else {
        panic!("choose another time")
    };
    let draft = ClientDraft {
        name: name.into(),
        sex: Sex::Unspecified,
        comment: String::new(),
        time: TimeChoice {
            local,
            zone: Some(zone),
            offset_seconds: moment.offset_seconds,
        },
        place: Place {
            name: city.name,
            latitude: city.latitude,
            longitude: city.longitude,
        },
        settings: engine.default_settings().expect("settings"),
    };
    engine.add_client(1, folder, draft).expect("record");
}

fn sotis_file(file: &PathBuf, conflict_shift: f64) {
    let _ = std::fs::remove_file(file);
    let db = Connection::open(file).expect("file");
    db.execute_batch(
        "CREATE TABLE baser(ids TEXT PRIMARY KEY, uid INTEGER, name TEXT);
         CREATE TABLE base(base_ids TEXT, ids TEXT PRIMARY KEY, prnts TEXT, name TEXT, sex INTEGER,
            jd REAL, gmt REAL, city TEXT, lat REAL, lon REAL, comm TEXT);
         INSERT INTO baser VALUES ('DEMO', 0, 'Демо из Sotis');",
    )
    .expect("schema");
    for (ids, name, jd, hours) in [
        ("1", "Вымышленный Верный", 2_458_929.0, 3.0),
        ("2", "Вымышленный Потерянный", 2_459_000.25, 0.0),
        ("3", "Вымышленный Потерянный 2", 2_459_100.4, 0.0),
        ("4", "Вымышленный Непроверенный", 2_459_200.9, 0.0),
        (
            "5",
            "Вымышленный Спорный",
            2_459_300.5 + conflict_shift,
            0.0,
        ),
    ] {
        db.execute(
            "INSERT INTO base VALUES ('DEMO', ?1, '', ?2, 1, ?3, ?4, 'Москва', 55.7522, 37.6156, '')",
            params![ids, name, jd, hours / 24.0],
        )
        .expect("row");
    }
}

/// The encoding of text files made by Sotis; enough for these names.
fn cp1251(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| match c {
            'А'..='я' => (c as u32 - 'А' as u32 + 0xC0) as u8,
            c => u8::try_from(c).expect("ASCII"),
        })
        .collect()
}

fn main() {
    let folder = PathBuf::from(std::env::args().nth(1).expect("folder"));
    let source = folder.join("bank");
    std::fs::create_dir_all(&source).expect("folder");
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data");
    let path = |p: PathBuf| p.to_string_lossy().into_owned();
    let engine = Engine::new(data.into(), path(folder.join("asterion.sqlite"))).expect("engine");

    let events = engine
        .add_folder(1, None, "События".into())
        .expect("folder");
    add(
        &engine,
        None,
        "Снимок экрана Sotis",
        "Москва",
        [2026, 12, 25, 6, 54, 28],
    );
    add(
        &engine,
        Some(events),
        "Первый полёт человека",
        "Байконур",
        [1961, 4, 12, 11, 7, 0],
    );
    add(
        &engine,
        Some(events),
        "Полярный пример",
        "Мурманск",
        [2020, 6, 21, 12, 0, 0],
    );

    // The app starts with these charts open.
    let open: Vec<_> = engine
        .clients(1)
        .expect("records")
        .iter()
        .filter(|c| !c.is_folder)
        .map(|c| format!(r#"{{"clientID":{}}}"#, c.id))
        .collect();
    std::fs::write(
        folder.join("Открытые карты.json"),
        format!(r#"{{"entries":[{}],"active":0}}"#, open.join(",")),
    )
    .expect("open charts");

    sotis_file(&source.join("Sotis.db"), 0.0);
    sotis_file(&source.join("Sotis_old.backup"), -0.125);
    std::fs::write(
        source.join("Example.txt"),
        cp1251(
            "Вымышленный Потерянный; 30.05.2020; 21:00; +3; x\n\
         Вымышленный Потерянный 2; 08.09.2020; 00:36; +3; x\n",
        ),
    )
    .expect("list");
    println!(
        "{:?}",
        engine
            .import_sotis(path(source.join("Sotis.db")))
            .expect("import")
    );
}
