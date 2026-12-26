//! What Sotis takes from the centre of the Earth even in a topocentric chart: antiscia and the
//! places where planets turn.

use crate::ephemeris::Session;
use crate::{Body, ChartInput, Ephemeris, EphemerisError, Position, Settings, norm360, separation};

/// Half of the arc around a station, in degrees.
const STATION_ARC: f64 = 0.05;
/// Even Pluto passes that arc in two weeks.
const SEARCH_DAYS: i32 = 30;
const PRECISION_DAYS: f64 = 1.0 / 1440.0;

/// Longitude of the turn nearest in time, if there is one within the search limits.
fn nearest_station(session: &Session, body: Body, now: f64) -> Result<Option<f64>, EphemerisError> {
    let direct = |jd| Ok::<_, EphemerisError>(session.longitude(body, jd)?.1 >= 0.0);
    let start = direct(now)?;
    for day in 1..=SEARCH_DAYS {
        let mut nearest: Option<f64> = None;
        for direction in [-1.0, 1.0] {
            let edge = now + direction * f64::from(day);
            // The edge of the ephemeris files only shortens the search.
            if direct(edge).unwrap_or(start) == start {
                continue;
            }
            let (mut near, mut far) = (edge - direction, edge);
            while (far - near).abs() > PRECISION_DAYS {
                let middle = f64::midpoint(near, far);
                if direct(middle)? == start {
                    near = middle;
                } else {
                    far = middle;
                }
            }
            if nearest.is_none_or(|n| (far - now).abs() < (n - now).abs()) {
                nearest = Some(far);
            }
        }
        if let Some(jd) = nearest {
            return Ok(Some(session.longitude(body, jd)?.0));
        }
    }
    Ok(None)
}

pub(crate) fn complete(
    ephemeris: &Ephemeris,
    input: ChartInput,
    settings: &Settings,
    positions: &mut [Position],
) -> Result<(), EphemerisError> {
    let geocentric = Settings {
        topocentric: false,
        true_positions: false,
        ..settings.clone()
    };
    let session = ephemeris.session(input, &geocentric)?;
    let last = Body::Pluto as usize;
    for p in positions.iter_mut().filter(|p| p.body as usize <= last) {
        p.antiscion = norm360(180.0 - session.longitude(p.body, input.jd_ut)?.0);
        if !matches!(p.body, Body::Sun | Body::Moon) {
            p.stationary = nearest_station(&session, p.body, input.jd_ut)?
                .is_some_and(|station| separation(station, p.longitude) < STATION_ARC);
        }
    }
    Ok(())
}
