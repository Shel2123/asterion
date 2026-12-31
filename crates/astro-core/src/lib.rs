//! Chart calculation. No UI, no files of its own, no database.

mod angle;
mod aspects;
mod chartset;
mod criteria;
mod crosses;
mod dignity;
mod directions;
mod eclipses;
mod ephemeris;
mod events;
mod horary;
mod kinds;
mod moments;
mod points;
mod progressions;
mod returns;
mod schemes;
mod settings;
mod special;
mod stations;

pub use angle::{norm360, separation};
pub use aspects::{Aspect, Motion, PairMember, pair_orbs, test_aspect};
pub use chartset::{
    ChartId, ChartOutcome, ChartProblem, ChartSpec, LinkError, SetError, Side, aspects_between,
    calculate_set, check_links, cusp_aspects_between, dependents, possible_bases, returns_of,
};
pub use criteria::Condition;
pub use crosses::{Crosses, SignCount, crosses};
pub use dignity::{Dignities, Dignity, dignities};
pub use directions::DirectionWay;
pub use eclipses::{Eclipse, EclipseKind, eclipses};
pub use ephemeris::{Ephemeris, EphemerisError};
pub use events::{EventKind, SignEvent, sign_events};
pub use horary::{HoraryAnalysis, HoraryLine, horary_analysis};
pub use kinds::{ChartKind, KindError, OrbSet, Period};
pub use points::{FixedStar, Part, PartKind, is_day, parts_from_cusp};
pub use progressions::ProgressionWay;
pub use returns::{ReturnMoment, returns_near};
pub use settings::{
    AspectOrbs, HouseSystem, LilithKind, NodeKind, ORB_SLOTS, OrbRule, OrbScheme, Settings, Zodiac,
};
pub use special::{BaresmaWay, ThematicTarget};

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
    /// The White Moon. It is not among the usual objects.
    Selena,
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
    /// 1..=12, or 0 in a chart without houses.
    pub house: u8,
    /// Reflection across the 0° Cancer – 0° Capricorn axis. For the planets it is taken from the
    /// centre of the Earth whatever the settings are, as in Sotis.
    pub antiscion: f64,
    /// Within 3′ of the place where the planet turns.
    pub stationary: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Houses {
    /// A baresma has no houses. Its cusps only stand at the beginnings of the signs, so that the
    /// wheel has a place to start from, and nothing is counted from them.
    pub exist: bool,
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

    /// The houses of a chart of antiscia follow each other against the signs.
    fn are_mirrored(&self) -> bool {
        let next = self.cusps.iter().cycle().skip(1);
        let around: f64 = self
            .cusps
            .iter()
            .zip(next)
            .map(|(a, b)| norm360(b - a))
            .sum();
        around > 540.0
    }

    fn house_of(&self, longitude: f64) -> u8 {
        if !self.exist {
            return 0;
        }
        let sign = if self.are_mirrored() { -1.0 } else { 1.0 };
        for i in 0..12 {
            let start = self.cusps[i];
            let width = norm360(sign * (self.cusps[(i + 1) % 12] - start));
            if norm360(sign * (longitude - start)) < width {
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
    /// Objects that are shown only when they are asked for. They take part in nothing until then.
    pub extra: Vec<Position>,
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

    /// The usual objects and the extra ones.
    fn movers(&mut self) -> impl Iterator<Item = &mut Position> {
        self.positions.iter_mut().chain(&mut self.extra)
    }

    /// Puts the extra objects that are asked for among the usual ones, with their aspects.
    pub fn show_extra(&mut self, is_asked: impl Fn(Body) -> bool) {
        let (asked, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.extra)
            .into_iter()
            .partition(|p| is_asked(p.body));
        self.extra = rest;
        if !asked.is_empty() {
            self.positions.extend(asked);
            self.refresh_aspects();
        }
    }

    /// Counts again everything that follows from the positions and the cusps.
    fn refresh(&mut self) {
        let sun = self.position(Body::Sun).map_or(0.0, |p| p.longitude);
        if self.houses.exist {
            let sign = if self.houses.are_mirrored() {
                -1.0
            } else {
                1.0
            };
            self.is_day = is_day(sign * self.houses.ascendant, sign * sun);
        }
        let houses = self.houses.clone();
        for p in self.movers() {
            p.house = houses.house_of(p.longitude);
        }
        self.dignities = dignity::table(&self.positions, self.is_day);
        self.parts = points::parts(&self.positions, &self.houses, self.is_day);
        self.refresh_aspects();
    }

    fn refresh_aspects(&mut self) {
        self.aspects = aspects::find(&self.positions, &self.houses, &self.settings);
    }

    /// Puts the wheel of Fortune where the ascendant wants it.
    fn move_fortune(&mut self) {
        let longitude = fortune(self.houses.ascendant, &self.positions).0;
        for p in self
            .positions
            .iter_mut()
            .filter(|p| p.body == Body::Fortune)
        {
            p.longitude = longitude;
            p.antiscion = norm360(180.0 - longitude);
        }
    }

    /// Sets what depends only on the date of the chart.
    fn restamp(&mut self, ephemeris: &Ephemeris) -> Result<(), EphemerisError> {
        let stamp = ephemeris.stamp(self.input, &self.settings)?;
        self.stars = points::stars(self.input.jd_ut, stamp.ayanamsa);
        self.delta_t_seconds = stamp.delta_t_seconds;
        self.ephemeris_version = stamp.version;
        Ok(())
    }
}

/// Longitude and speed of the wheel of Fortune. The Sun and the Moon come first in the list.
fn fortune(ascendant: f64, positions: &[Position]) -> (f64, f64) {
    let (sun, moon) = (positions[0], positions[1]);
    let sign = if is_day(ascendant, sun.longitude) {
        1.0
    } else {
        -1.0
    };
    (
        norm360(ascendant + sign * (moon.longitude - sun.longitude)),
        aspects::CUSP_SPEED + sign * (moon.speed - sun.speed),
    )
}

/// Calculates every table of a natal chart.
pub fn calculate(
    ephemeris: &Ephemeris,
    input: ChartInput,
    settings: &Settings,
) -> Result<Chart, EphemerisError> {
    let raw = ephemeris.raw(input, settings)?;
    let asc = raw.houses.ascendant;
    let day = is_day(asc, raw.bodies[0].longitude);

    let mut positions = raw.bodies;
    let (longitude, speed) = fortune(asc, &positions);
    positions.push(Position {
        body: Body::Fortune,
        longitude,
        latitude: 0.0,
        speed,
        house: 0,
        antiscion: 0.0,
        stationary: false,
    });
    let mut extra = vec![points::selena(
        input.jd_ut + raw.stamp.delta_t_seconds / 86400.0,
        raw.stamp.ayanamsa,
    )];
    for p in positions.iter_mut().chain(&mut extra) {
        p.house = raw.houses.house_of(p.longitude);
        p.antiscion = norm360(180.0 - p.longitude);
    }
    stations::complete(ephemeris, input, settings, &mut positions)?;

    Ok(Chart {
        aspects: aspects::find(&positions, &raw.houses, settings),
        dignities: dignity::table(&positions, day),
        parts: points::parts(&positions, &raw.houses, day),
        stars: points::stars(input.jd_ut, raw.stamp.ayanamsa),
        input,
        settings: settings.clone(),
        houses: raw.houses,
        is_day: day,
        positions,
        extra,
        delta_t_seconds: raw.stamp.delta_t_seconds,
        ephemeris_version: raw.stamp.version,
    })
}
