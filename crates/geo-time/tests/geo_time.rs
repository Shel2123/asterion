use std::path::Path;

use geo_time::{Cities, Civil, LocalResolution, Moment, TimeError, Zones, civil_at, jd_of};

fn civil(year: i16, month: i8, day: i8, hour: i8, minute: i8) -> Civil {
    Civil {
        year,
        month,
        day,
        hour,
        minute,
        second: 0,
    }
}

fn cities() -> Cities {
    Cities::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/cities.sqlite")).unwrap()
}

#[test]
fn moscow_afternoon_is_noon_utc() {
    let r = Zones::default()
        .resolve("Europe/Moscow", civil(2020, 3, 20, 15, 0))
        .unwrap();
    assert_eq!(
        r,
        LocalResolution::Unique(Moment {
            jd_ut: 2_458_929.0,
            offset_seconds: 10_800
        })
    );
}

#[test]
fn repeated_hour_offers_both_offsets() {
    let local = civil(2026, 11, 1, 1, 30);
    let r = Zones::default().resolve("America/New_York", local).unwrap();
    let LocalResolution::Repeated { first, second } = r else {
        panic!("{r:?}")
    };
    assert_eq!(
        (first.offset_seconds, second.offset_seconds),
        (-4 * 3600, -5 * 3600)
    );
    assert!((second.jd_ut - first.jd_ut - 1.0 / 24.0).abs() < 1e-9);
    // Both instants show the same clock.
    assert_eq!(civil_at(first).unwrap(), local);
    assert_eq!(civil_at(second).unwrap(), local);
}

#[test]
fn skipped_hour_has_no_instant() {
    let r = Zones::default()
        .resolve("America/New_York", civil(2026, 3, 8, 2, 30))
        .unwrap();
    assert_eq!(
        r,
        LocalResolution::Skipped {
            offset_before: -18_000,
            offset_after: -14_400
        }
    );
}

#[test]
fn recovered_offset_can_cross_midnight() {
    // 31.12.2025 22:30 UTC with +03:00.
    let utc = jd_of(civil(2025, 12, 31, 22, 30), 0).unwrap();
    let local = civil_at(Moment {
        offset_seconds: 10_800,
        ..utc
    })
    .unwrap();
    assert_eq!(local, civil(2026, 1, 1, 1, 30));
}

#[test]
fn history_of_zones_is_known() {
    let zones = Zones::default();
    let hours =
        |zone, c| zones.offset_at(zone, jd_of(c, 0).unwrap().jd_ut).unwrap() as f64 / 3600.0;
    assert_eq!(hours("Europe/Moscow", civil(2012, 1, 1, 0, 0)), 4.0);
    assert_eq!(hours("Europe/Moscow", civil(1985, 7, 1, 0, 0)), 4.0);
    assert_eq!(hours("Europe/London", civil(1925, 12, 1, 0, 0)), 0.0);
    assert_eq!(hours("Europe/London", civil(1950, 7, 18, 6, 0)), 1.0);
    assert_eq!(hours("America/New_York", civil(1944, 11, 17, 14, 0)), -4.0);
}

#[test]
fn zone_comes_from_coordinates() {
    let zones = Zones::default();
    for (lat, lon, name) in [
        (55.752, 37.616, "Europe/Moscow"),
        (53.2, 50.15, "Europe/Samara"),
        (51.5, -0.17, "Europe/London"),
        (10.82, 106.63, "Asia/Ho_Chi_Minh"),
        (-37.82, 144.97, "Australia/Melbourne"),
        (40.22, -74.03, "America/New_York"),
    ] {
        assert_eq!(zones.at(lat, lon).as_deref(), Some(name));
    }
}

#[test]
fn impossible_input_is_rejected() {
    let zones = Zones::default();
    assert_eq!(
        zones.resolve("Mars/Base", civil(2020, 1, 1, 0, 0)),
        Err(TimeError::UnknownZone("Mars/Base".into()))
    );
    assert_eq!(jd_of(civil(2023, 2, 29, 0, 0), 0), Err(TimeError::BadDate));
    assert_eq!(jd_of(civil(1500, 1, 1, 0, 0), 0), Err(TimeError::TooEarly));
    assert_eq!(
        jd_of(civil(2020, 1, 1, 0, 0), 100_000),
        Err(TimeError::BadOffset)
    );
    assert_eq!(
        zones.offset_at("Europe/Moscow", f64::NAN),
        Err(TimeError::BadDate)
    );
}

#[test]
fn city_search_understands_russian_latin_and_old_names() {
    let cities = cities();
    let first = |q: &str| {
        cities
            .search(q, 5)
            .unwrap()
            .into_iter()
            .next()
            .map(|c| c.name)
    };
    for query in ["Москва", "моск", "MOSCOW", " москва "] {
        assert_eq!(first(query).as_deref(), Some("Москва"), "{query}");
    }
    assert_eq!(first("Ленинград").as_deref(), Some("Санкт-Петербург"));
    assert_eq!(first("Орел"), first("Орёл"));
    assert_eq!(first("ростов-на-д"), first("ростов на дону"));
    assert_eq!(first("Sao Paulo"), first("São Paulo"));
    assert!(cities.search("   ", 5).unwrap().is_empty());
    assert!(cities.search("%", 5).unwrap().is_empty());
    let moscow = &cities.search("Москва", 1).unwrap()[0];
    assert!((moscow.latitude - 55.75).abs() < 0.01 && (moscow.longitude - 37.62).abs() < 0.01);
}

#[test]
fn time_moves_by_the_clock_and_by_the_calendar() {
    use geo_time::TimeUnit::*;
    let zones = Zones::default();
    let at = |year, month, day, hour, minute| Civil {
        year,
        month,
        day,
        hour,
        minute,
        second: 0,
    };
    let new_york = Some("America/New_York");
    let (summer, winter) = (-4 * 3600, -5 * 3600);
    // The night of 1 November 2026 has the hour from 1 to 2 twice.
    let first = zones.shift(at(2026, 11, 1, 0, 30), summer, new_york, Hour, 1);
    assert_eq!(first.unwrap(), (at(2026, 11, 1, 1, 30), summer));
    let second = zones.shift(at(2026, 11, 1, 1, 30), summer, new_york, Hour, 1);
    assert_eq!(second.unwrap(), (at(2026, 11, 1, 1, 30), winter));
    // A day keeps the clock reading; 2:30 on 8 March does not exist.
    let day = zones.shift(at(2026, 10, 31, 12, 0), summer, new_york, Day, 1);
    assert_eq!(day.unwrap(), (at(2026, 11, 1, 12, 0), winter));
    let skipped = zones.shift(at(2026, 3, 7, 2, 30), winter, new_york, Day, 1);
    assert_eq!(skipped.unwrap(), (at(2026, 3, 8, 3, 30), summer));
    let month = zones.shift(at(2026, 1, 31, 12, 0), 10_800, None, Month, 1);
    assert_eq!(month.unwrap(), (at(2026, 2, 28, 12, 0), 10_800));
    let year = zones.shift(at(2024, 2, 29, 12, 0), 10_800, None, Year, -1);
    assert_eq!(year.unwrap(), (at(2023, 2, 28, 12, 0), 10_800));
}
