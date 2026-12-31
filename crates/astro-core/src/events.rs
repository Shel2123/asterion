//! "Events within the sign": what the seven classical planets do between entering and leaving
//! the signs they occupy at the moment of the chart.

use serde::{Deserialize, Serialize};

use crate::ephemeris::Session;
use crate::{Body, ChartInput, Ephemeris, EphemerisError, Settings};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum EventKind {
    /// The planet comes into its sign.
    Enters,
    /// The planet goes out of its sign, forwards or backwards.
    Leaves,
    TurnsRetrograde,
    TurnsDirect,
    /// An exact major aspect while both planets are in their signs.
    Aspect {
        other: Body,
        other_retrograde: bool,
        /// Degrees per day.
        other_speed: f64,
        angle: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SignEvent {
    pub jd_ut: f64,
    /// The faster planet of an aspect.
    pub body: Body,
    pub retrograde: bool,
    /// Degrees per day at that moment.
    pub speed: f64,
    pub kind: EventKind,
    /// Longitude of `body` at that moment.
    pub longitude: f64,
    /// Degrees between the chart and the event; negative before the chart. Stations have none.
    pub distance: Option<f64>,
}

/// From the fastest to the slowest by mean motion.
const BY_SPEED: [Body; 7] = [
    Body::Moon,
    Body::Mercury,
    Body::Venus,
    Body::Sun,
    Body::Mars,
    Body::Jupiter,
    Body::Saturn,
];
/// Saturn stays in one sign for less than three years.
const LIMIT_DAYS: f64 = 1500.0;
const PRECISION_DAYS: f64 = 0.1 / 86400.0;

fn step(body: Body) -> f64 {
    if body == Body::Moon { 0.1 } else { 1.0 }
}

/// Signed difference of two longitudes, -180..180.
fn difference(a: f64, b: f64) -> f64 {
    (a - b + 180.0).rem_euclid(360.0) - 180.0
}

/// Narrows down a change of `test` between two moments.
fn bisect(
    mut from: f64,
    mut to: f64,
    test: impl Fn(f64) -> Result<bool, EphemerisError>,
) -> Result<f64, EphemerisError> {
    let start = test(from)?;
    while (to - from).abs() > PRECISION_DAYS {
        let middle = f64::midpoint(from, to);
        if test(middle)? == start {
            from = middle;
        } else {
            to = middle;
        }
    }
    Ok(f64::midpoint(from, to))
}

/// The stay of one planet in its sign.
struct Stay {
    body: Body,
    now: f64,
    sign: f64,
    enters: Option<f64>,
    leaves: Option<f64>,
}

impl Stay {
    fn find(session: &Session, body: Body, now: f64) -> Result<Self, EphemerisError> {
        let longitude = session.longitude(body, now)?.0;
        let sign = (longitude / 30.0).floor() * 30.0;
        let inside = |jd| Ok(difference(session.longitude(body, jd)?.0, sign + 15.0).abs() <= 15.0);
        let search = |direction: f64| -> Result<Option<f64>, EphemerisError> {
            let mut previous = now;
            while (previous - now).abs() < LIMIT_DAYS {
                let next = previous + direction * step(body);
                match inside(next) {
                    Ok(true) => previous = next,
                    Ok(false) => return bisect(previous, next, inside).map(Some),
                    // The edge of the ephemeris files: the rest of the list is still correct.
                    Err(_) => return Ok(None),
                }
            }
            Ok(None)
        };
        Ok(Self {
            body,
            now: longitude,
            sign,
            enters: search(-1.0)?,
            leaves: search(1.0)?,
        })
    }
}

/// Moments of a change of `test` between `from` and `to`.
fn changes(
    from: f64,
    to: f64,
    step: f64,
    test: impl Fn(f64) -> Result<bool, EphemerisError>,
) -> Result<Vec<f64>, EphemerisError> {
    let mut found = Vec::new();
    let (mut at, mut value) = (from, test(from)?);
    while at < to {
        let next = (at + step).min(to);
        let next_value = test(next)?;
        if next_value != value {
            found.push(bisect(at, next, &test)?);
        }
        (at, value) = (next, next_value);
    }
    Ok(found)
}

/// On a rotating Earth a planet near its station may seem to turn several times within a day or
/// two. Such a group is one turn, or none when the motion stays the same.
fn real_turns(moments: &[f64]) -> impl Iterator<Item = f64> + '_ {
    const SAME_TURN_DAYS: f64 = 5.0;
    moments
        .chunk_by(|a, b| b - a < SAME_TURN_DAYS)
        .filter(|group| group.len() % 2 == 1)
        .map(|group| group[0])
}

/// Events before and after the chart, in the order of time.
pub fn sign_events(
    ephemeris: &Ephemeris,
    input: ChartInput,
    settings: &Settings,
) -> Result<Vec<SignEvent>, EphemerisError> {
    let session = ephemeris.session(input, settings)?;
    let now = input.jd_ut;
    let stays = BY_SPEED
        .iter()
        .map(|&body| Stay::find(&session, body, now))
        .collect::<Result<Vec<_>, _>>()?;
    let mut events = Vec::new();

    for stay in &stays {
        for (moment, kind) in [
            (stay.enters, EventKind::Enters),
            (stay.leaves, EventKind::Leaves),
        ] {
            let Some(jd_ut) = moment else { continue };
            let (longitude, speed) = session.longitude(stay.body, jd_ut)?;
            events.push(SignEvent {
                jd_ut,
                body: stay.body,
                retrograde: speed < 0.0,
                speed,
                kind,
                longitude,
                distance: Some(difference(longitude, stay.now)),
            });
        }
        if matches!(stay.body, Body::Sun | Body::Moon) {
            continue;
        }
        let (from, to) = (stay.enters.unwrap_or(now), stay.leaves.unwrap_or(now));
        let retrograde = |jd| Ok(session.longitude(stay.body, jd)?.1 < 0.0);
        // Each turn reverses the motion. The speed close to a turn is smaller than the error of its
        // calculation, so its sign there says nothing.
        let mut before = retrograde(from)?;
        for jd_ut in real_turns(&changes(from, to, step(stay.body), retrograde)?) {
            let (longitude, speed) = session.longitude(stay.body, jd_ut)?;
            events.push(SignEvent {
                jd_ut,
                body: stay.body,
                retrograde: !before,
                speed,
                kind: if before {
                    EventKind::TurnsDirect
                } else {
                    EventKind::TurnsRetrograde
                },
                longitude,
                distance: None,
            });
            before = !before;
        }
    }

    for (i, fast) in stays.iter().enumerate() {
        for slow in &stays[i + 1..] {
            // Two planets inside given signs can form only the aspect between those signs.
            let angle = difference(fast.sign, slow.sign).abs();
            if ![0.0, 60.0, 90.0, 120.0, 180.0].contains(&angle) {
                continue;
            }
            let from = fast.enters.unwrap_or(now).max(slow.enters.unwrap_or(now));
            let to = fast.leaves.unwrap_or(now).min(slow.leaves.unwrap_or(now));
            let ahead = |jd| {
                let a = difference(session.longitude(fast.body, jd)?.0, fast.sign);
                let b = difference(session.longitude(slow.body, jd)?.0, slow.sign);
                Ok(a > b)
            };
            for jd_ut in changes(from, to, step(fast.body), ahead)? {
                let a = session.longitude(fast.body, jd_ut)?;
                let b = session.longitude(slow.body, jd_ut)?;
                let travelled = difference(a.0, fast.now).abs();
                // Near a station the usually faster planet may be the slower one.
                let (body, at, other, other_at) = if a.1.abs() >= b.1.abs() {
                    (fast.body, a, slow.body, b)
                } else {
                    (slow.body, b, fast.body, a)
                };
                events.push(SignEvent {
                    jd_ut,
                    body,
                    retrograde: at.1 < 0.0,
                    speed: at.1,
                    kind: EventKind::Aspect {
                        other,
                        other_retrograde: other_at.1 < 0.0,
                        other_speed: other_at.1,
                        angle,
                    },
                    longitude: at.0,
                    distance: Some(if jd_ut < now { -travelled } else { travelled }),
                });
            }
        }
    }
    events.sort_by(|a, b| a.jd_ut.total_cmp(&b.jd_ut));
    Ok(events)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_of_close_turns_is_one_turn() {
        let turns = |m: &[f64]| real_turns(m).collect::<Vec<_>>();
        assert_eq!(turns(&[10.0, 10.3, 12.0, 80.0]), [10.0, 80.0]);
        assert_eq!(turns(&[10.0, 10.3]), [] as [f64; 0]);
        // The shortest real loop, that of Mercury, lasts three weeks.
        assert_eq!(turns(&[10.0, 31.0]), [10.0, 31.0]);
    }
}
