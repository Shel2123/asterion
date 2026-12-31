//! Directions: the base chart moved as a whole.

use serde::{Deserialize, Serialize};

use crate::kinds::{Base, KindError, Request, TROPICAL_YEAR};
use crate::moments::{midheaven_at, node_near};
use crate::{Body, Chart, ChartInput, Ephemeris, EphemerisError, Position, Settings, norm360};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DirectionWay {
    /// Reflected from the Sun, and a degree for a year.
    Mirror,
    /// A degree for a year; the retrograde planets go backwards.
    Retrograde,
    /// A full circle for the time in which the node comes back; the nodes go backwards.
    Karmic,
    /// Reflected from the beginning of Cancer.
    Antiscia,
    /// Reflected from the beginning of Aries.
    Contrantiscia,
}

/// Longer steps could miss a return of the node, which takes about 18.6 years.
const NODE_YEARS: f64 = 18.0;

/// The base chart with every planet and cusp put elsewhere.
pub(crate) fn moved(
    ephemeris: &Ephemeris,
    request: &Request,
    base: &Base,
    planet: impl Fn(&Position) -> f64,
    cusp: impl Fn(f64) -> f64,
    speed: Option<f64>,
) -> Result<Chart, KindError> {
    let mut chart = base.chart.clone();
    put(&mut chart, planet, cusp);
    for p in &mut chart.positions {
        p.stationary = false;
        p.speed = speed.unwrap_or(p.speed);
    }
    chart.input = request.event;
    adopt(ephemeris, &mut chart, request.settings)?;
    Ok(chart)
}

/// Gives every planet and cusp a new longitude. What follows from them is not counted again.
pub(crate) fn put(chart: &mut Chart, planet: impl Fn(&Position) -> f64, cusp: impl Fn(f64) -> f64) {
    for p in &mut chart.positions {
        let new = norm360(planet(p));
        // The reflection goes the other way by the same arc.
        p.antiscion = norm360(p.antiscion + p.longitude - new);
        p.longitude = new;
    }
    let houses = &mut chart.houses;
    if houses.exist {
        houses.cusps = houses.cusps.map(|c| norm360(cusp(c)));
        houses.ascendant = norm360(cusp(houses.ascendant));
        houses.midheaven = norm360(cusp(houses.midheaven));
    }
}

/// The numbers came from the base charts, so only the orbs are of the chart's own settings.
pub(crate) fn adopt(
    ephemeris: &Ephemeris,
    chart: &mut Chart,
    own: &Settings,
) -> Result<(), EphemerisError> {
    chart.settings.orbs = own.orbs.clone();
    chart.settings.major_aspects_within_signs = own.major_aspects_within_signs;
    chart.restamp(ephemeris)?;
    chart.refresh();
    Ok(())
}

/// The base chart turned by an arc as a whole.
pub(crate) fn turn(
    ephemeris: &Ephemeris,
    request: &Request,
    base: &Base,
    arc: f64,
    rate: f64,
) -> Result<Chart, KindError> {
    let planet = |p: &Position| p.longitude + arc;
    moved(ephemeris, request, base, planet, |c| c + arc, Some(rate))
}

pub(crate) fn special(
    ephemeris: &Ephemeris,
    request: &Request,
    base: &Base,
    way: DirectionWay,
) -> Result<Chart, KindError> {
    let sign = if request.converse { -1.0 } else { 1.0 };
    let arc = sign * (request.event.jd_ut - base.event.jd_ut) / TROPICAL_YEAR;
    let rate = Some(sign / TROPICAL_YEAR);
    let reflected = |sum: f64, speed| {
        let planet = |p: &Position| sum - p.longitude;
        moved(ephemeris, request, base, planet, |c| sum - c, speed)
    };
    match way {
        DirectionWay::Mirror => {
            let sun = base.chart.position(Body::Sun);
            let sun = sun.ok_or(KindError::BadNumbers)?.longitude;
            reflected(2.0 * sun + arc, rate)
        }
        DirectionWay::Retrograde => {
            let planet = |p: &Position| p.longitude + if p.speed < 0.0 { -arc } else { arc };
            moved(ephemeris, request, base, planet, |c| c + arc, rate)
        }
        DirectionWay::Karmic => {
            let arc = karmic_arc(ephemeris, request, base)?;
            let planet = |p: &Position| {
                let is_node = matches!(p.body, Body::NorthNode | Body::SouthNode);
                p.longitude + if is_node { -arc } else { arc }
            };
            moved(ephemeris, request, base, planet, |c| c + arc, None)
        }
        DirectionWay::Antiscia => reflected(180.0, None),
        DirectionWay::Contrantiscia => reflected(0.0, None),
    }
}

/// The part of the circle that fits the time since the last return of the node.
fn karmic_arc(ephemeris: &Ephemeris, request: &Request, base: &Base) -> Result<f64, KindError> {
    let node = base.chart.position(Body::NorthNode);
    let node = node.ok_or(KindError::BadNumbers)?.longitude;
    let session = ephemeris.session(base.event, request.settings)?;
    let event = request.event.jd_ut;
    let mut last = base.moment();
    // Every pass is a later return; the ephemeris ends the search in any case.
    while last < event {
        let next = node_near(&session, last + NODE_YEARS * TROPICAL_YEAR, node)?;
        if next > event {
            return Ok((event - last) * 360.0 / (next - last));
        }
        if next <= last {
            return Err(KindError::NoMoment);
        }
        last = next;
    }
    Ok(0.0)
}

/// The planets turn by an arc; the midheaven goes by the same arc, and the houses are counted from
/// it at the place of the event.
pub(crate) fn profection(
    ephemeris: &Ephemeris,
    request: &Request,
    base: &Base,
    rate: f64,
) -> Result<Chart, KindError> {
    let arc = (request.event.jd_ut - base.event.jd_ut) * rate;
    let mut chart = turn(ephemeris, request, base, arc, rate)?;
    if chart.houses.exist {
        let system = request.settings.house_system;
        let session = ephemeris.session(request.event, request.settings)?;
        let from: ChartInput = request.event;
        chart.houses = midheaven_at(&session, system, from, chart.houses.midheaven)?;
    }
    chart.refresh();
    Ok(chart)
}
