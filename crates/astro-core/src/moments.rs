//! Searches for the exact moments that the kinds of charts need.

use crate::angle::difference;
use crate::ephemeris::Session;
use crate::kinds::KindError;
use crate::{Body, ChartInput, HouseSystem, Houses, norm360};

/// Enough for every search here; one that needs more does not converge.
const MAX_STEPS: usize = 100;
const EXACT_DEGREES: f64 = 1e-7;
/// How long the sky takes to turn by one degree, in days.
pub(crate) const DAYS_PER_DEGREE: f64 = 4.2 / 1440.0;
const SYNODIC_MONTH: f64 = 30.0;

/// Sotis stops this far from the place of the node. The node needs up to five minutes for it, and
/// the cusps move by a degree meanwhile, so the same stop gives the same chart.
const NODE_DEGREES: f64 = 0.0002;
/// Degrees a day by which Sotis turns a distance into a step.
const NODE_STEP: f64 = 0.2;
/// The true node turns back and forth, and then the steps may not settle: once in some sixteen
/// searches. Sotis takes the moment after the last step, up to 0.2° away, and so must we.
const NODE_STEPS: usize = 50;

/// The moment nearest to `from` when the midheaven stands at `target`, and the houses of it.
pub(crate) fn midheaven_at(
    session: &Session,
    system: HouseSystem,
    from: ChartInput,
    target: f64,
) -> Result<Houses, KindError> {
    let mut input = from;
    let mut rate = 360.0;
    let mut houses = session.houses(input, system)?;
    let mut off = difference(target, houses.midheaven);
    for _ in 0..MAX_STEPS {
        if off.abs() < EXACT_DEGREES {
            return Ok(houses);
        }
        let step = off / rate;
        input.jd_ut += step;
        houses = session.houses(input, system)?;
        let left = difference(target, houses.midheaven);
        rate = ((left - off) / step).abs();
        off = left;
    }
    Err(KindError::NoMoment)
}

/// The same, with the moment itself.
pub(crate) fn midheaven_moment(
    session: &Session,
    system: HouseSystem,
    from: ChartInput,
    target: f64,
) -> Result<f64, KindError> {
    let mut jd = from.jd_ut;
    for _ in 0..MAX_STEPS {
        let there = session.houses(ChartInput { jd_ut: jd, ..from }, system)?;
        let off = difference(target, there.midheaven);
        if off.abs() < EXACT_DEGREES {
            return Ok(jd);
        }
        jd += off / 361.0;
    }
    Err(KindError::NoMoment)
}

/// A return of the node, by the steps of Sotis.
pub(crate) fn node_near(session: &Session, from: f64, target: f64) -> Result<f64, KindError> {
    let mut jd = from;
    for _ in 0..NODE_STEPS {
        let off = difference(target, session.longitude(Body::NorthNode, jd)?.0);
        if off.abs() <= NODE_DEGREES {
            break;
        }
        // The node goes backwards.
        jd -= off / NODE_STEP;
    }
    Ok(jd)
}

/// The moment nearest to `from` when the Moon is `angle` degrees ahead of the Sun.
pub(crate) fn phase_near(session: &Session, from: f64, angle: f64) -> Result<f64, KindError> {
    let mut jd = from;
    for _ in 0..MAX_STEPS {
        let (sun, moon) = (
            session.longitude(Body::Sun, jd)?.0,
            session.longitude(Body::Moon, jd)?.0,
        );
        let off = difference(norm360(sun + angle), moon);
        if off.abs() < EXACT_DEGREES {
            return Ok(jd);
        }
        // Seen from one place the Moon gains between 6 and 18 degrees a day.
        jd += off / 13.0;
    }
    Err(KindError::NoMoment)
}

/// The last moment not after `event` when the Moon is as far from the Sun as in the base chart.
pub(crate) fn phase_before(session: &Session, event: f64, angle: f64) -> Result<f64, KindError> {
    let near = phase_near(session, event, angle)?;
    if near <= event {
        return Ok(near);
    }
    phase_near(session, near - SYNODIC_MONTH, angle)
}

/// The moment nearest to the event when the Sun is a whole number of signs away from its place.
pub(crate) fn mini_solar(session: &Session, event: f64, place: f64) -> Result<f64, KindError> {
    let from_place = |jd| Ok::<_, KindError>(norm360(session.longitude(Body::Sun, jd)?.0 - place));
    let signs = (from_place(event)? / 30.0).round();
    let target = norm360(place + signs * 30.0);
    let mut jd = event;
    for _ in 0..MAX_STEPS {
        let (sun, speed) = session.longitude(Body::Sun, jd)?;
        let off = difference(target, sun);
        if off.abs() < EXACT_DEGREES {
            return Ok(jd);
        }
        jd += off / speed;
    }
    Err(KindError::NoMoment)
}

/// Fifteen minutes: no cusp but those near the poles moves by more than a few degrees.
const CUSP_STEP: f64 = 1.0 / 96.0;
/// A little longer than a day, for the planets move too.
const CUSP_STEPS: usize = 102;
const HALVINGS: usize = 30;

/// The first moment not before the event when `target` stands on the cusp, 1..=12.
pub(crate) fn on_cusp(
    session: &Session,
    system: HouseSystem,
    event: ChartInput,
    cusp: u8,
    target: impl Fn(&Session, f64) -> Result<f64, KindError>,
) -> Result<f64, KindError> {
    let index = usize::from(cusp).checked_sub(1).filter(|i| *i < 12);
    let index = index.ok_or(KindError::BadNumbers)?;
    let off = |jd_ut: f64| {
        let houses = session.houses(ChartInput { jd_ut, ..event }, system)?;
        Ok::<_, KindError>(difference(houses.cusps[index], target(session, jd_ut)?))
    };
    let mut a = (event.jd_ut, off(event.jd_ut)?);
    for _ in 0..CUSP_STEPS {
        if a.1.abs() < EXACT_DEGREES {
            return Ok(a.0);
        }
        let next = a.0 + CUSP_STEP;
        let b = (next, off(next)?);
        // On the far side of the circle the sign changes too.
        if (a.1 < 0.0) != (b.1 < 0.0) && (a.1 - b.1).abs() < 180.0 {
            let (mut from, mut to) = (a, b);
            for _ in 0..HALVINGS {
                let middle = f64::midpoint(from.0, to.0);
                let middle = (middle, off(middle)?);
                if (middle.1 < 0.0) == (from.1 < 0.0) {
                    from = middle;
                } else {
                    to = middle;
                }
            }
            // A cusp of whole signs jumps over the place without standing there.
            if to.1.abs() < 0.01 {
                return Ok(to.0);
            }
        }
        a = b;
    }
    Err(KindError::NoMoment)
}
