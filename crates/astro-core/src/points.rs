use serde::{Deserialize, Serialize};

use crate::{Body, Chart, Houses, Position, norm360};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PartKind {
    Fortune,
    Marriage,
    Divorce,
    Dismissal,
    Surgery,
    Vocation,
    Fame,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub kind: PartKind,
    pub longitude: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FixedStar {
    pub name: String,
    pub longitude: f64,
}

/// Day means that the Sun is above the horizon, with two extra degrees at both ends, as in Sotis.
pub fn is_day(ascendant: f64, sun: f64) -> bool {
    let from_descendant = norm360(sun - (ascendant + 178.0));
    from_descendant > 0.0 && from_descendant < 184.0
}

/// Parts counted from another cusp instead of the ascendant, 1..=12. The descendant and the tenth
/// cusp move along with it; day and night do not.
pub fn parts_from_cusp(chart: &Chart, first_cusp: u8) -> Vec<Part> {
    let mut houses = chart.houses.clone();
    houses
        .cusps
        .rotate_left(usize::from(first_cusp.clamp(1, 12)) - 1);
    parts(&chart.positions, &houses, chart.is_day)
}

const J2000: f64 = 2_451_545.0;

/// The place of the White Moon at J2000 and its period in days, as in Sotis.
const SELENA_AT_J2000: f64 = 242.0 + 13.0 / 60.0 + 14.0 / 3600.0;
const SELENA_PERIOD: f64 = 2556.409663;

/// The mean White Moon. It goes evenly along the ecliptic.
pub(crate) fn selena(jd_tt: f64, ayanamsa: f64) -> Position {
    let speed = 360.0 / SELENA_PERIOD;
    // Sotis takes the place for the minute before the epoch.
    let days = jd_tt - J2000 - 1.0 / 1440.0;
    Position {
        body: Body::Selena,
        longitude: norm360(SELENA_AT_J2000 + speed * days - ayanamsa),
        latitude: 0.0,
        speed,
        house: 0,
        antiscion: 0.0,
        stationary: false,
    }
}

pub(crate) fn parts(positions: &[Position], houses: &Houses, day: bool) -> Vec<Part> {
    if !houses.exist {
        return Vec::new();
    }
    let cusps = &houses.cusps;
    let lon = |body| {
        positions
            .iter()
            .find(|p| p.body == body)
            .map_or(0.0, |p| p.longitude)
    };
    let [sun, moon, _, venus, mars, jupiter, saturn] = Body::CLASSICAL.map(lon);
    let (asc, desc, tenth) = (cusps[0], cusps[6], cusps[9]);
    let by_day = if day { 1.0 } else { -1.0 };
    [
        (PartKind::Fortune, asc + moon - sun),
        (PartKind::Marriage, asc + desc - venus),
        (PartKind::Divorce, asc + desc - mars),
        (PartKind::Dismissal, saturn + jupiter - sun),
        (PartKind::Surgery, asc + by_day * (saturn - mars)),
        (PartKind::Vocation, tenth + moon - sun),
        (PartKind::Fame, asc + by_day * (jupiter - sun)),
    ]
    .map(|(kind, longitude)| Part {
        kind,
        longitude: norm360(longitude),
    })
    .into()
}

/// J2000 longitudes used by Sotis.
const STARS: [(&str, f64); 7] = [
    ("Алголь", 56.16366),
    ("Альциона", 59.9882),
    ("Альдебаран", 69.78513),
    ("Регул", 149.82522),
    ("Виндемиатрикс", 189.936),
    ("Спика", 203.83721),
    ("Антарес", 249.75819),
];
const STAR_DEGREES_PER_DAY: f64 = 3.802_651_744_209_432e-5;

pub(crate) fn stars(jd_ut: f64, ayanamsa: f64) -> Vec<FixedStar> {
    let shift = (jd_ut - J2000) * STAR_DEGREES_PER_DAY - ayanamsa;
    STARS
        .map(|(name, j2000)| FixedStar {
            name: name.into(),
            longitude: norm360(j2000 + shift),
        })
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_has_two_extra_degrees_at_both_horizons() {
        for asc in [0.0, 10.0, 179.0, 200.0, 359.0] {
            assert!(
                is_day(asc, asc + 1.9),
                "just below the ascendant, asc {asc}"
            );
            assert!(!is_day(asc, asc + 2.1));
            assert!(
                is_day(asc, asc + 178.1),
                "just below the descendant, asc {asc}"
            );
            assert!(!is_day(asc, asc + 177.9));
            assert!(is_day(asc, asc + 270.0));
            assert!(!is_day(asc, asc + 90.0));
        }
    }
}
