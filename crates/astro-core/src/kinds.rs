//! Kinds of charts and the calculation of one derived chart from its base charts.

use serde::{Deserialize, Serialize};

use crate::angle::difference;
use crate::directions::{adopt, profection, special as special_direction, turn};
use crate::eclipses::last_eclipse;
use crate::ephemeris::Session;
use crate::moments::{mini_solar, node_near, phase_before};
use crate::progressions::{between_days, by_arc, fixed};
use crate::special::{baresma, draconic, thematic};
use crate::{
    BaresmaWay, Body, Chart, ChartInput, DirectionWay, Ephemeris, EphemerisError, Houses,
    OrbScheme, Position, ProgressionWay, Settings, ThematicTarget, calculate, norm360, returns,
};

pub(crate) const TROPICAL_YEAR: f64 = 365.2422;

/// A span of time that a progression or a direction counts in. The lengths are those of Sotis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Period {
    TropicalYear,
    SiderealYear,
    AnomalisticYear,
    DraconicYear,
    LunarYear,
    TropicalMonth,
    SiderealMonth,
    AnomalisticMonth,
    DraconicMonth,
    SynodicMonth,
    Day,
    SiderealDay,
    Hour,
    /// From one true noon to the next.
    TrueDay,
}

impl Period {
    pub fn days(self) -> f64 {
        match self {
            Self::TropicalYear => TROPICAL_YEAR,
            Self::SiderealYear => 365.256_359_9,
            Self::AnomalisticYear => 365.259_636,
            Self::DraconicYear => 346.620_047,
            Self::LunarYear => 354.367_058_4,
            Self::TropicalMonth => 27.321_581_7,
            Self::SiderealMonth => 27.321_661,
            Self::AnomalisticMonth => 27.554_551,
            Self::DraconicMonth => 27.212_22,
            Self::SynodicMonth => 29.530_588,
            Self::Day | Self::TrueDay => 1.0,
            Self::SiderealDay => 0.997_269_566_435_185_2,
            Self::Hour => 1.0 / 24.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum ChartKind {
    Natal,
    Transit,
    /// As far before the base chart as the event is after it.
    ReverseTransit,
    /// The planet is where it was in the base chart. `skip` is 0 for the last return before the
    /// event, 1 for the next one, -1 for the one before.
    Return {
        planet: Body,
        skip: i32,
    },
    /// A day for a tropical year; the houses move evenly between whole days.
    Rudhyar,
    /// `amount` of `unit` after birth stand for `life_amount` of `life_unit`.
    Progression {
        amount: f64,
        unit: Period,
        life_amount: f64,
        life_unit: Period,
    },
    /// A progression with a rule of its own.
    FixedProgression {
        way: ProgressionWay,
    },
    /// The midheaven goes by so many degrees for `life_amount` of `life_unit`, and the chart is of
    /// the moment when it gets there.
    ArcProgression {
        degrees: f64,
        life_amount: f64,
        life_unit: Period,
    },
    /// The whole base chart turns by so many degrees for a period.
    Direction {
        degrees: f64,
        period: Period,
    },
    /// The whole base chart turns by the arc a planet has passed: up to the event itself, or up to
    /// as many days after birth as years have passed.
    ArcDirection {
        planet: Body,
        day_for_year: bool,
    },
    /// A direction with a rule of its own.
    FixedDirection {
        way: DirectionWay,
    },
    /// The planets turn by so many degrees for a period, and so does the midheaven.
    Profection {
        degrees: f64,
        period: Period,
    },
    /// The Moon is as far from the Sun as in the base chart, for the last time before the event.
    PhaseLunar,
    /// The Sun is a whole number of signs away from its place, nearest to the event.
    MiniSolar,
    /// The lunar node is where it was, so many times 18.5 years after the base chart. The chart is
    /// of the place of the base chart.
    NodeReturn {
        number: u8,
    },
    /// The previous return of the node, before the base chart.
    PrenatalMirror,
    /// Longitudes counted from the north node.
    Draconic,
    Baresma {
        way: BaresmaWay,
    },
    /// The first moment after the event when the target stands on a cusp, 1..=12.
    Thematic {
        target: ThematicTarget,
        cusp: u8,
    },
    /// The last eclipse before the event.
    Eclipse,
    Composite,
    Average,
}

/// The families of charts that have orbs of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrbSet {
    Natal,
    Transit,
    Progression,
    Direction,
    Return,
    Composite,
    /// Between two natal charts.
    Synastry,
}

impl OrbSet {
    pub fn scheme(self) -> OrbScheme {
        match self {
            Self::Natal => OrbScheme::natal_maa(),
            Self::Transit => OrbScheme::transit_maa(),
            Self::Progression => OrbScheme::progression_maa(),
            Self::Direction => OrbScheme::direction_maa(),
            Self::Return => OrbScheme::returns_maa(),
            Self::Composite | Self::Synastry => OrbScheme::synastry_maa(),
        }
    }
}

impl ChartKind {
    /// How many base charts the kind needs, from and to.
    pub fn base_count(self) -> (u32, u32) {
        match self {
            Self::Natal
            | Self::Draconic
            | Self::Baresma { .. }
            | Self::Thematic { .. }
            | Self::Eclipse => (0, 0),
            Self::Composite | Self::Average => (2, u32::MAX),
            _ => (1, 1),
        }
    }

    pub fn orb_set(self) -> OrbSet {
        match self {
            // The average chart is an ordinary one, only its moment is counted.
            Self::Natal
            | Self::Average
            | Self::Draconic
            | Self::Baresma { .. }
            | Self::Thematic { .. }
            | Self::PrenatalMirror => OrbSet::Natal,
            Self::Transit
            | Self::Eclipse
            | Self::FixedDirection {
                way: DirectionWay::Antiscia | DirectionWay::Contrantiscia,
            } => OrbSet::Transit,
            Self::Return { .. } | Self::PhaseLunar | Self::MiniSolar | Self::NodeReturn { .. } => {
                OrbSet::Return
            }
            // Sotis counts the reverse transit among the progressions.
            Self::ReverseTransit
            | Self::Rudhyar
            | Self::Progression { .. }
            | Self::FixedProgression { .. }
            | Self::ArcProgression { .. } => OrbSet::Progression,
            Self::Direction { .. }
            | Self::ArcDirection { .. }
            | Self::FixedDirection { .. }
            | Self::Profection { .. } => OrbSet::Direction,
            Self::Composite => OrbSet::Composite,
        }
    }

    /// Orbs inside the chart. The Sun, Moon and planets of a return are natal ones for Sotis.
    pub fn inner_orbs(self) -> OrbScheme {
        match self.orb_set() {
            OrbSet::Return => OrbSet::Natal.scheme(),
            own => own.scheme(),
        }
    }

    /// Orbs towards other charts.
    pub fn cross_orbs(self) -> OrbScheme {
        match self.orb_set() {
            OrbSet::Natal => OrbSet::Synastry.scheme(),
            own => own.scheme(),
        }
    }

    /// Whether the chart belongs to a moment of a life, so against another chart only it moves.
    pub(crate) fn moves_alone(self) -> bool {
        !matches!(self.orb_set(), OrbSet::Natal | OrbSet::Composite)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum KindError {
    #[error(transparent)]
    Ephemeris(#[from] EphemerisError),
    /// `next` is the first return after the event, if there is one within reach.
    #[error("no return of {planet:?}")]
    NoReturn { planet: Body, next: Option<f64> },
    #[error("the moment that the chart needs was not found")]
    NoMoment,
    #[error("the numbers of the progression or direction are not usable")]
    BadNumbers,
}

/// A calculated chart that others start from.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Base<'a> {
    /// What the user entered. The moment of the chart itself may differ, as in a return.
    pub event: ChartInput,
    pub chart: &'a Chart,
}

impl Base<'_> {
    pub fn moment(&self) -> f64 {
        self.chart.input.jd_ut
    }
}

pub(crate) struct Request<'a> {
    pub kind: ChartKind,
    pub event: ChartInput,
    pub converse: bool,
    pub settings: &'a Settings,
}

/// `bases` holds as many charts as the kind needs; the caller has checked it.
pub(crate) fn derive(
    ephemeris: &Ephemeris,
    request: &Request,
    bases: &[Base],
) -> Result<Chart, KindError> {
    let &Request {
        kind,
        event,
        converse,
        settings,
    } = request;
    let at = |jd_ut| calculate(ephemeris, ChartInput { jd_ut, ..event }, settings);
    let sign = if converse { -1.0 } else { 1.0 };
    let turned = |base: &Base, arc: f64, rate: f64| turn(ephemeris, request, base, arc, rate);
    match kind {
        // The caller has put the mean of the base charts into the event of the average one.
        ChartKind::Natal | ChartKind::Transit | ChartKind::Average => Ok(at(event.jd_ut)?),
        ChartKind::ReverseTransit => Ok(at(2.0 * bases[0].moment() - event.jd_ut)?),
        ChartKind::Return { planet, skip } => {
            let jd = returns::choose(ephemeris, planet, skip, bases[0].event, event, settings)?;
            Ok(at(jd)?)
        }
        ChartKind::Rudhyar => rudhyar(ephemeris, request, &bases[0]),
        ChartKind::Progression {
            amount,
            unit,
            life_amount,
            life_unit,
        } => {
            let start = bases[0].moment();
            let passed = event.jd_ut - start;
            let mut life = passed;
            if life_unit == Period::TrueDay {
                life += true_day_correction(start, event.jd_ut);
            }
            let ratio = amount * unit.days() / (life_amount * life_unit.days());
            if !ratio.is_finite() || ratio <= 0.0 {
                return Err(KindError::BadNumbers);
            }
            let arc = sign * life * ratio;
            let mut jd = start + arc;
            if unit == Period::TrueDay {
                jd += true_day_correction(start, jd);
            }
            let mut chart = at(jd)?;
            // The planets of the progression are as much slower as its time is.
            slow_down(
                &mut chart,
                if arc == 0.0 {
                    ratio
                } else {
                    (arc / passed).abs()
                },
            );
            chart.refresh_aspects();
            Ok(chart)
        }
        ChartKind::FixedProgression {
            way: ProgressionWay::Goloushkin,
        } => {
            let kind = ChartKind::Progression {
                amount: 1.0,
                unit: Period::TrueDay,
                life_amount: 1.0,
                life_unit: Period::TropicalYear,
            };
            derive(ephemeris, &Request { kind, ..*request }, bases)
        }
        ChartKind::FixedProgression { way } => fixed(ephemeris, request, &bases[0], way),
        ChartKind::ArcProgression {
            degrees,
            life_amount,
            life_unit,
        } => by_arc(
            ephemeris,
            request,
            &bases[0],
            degrees,
            life_amount * life_unit.days(),
        ),
        ChartKind::FixedDirection { way } => special_direction(ephemeris, request, &bases[0], way),
        ChartKind::Profection { degrees, period } => {
            let rate = direction_rate(degrees, period)?;
            profection(ephemeris, request, &bases[0], rate)
        }
        ChartKind::PhaseLunar | ChartKind::MiniSolar => {
            Ok(at(fixed_return(ephemeris, request, &bases[0])?)?)
        }
        ChartKind::NodeReturn { number } => {
            node_chart(ephemeris, request, &bases[0], f64::from(number))
        }
        ChartKind::PrenatalMirror => node_chart(ephemeris, request, &bases[0], -1.0),
        ChartKind::Draconic => Ok(draconic(at(event.jd_ut)?)),
        ChartKind::Baresma { way } => Ok(baresma(at(event.jd_ut)?, way)),
        ChartKind::Thematic { target, cusp } => {
            Ok(at(thematic(ephemeris, request, target, cusp)?)?)
        }
        ChartKind::Eclipse => Ok(at(last_eclipse(ephemeris, event, settings)?)?),
        ChartKind::Direction { degrees, period } => {
            let rate = direction_rate(degrees, period)?;
            // Sotis counts from the entered moment here, even when the base is a return.
            let arc = sign * (event.jd_ut - bases[0].event.jd_ut) * rate;
            turned(&bases[0], arc, rate)
        }
        ChartKind::ArcDirection {
            planet,
            day_for_year,
        } => {
            let (arc, rate) = planet_arc(ephemeris, request, &bases[0], planet, day_for_year)?;
            turned(&bases[0], arc, rate)
        }
        ChartKind::Composite => composite(ephemeris, request, bases),
    }
}

/// Degrees for a day. Sotis has no directions by the hour or the true day.
fn direction_rate(degrees: f64, period: Period) -> Result<f64, KindError> {
    if !degrees.is_finite() || matches!(period, Period::Hour | Period::TrueDay) {
        return Err(KindError::BadNumbers);
    }
    Ok(degrees / period.days())
}

/// The moment of a return that has no planet to choose.
fn fixed_return(ephemeris: &Ephemeris, request: &Request, base: &Base) -> Result<f64, KindError> {
    let place = |body| {
        let found = base.chart.position(body).ok_or(KindError::BadNumbers);
        found.map(|p| p.longitude)
    };
    let sun = place(Body::Sun)?;
    let event = request.event.jd_ut;
    let session = ephemeris.session(request.event, request.settings)?;
    if request.kind == ChartKind::MiniSolar {
        mini_solar(&session, event, sun)
    } else {
        phase_before(&session, event, norm360(place(Body::Moon)? - sun))
    }
}

/// Sotis looks for the returns of the node around these many days.
const NODE_DAYS: f64 = 6756.9807;

/// The chart of the return of the node nearest to so many periods after the birth, at its place.
fn node_chart(
    ephemeris: &Ephemeris,
    request: &Request,
    base: &Base,
    periods: f64,
) -> Result<Chart, KindError> {
    let node = base.chart.position(Body::NorthNode);
    let node = node.ok_or(KindError::BadNumbers)?.longitude;
    let home = base.event;
    let jd_ut = {
        let session = ephemeris.session(home, request.settings)?;
        node_near(&session, home.jd_ut + periods * NODE_DAYS, node)?
    };
    let input = ChartInput { jd_ut, ..home };
    Ok(calculate(ephemeris, input, request.settings)?)
}

/// The middle of several moments and places.
pub(crate) fn mean_input(inputs: &[ChartInput]) -> ChartInput {
    let mean =
        |value: fn(&ChartInput) -> f64| inputs.iter().map(value).sum::<f64>() / inputs.len() as f64;
    ChartInput {
        jd_ut: mean(|i| i.jd_ut),
        latitude: mean(|i| i.latitude),
        longitude: mean(|i| i.longitude),
    }
}

/// How much later the true noon of the second date comes, less that of the first, in days.
fn true_day_correction(from: f64, to: f64) -> f64 {
    let minutes = |jd: f64| {
        let b = std::f64::consts::TAU * (day_of_year(jd) - 81.0) / 365.0;
        -9.87 * (2.0 * b).sin() + 7.53 * b.cos() + 1.5 * b.sin()
    };
    (minutes(to) - minutes(from)) / 1440.0
}

/// Days since the beginning of the Gregorian year.
fn day_of_year(jd: f64) -> f64 {
    let new_year = |year: f64| {
        let y = year - 1.0;
        1_721_425.5 + 365.0 * y + (y / 4.0).floor() - (y / 100.0).floor() + (y / 400.0).floor()
    };
    let mut year = ((jd - 1_721_425.5) / 365.2425).floor() + 1.0;
    if new_year(year) > jd {
        year -= 1.0;
    } else if new_year(year + 1.0) <= jd {
        year += 1.0;
    }
    jd - new_year(year)
}

pub(crate) fn slow_down(chart: &mut Chart, ratio: f64) {
    for p in chart.movers() {
        p.speed *= ratio;
    }
}

/// The planets of a day for a tropical year; the houses move evenly between whole days.
fn rudhyar(ephemeris: &Ephemeris, request: &Request, base: &Base) -> Result<Chart, KindError> {
    let start = base.moment();
    let sign = if request.converse { -1.0 } else { 1.0 };
    let days = sign * (request.event.jd_ut - start) / TROPICAL_YEAR;
    let input = ChartInput {
        jd_ut: start + days,
        ..request.event
    };
    let mut chart = calculate(ephemeris, input, request.settings)?;
    chart.houses = between_days(ephemeris, request, start, days)?;
    slow_down(&mut chart, 1.0 / TROPICAL_YEAR);
    chart.move_fortune();
    chart.refresh();
    Ok(chart)
}

/// The arc and the speed of a direction by the way of a planet.
fn planet_arc(
    ephemeris: &Ephemeris,
    request: &Request,
    base: &Base,
    planet: Body,
    day_for_year: bool,
) -> Result<(f64, f64), KindError> {
    let start = base.moment();
    let home = ChartInput {
        jd_ut: start,
        ..base.event
    };
    let find = |input: ChartInput| -> Result<(f64, f64), EphemerisError> {
        let session: Session = ephemeris.session(input, request.settings)?;
        session.longitude(planet, input.jd_ut)
    };
    let from = find(home)?.0;
    let sign = if request.converse { -1.0 } else { 1.0 };
    let forward = |arc: f64, later: bool| if arc < 0.0 && later { arc + 360.0 } else { arc };
    if day_for_year {
        let days = sign * (request.event.jd_ut - start) / TROPICAL_YEAR;
        let (to, speed) = find(ChartInput {
            jd_ut: start + days,
            ..home
        })?;
        return Ok((forward(to - from, days > 0.0), speed / TROPICAL_YEAR));
    }
    let (to, speed) = find(request.event)?;
    let later = request.event.jd_ut > base.event.jd_ut;
    Ok((sign * forward(to - from, later), speed))
}

/// The middle of the shorter arc. Of two opposite points, the one 90° after the first.
fn midpoint(a: f64, b: f64) -> f64 {
    norm360(a + difference(b, a) / 2.0)
}

fn composite(ephemeris: &Ephemeris, request: &Request, bases: &[Base]) -> Result<Chart, KindError> {
    let mut chart = bases[0].chart.clone();
    chart.input = request.event;
    for other in &bases[1..] {
        let other = other.chart;
        for (p, q) in chart
            .movers()
            .zip(other.positions.iter().chain(&other.extra))
        {
            debug_assert_eq!(
                p.body, q.body,
                "every chart has the same bodies in one order"
            );
            *p = Position {
                longitude: midpoint(p.longitude, q.longitude),
                latitude: f64::midpoint(p.latitude, q.latitude),
                speed: 0.0,
                stationary: false,
                ..*p
            };
        }
        for (a, b) in chart.houses.cusps.iter_mut().zip(other.houses.cusps) {
            *a = midpoint(*a, b);
        }
    }
    for p in chart.movers() {
        p.antiscion = norm360(180.0 - p.longitude);
    }
    order_cusps(&mut chart.houses);
    adopt(ephemeris, &mut chart, request.settings)?;
    Ok(chart)
}

/// Middles of opposite cusps may land on the wrong side. The axis of the tenth cusp decides.
fn order_cusps(houses: &mut Houses) {
    let cusps = &mut houses.cusps;
    let fourth = cusps[3];
    let half = norm360(cusps[9] - fourth);
    for i in 4..9 {
        if norm360(cusps[i] - fourth) > half {
            cusps.swap(i, (i + 6) % 12);
        }
    }
    houses.ascendant = cusps[0];
    houses.midheaven = cusps[9];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_is_on_the_shorter_arc() {
        assert!((midpoint(350.0, 20.0) - 5.0).abs() < 1e-12);
        assert!((midpoint(20.0, 350.0) - 5.0).abs() < 1e-12);
        assert!((midpoint(100.0, 200.0) - 150.0).abs() < 1e-12);
    }

    #[test]
    fn the_year_begins_on_its_first_day() {
        // 01.01.2024 and 31.12.2024, midnight; 2024 is a leap year.
        assert!(day_of_year(2_460_310.5).abs() < 1e-9);
        assert!((day_of_year(2_460_675.5) - 365.0).abs() < 1e-9);
        assert!(day_of_year(2_460_676.5).abs() < 1e-9);
    }
}
