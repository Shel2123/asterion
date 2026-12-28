//! Kinds of charts and the calculation of one derived chart from its base charts.

use serde::{Deserialize, Serialize};

use crate::angle::difference;
use crate::ephemeris::Session;
use crate::{
    Body, Chart, ChartInput, Ephemeris, EphemerisError, Houses, OrbScheme, Position, Settings,
    calculate, norm360, returns,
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
            Self::Natal => (0, 0),
            Self::Composite | Self::Average => (2, u32::MAX),
            _ => (1, 1),
        }
    }

    pub fn orb_set(self) -> OrbSet {
        match self {
            // The average chart is an ordinary one, only its moment is counted.
            Self::Natal | Self::Average => OrbSet::Natal,
            Self::Transit | Self::ReverseTransit => OrbSet::Transit,
            Self::Return { .. } => OrbSet::Return,
            Self::Rudhyar | Self::Progression { .. } => OrbSet::Progression,
            Self::Direction { .. } | Self::ArcDirection { .. } => OrbSet::Direction,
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
    fn moment(&self) -> f64 {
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
        ChartKind::Direction { degrees, period } => {
            if !degrees.is_finite() || matches!(period, Period::Hour | Period::TrueDay) {
                return Err(KindError::BadNumbers);
            }
            let rate = degrees / period.days();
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

fn slow_down(chart: &mut Chart, ratio: f64) {
    for p in &mut chart.positions {
        p.speed *= ratio;
    }
}

fn rudhyar(ephemeris: &Ephemeris, request: &Request, base: &Base) -> Result<Chart, KindError> {
    let event = request.event;
    let start = base.moment();
    let mut days = (event.jd_ut - start) / TROPICAL_YEAR;
    if request.converse {
        days = -days;
    }
    let at = |days: f64| {
        let input = ChartInput {
            jd_ut: start + days,
            ..event
        };
        calculate(ephemeris, input, request.settings)
    };
    let mut chart = at(days)?;
    let whole = days.trunc();
    let (from, to) = (at(whole)?.houses, at(whole + 1.0)?.houses);
    let between = |a: f64, b: f64| norm360(a + difference(b, a).abs() * (days - whole));
    for (cusp, (&a, &b)) in chart
        .houses
        .cusps
        .iter_mut()
        .zip(from.cusps.iter().zip(&to.cusps))
    {
        *cusp = between(a, b);
    }
    chart.houses.ascendant = between(from.ascendant, to.ascendant);
    chart.houses.midheaven = between(from.midheaven, to.midheaven);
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

/// The base chart turned by an arc as a whole.
fn turn(
    ephemeris: &Ephemeris,
    request: &Request,
    base: &Base,
    arc: f64,
    rate: f64,
) -> Result<Chart, KindError> {
    let mut chart = base.chart.clone();
    let shift = |x: f64| norm360(x + arc);
    for p in &mut chart.positions {
        p.longitude = shift(p.longitude);
        p.antiscion = norm360(p.antiscion - arc);
        p.speed = rate;
        p.stationary = false;
    }
    let houses = &mut chart.houses;
    houses.cusps = houses.cusps.map(shift);
    houses.ascendant = shift(houses.ascendant);
    houses.midheaven = shift(houses.midheaven);
    chart.input = request.event;
    adopt(ephemeris, &mut chart, request.settings)?;
    Ok(chart)
}

/// The numbers came from the base charts, so only the orbs are of the chart's own settings.
fn adopt(ephemeris: &Ephemeris, chart: &mut Chart, own: &Settings) -> Result<(), EphemerisError> {
    chart.settings.orbs = own.orbs.clone();
    chart.settings.major_aspects_within_signs = own.major_aspects_within_signs;
    chart.restamp(ephemeris)?;
    chart.refresh();
    Ok(())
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
        for (p, q) in chart.positions.iter_mut().zip(&other.positions) {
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
    for p in &mut chart.positions {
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
