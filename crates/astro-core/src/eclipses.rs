//! Eclipses of the Sun and the Moon anywhere on the Earth.

use serde::{Deserialize, Serialize};
use swe_sys as swe;

use crate::angle::difference;
use crate::ephemeris::Session;
use crate::kinds::KindError;
use crate::moments::phase_near;
use crate::{Body, ChartInput, Ephemeris, EphemerisError, Settings};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EclipseKind {
    Total,
    Partial,
    Annular,
    /// Annular in some places and total in others.
    Hybrid,
    Penumbral,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Eclipse {
    /// The moment of the greatest eclipse.
    pub jd_ut: f64,
    pub is_solar: bool,
    pub kind: EclipseKind,
    pub saros: Option<i32>,
}

/// Neighbouring eclipses of one kind are at least a lunation apart.
const NEXT_DAYS: f64 = 20.0;

fn kind(flags: i32) -> EclipseKind {
    let has = |flag| flags & flag != 0;
    if has(swe::SE_ECL_ANNULAR_TOTAL) {
        EclipseKind::Hybrid
    } else if has(swe::SE_ECL_TOTAL) {
        EclipseKind::Total
    } else if has(swe::SE_ECL_ANNULAR) {
        EclipseKind::Annular
    } else if has(swe::SE_ECL_PENUMBRAL) {
        EclipseKind::Penumbral
    } else {
        EclipseKind::Partial
    }
}

/// Every eclipse between two moments, in the order of time.
pub fn eclipses(ephemeris: &Ephemeris, from: f64, to: f64) -> Result<Vec<Eclipse>, EphemerisError> {
    if !(from.is_finite() && to.is_finite() && from <= to) {
        return Err(EphemerisError::BadInput);
    }
    let center = ChartInput {
        jd_ut: from,
        latitude: 0.0,
        longitude: 0.0,
    };
    let session = ephemeris.session(center, &Settings::default())?;
    let mut found = Vec::new();
    for is_solar in [true, false] {
        let mut jd = from;
        while jd < to {
            let (jd_ut, flags) = session.eclipse(is_solar, jd, false)?;
            if jd_ut > to {
                break;
            }
            found.push(Eclipse {
                jd_ut,
                is_solar,
                kind: kind(flags),
                saros: session.saros(is_solar, jd_ut),
            });
            jd = jd_ut + NEXT_DAYS;
        }
    }
    for jd_ut in touches(&session, from, to)? {
        if !found
            .iter()
            .any(|e: &Eclipse| (e.jd_ut - jd_ut).abs() < 1.0)
        {
            found.push(Eclipse {
                jd_ut,
                is_solar: false,
                kind: EclipseKind::Penumbral,
                saros: session.saros(false, jd_ut),
            });
        }
    }
    found.sort_by(|a, b| a.jd_ut.total_cmp(&b.jd_ut));
    Ok(found)
}

/// The table of Sotis has every full moon that touches the penumbra, also those where the Swiss
/// Ephemeris, with its slightly smaller shadow, finds nothing: twelve in six centuries. The limit is
/// in diameters of the Moon. From 1801 to 2399 the weakest eclipse of the table has -0.0252, and
/// the nearest full moon outside of it -0.0264.
const LEAST_MAGNITUDE: f64 = -0.0258;
const SYNODIC_MONTH: f64 = 29.530_588;

/// How deep the Moon is in the penumbra, in its diameters, by the rule of Danjon.
fn penumbral_magnitude(session: &Session, jd: f64) -> Result<f64, EphemerisError> {
    const AU: f64 = 149_597_870.7;
    const EARTH: f64 = 6378.14;
    const MOON: f64 = 0.272_507_6 * EARTH;
    const SUN: f64 = 696_000.0;
    let [moon, sun] = [Body::Moon, Body::Sun].map(|body| session.geocentric(body, jd));
    let ([moon, moon_latitude, moon_far], [sun, sun_latitude, sun_far]) = (moon?, sun?);
    let angle = |size: f64, far: f64| (size / (far * AU)).asin().to_degrees();
    let across = difference(moon, sun + 180.0) * moon_latitude.to_radians().cos();
    let apart = across.hypot(moon_latitude + sun_latitude);
    let shadow = 1.01 * angle(EARTH, moon_far) + angle(EARTH, sun_far) + angle(SUN, sun_far);
    let radius = angle(MOON, moon_far);
    Ok((shadow + radius - apart) / (2.0 * radius))
}

/// The full moon nearest to a moment, seen from the centre of the Earth.
fn full_moon(session: &Session, near: f64) -> Result<f64, EphemerisError> {
    let mut jd = near;
    // The Moon gains about twelve degrees a day, and ten steps leave less than a second.
    for _ in 0..10 {
        let [moon, sun] = [Body::Moon, Body::Sun].map(|body| session.geocentric(body, jd));
        jd += difference(sun?[0] + 180.0, moon?[0]) / 12.19;
    }
    Ok(jd)
}

/// The deepest moment of a touch of the penumbra at this full moon.
fn touch(session: &Session, full_moon: f64) -> Result<Option<f64>, EphemerisError> {
    // The deepest moment is within an hour or so of the full moon.
    let (mut from, mut to) = (full_moon - 0.1, full_moon + 0.1);
    for _ in 0..25 {
        let third = (to - from) / 3.0;
        let (a, b) = (from + third, to - third);
        if penumbral_magnitude(session, a)? < penumbral_magnitude(session, b)? {
            from = a;
        } else {
            to = b;
        }
    }
    let deepest = f64::midpoint(from, to);
    let is_enough = penumbral_magnitude(session, deepest)? > LEAST_MAGNITUDE;
    Ok(is_enough.then_some(deepest))
}

/// Touches of the penumbra between two moments, with real eclipses among them.
fn touches(session: &Session, from: f64, to: f64) -> Result<Vec<f64>, EphemerisError> {
    let mut found = Vec::new();
    let mut near = from;
    while near < to + SYNODIC_MONTH {
        let moment = full_moon(session, near)?;
        if let Some(jd) = touch(session, moment)?
            && (from..=to).contains(&jd)
            && found.last().is_none_or(|last| jd - last > 1.0)
        {
            found.push(jd);
        }
        near = moment + SYNODIC_MONTH;
    }
    Ok(found)
}

/// The greatest moment of the last eclipse not after a moment.
fn last(session: &Session, is_solar: bool, jd: f64) -> Result<f64, EphemerisError> {
    // The library leaves out an eclipse that is too close to the beginning of the search.
    let near = session.eclipse(is_solar, jd + 1.0, true)?.0;
    if near <= jd {
        return Ok(near);
    }
    Ok(session.eclipse(is_solar, near - NEXT_DAYS, true)?.0)
}

/// The exact conjunction or opposition of the last eclipse not after the event, as it is seen from
/// the place of the event.
pub(crate) fn last_eclipse(
    ephemeris: &Ephemeris,
    event: ChartInput,
    settings: &Settings,
) -> Result<f64, KindError> {
    let greatest = {
        let session = ephemeris.session(event, settings)?;
        let certain = last(&session, true, event.jd_ut)?.max(last(&session, false, event.jd_ut)?);
        let touches = touches(&session, certain, event.jd_ut)?;
        // The deepest moment of a full eclipse differs a little by the two ways of counting.
        let weak = touches.iter().rev().find(|jd| **jd - certain > 1.0);
        weak.copied().unwrap_or(certain)
    };
    // The search moves the observer inside the library, so the place has to be set again.
    let session = ephemeris.session(event, settings)?;
    let place = |body| session.longitude(body, greatest).map(|found| found.0);
    let apart = difference(place(Body::Moon)?, place(Body::Sun)?);
    let angle = if apart.abs() > 90.0 { 180.0 } else { 0.0 };
    phase_near(&session, greatest, angle)
}
