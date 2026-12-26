//! Chart calculation. No UI, no files of its own, no database.

mod angle;
mod aspects;
mod criteria;
mod dignity;
mod ephemeris;
mod events;
mod horary;
mod points;
mod settings;
mod stations;

pub use angle::{norm360, separation};
pub use aspects::{Aspect, Motion, PairMember, pair_orbs, test_aspect};
pub use criteria::Condition;
pub use dignity::{Dignities, Dignity, dignities};
pub use ephemeris::{Ephemeris, EphemerisError};
pub use events::{EventKind, SignEvent, sign_events};
pub use horary::{HoraryAnalysis, HoraryLine, horary_analysis};
pub use points::{FixedStar, Part, PartKind, is_day, parts_from_cusp};
pub use settings::{
    AspectOrbs, HouseSystem, LilithKind, NodeKind, ORB_SLOTS, OrbRule, OrbScheme, Settings, Zodiac,
};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Body {
    Sun,
    Moon,
    Mercury,
    Venus,
    Mars,
    Jupiter,
    Saturn,
    Uranus,
    Neptune,
    Pluto,
    NorthNode,
    SouthNode,
    Lilith,
    Fortune,
}

impl Body {
    /// The seven classical planets, in the order of the dignity tables.
    pub const CLASSICAL: [Body; 7] = [
        Body::Sun,
        Body::Moon,
        Body::Mercury,
        Body::Venus,
        Body::Mars,
        Body::Jupiter,
        Body::Saturn,
    ];
}

/// The moment and place of a chart. Longitudes east and latitudes north are positive.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ChartInput {
    pub jd_ut: f64,
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Position {
    pub body: Body,
    /// Ecliptic longitude in degrees, 0..360.
    pub longitude: f64,
    pub latitude: f64,
    /// Degrees per day; negative means retrograde.
    pub speed: f64,
    /// 1..=12.
    pub house: u8,
    /// Reflection across the 0° Cancer – 0° Capricorn axis. For the planets it is taken from the
    /// centre of the Earth whatever the settings are, as in Sotis.
    pub antiscion: f64,
    /// Within 3′ of the place where the planet turns.
    pub stationary: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Houses {
    pub requested: HouseSystem,
    /// Differs from `requested` when that system is undefined at this latitude.
    pub used: HouseSystem,
    pub cusps: [f64; 12],
    pub ascendant: f64,
    pub midheaven: f64,
}

impl Houses {
    pub fn is_fallback(&self) -> bool {
        self.requested != self.used
    }

    fn house_of(&self, longitude: f64) -> u8 {
        for i in 0..12 {
            let start = self.cusps[i];
            let width = norm360(self.cusps[(i + 1) % 12] - start);
            if norm360(longitude - start) < width {
                return i as u8 + 1;
            }
        }
        1
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chart {
    pub input: ChartInput,
    pub settings: Settings,
    pub positions: Vec<Position>,
    pub houses: Houses,
    pub is_day: bool,
    pub aspects: Vec<Aspect>,
    pub dignities: Vec<Dignities>,
    pub parts: Vec<Part>,
    pub stars: Vec<FixedStar>,
    pub delta_t_seconds: f64,
    pub ephemeris_version: String,
}

impl Chart {
    pub fn position(&self, body: Body) -> Option<&Position> {
        self.positions.iter().find(|p| p.body == body)
    }
}

/// Calculates every table of a natal chart.
pub fn calculate(
    ephemeris: &Ephemeris,
    input: ChartInput,
    settings: &Settings,
) -> Result<Chart, EphemerisError> {
    let raw = ephemeris.raw(input, settings)?;
    let sun = raw.bodies[0].longitude;
    let moon = raw.bodies[1].longitude;
    let asc = raw.houses.ascendant;
    let day = is_day(asc, sun);

    let mut positions = raw.bodies;
    let fortune_sign = if day { 1.0 } else { -1.0 };
    positions.push(Position {
        body: Body::Fortune,
        longitude: norm360(asc + fortune_sign * (moon - sun)),
        latitude: 0.0,
        speed: aspects::CUSP_SPEED + fortune_sign * (positions[1].speed - positions[0].speed),
        house: 0,
        antiscion: 0.0,
        stationary: false,
    });
    for p in &mut positions {
        p.house = raw.houses.house_of(p.longitude);
        p.antiscion = norm360(180.0 - p.longitude);
    }
    stations::complete(ephemeris, input, settings, &mut positions)?;

    Ok(Chart {
        aspects: aspects::find(&positions, &raw.houses.cusps, settings),
        dignities: dignity::table(&positions, day),
        parts: points::parts(&positions, &raw.houses.cusps, day),
        stars: points::stars(input.jd_ut, raw.ayanamsa),
        input,
        settings: settings.clone(),
        houses: raw.houses,
        is_day: day,
        positions,
        delta_t_seconds: raw.delta_t_seconds,
        ephemeris_version: raw.version,
    })
}
