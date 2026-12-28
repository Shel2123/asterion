//! Exact returns of a planet to its place in another chart.

use serde::{Deserialize, Serialize};

use crate::angle::difference;
use crate::ephemeris::Session;
use crate::kinds::{KindError, TROPICAL_YEAR};
use crate::{Body, ChartInput, Ephemeris, EphemerisError, Settings};

/// The birth itself is not a return.
const FIRST_DAYS: f64 = 0.5;
const PRECISION_DAYS: f64 = 1e-8;
/// Halving a step of 20 days this many times goes below the precision.
const HALVINGS: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ReturnMoment {
    pub jd_ut: f64,
    /// Counted from the base chart. A planet that turns back may return three times in a row, and
    /// each time has a number of its own.
    pub number: u32,
    /// What `ChartKind::Return` needs to get this one.
    pub skip: i32,
}

#[derive(Clone, Copy)]
struct Point {
    jd: f64,
    /// Signed distance from the place of return.
    off: f64,
    speed: f64,
}

struct Search {
    session: Session,
    planet: Body,
    target: f64,
    /// Before it there are no returns.
    start: f64,
    /// Short enough to hold at most one turn of the planet.
    step: f64,
    /// Longer than the planet can stay away.
    reach: f64,
}

/// The step of the search and the longest time between returns, in days.
fn pace(planet: Body) -> Option<(f64, f64)> {
    Some(match planet {
        Body::Sun => (10.0, 370.0),
        Body::Moon => (1.0, 29.0),
        Body::Mercury => (6.0, 420.0),
        Body::Venus => (10.0, 480.0),
        Body::Mars => (15.0, 830.0),
        Body::Jupiter => (20.0, 4700.0),
        Body::Saturn => (20.0, 11_300.0),
        Body::Uranus => (20.0, 31_500.0),
        Body::Neptune => (20.0, 61_000.0),
        Body::Pluto => (20.0, 92_000.0),
        _ => return None,
    })
}

impl Search {
    /// The place to return to is seen from the place of the base chart, the return itself from the
    /// place of the event, as in Sotis.
    fn new(
        ephemeris: &Ephemeris,
        planet: Body,
        base: ChartInput,
        event: ChartInput,
        settings: &Settings,
    ) -> Result<Self, EphemerisError> {
        let (step, reach) = pace(planet).ok_or(EphemerisError::BadInput)?;
        let target = ephemeris
            .session(base, settings)?
            .longitude(planet, base.jd_ut)?
            .0;
        Ok(Self {
            session: ephemeris.session(event, settings)?,
            planet,
            target,
            start: base.jd_ut + FIRST_DAYS,
            step,
            reach,
        })
    }

    fn at(&self, jd: f64) -> Result<Point, EphemerisError> {
        let (longitude, speed) = self.session.longitude(self.planet, jd)?;
        Ok(Point {
            jd,
            off: difference(longitude, self.target),
            speed,
        })
    }

    /// The moment between two points where `side` changes.
    fn change(
        &self,
        mut a: Point,
        mut b: Point,
        side: fn(&Point) -> bool,
    ) -> Result<Point, EphemerisError> {
        let first = side(&a);
        for _ in 0..HALVINGS {
            if b.jd - a.jd < PRECISION_DAYS {
                break;
            }
            let middle = self.at(f64::midpoint(a.jd, b.jd))?;
            if side(&middle) == first {
                a = middle;
            } else {
                b = middle;
            }
        }
        Ok(b)
    }

    /// Returns between two points in the order of time.
    fn between(&self, a: Point, b: Point) -> Result<Vec<f64>, EphemerisError> {
        let ahead = |p: &Point| p.off >= 0.0;
        let direct = |p: &Point| p.speed >= 0.0;
        let mut points = vec![a, b];
        if direct(&a) != direct(&b) {
            // The planet may pass the place and come back within one step.
            points.insert(1, self.change(a, b, direct)?);
        }
        let mut found = Vec::new();
        for pair in points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            // On the far side of the circle the sign changes too.
            if ahead(&a) != ahead(&b) && (a.off - b.off).abs() < 180.0 {
                found.push(self.change(a, b, ahead)?.jd);
            }
        }
        Ok(found)
    }

    /// Up to `count` last returns not after the moment, from the latest.
    fn before(&self, jd: f64, count: usize) -> Result<Vec<f64>, EphemerisError> {
        let mut found = Vec::new();
        if jd <= self.start {
            return Ok(found);
        }
        let mut b = self.at(jd)?;
        while found.len() < count && b.jd > self.start {
            let a = self.at((b.jd - self.step).max(self.start))?;
            found.extend(self.between(a, b)?.into_iter().rev());
            b = a;
        }
        found.truncate(count);
        Ok(found)
    }

    /// Up to `count` first returns after the moment. The end of the ephemeris ends the search.
    fn after(&self, jd: f64, count: usize) -> Result<Vec<f64>, EphemerisError> {
        let mut found = Vec::new();
        let mut a = self.at(jd.max(self.start))?;
        let mut end = a.jd + self.reach;
        while found.len() < count && a.jd < end {
            let Ok(b) = self.at(a.jd + self.step) else {
                break;
            };
            let new = self.between(a, b)?;
            if let Some(last) = new.last() {
                end = last + self.reach;
            }
            found.extend(new);
            a = b;
        }
        found.truncate(count);
        Ok(found)
    }

    /// The Sun and the Moon never turn back, so their returns need not be counted one by one.
    fn number(&self, jd: f64) -> Result<usize, EphemerisError> {
        let period = match self.planet {
            Body::Sun => TROPICAL_YEAR,
            Body::Moon => 27.321_58,
            _ => return Ok(self.before(jd, usize::MAX)?.len()),
        };
        Ok(((jd - self.start + FIRST_DAYS) / period).round() as usize)
    }
}

pub(crate) fn choose(
    ephemeris: &Ephemeris,
    planet: Body,
    skip: i32,
    base: ChartInput,
    event: ChartInput,
    settings: &Settings,
) -> Result<f64, KindError> {
    let search = Search::new(ephemeris, planet, base, event, settings)?;
    let index = skip.unsigned_abs() as usize;
    let found = if skip > 0 {
        search.after(event.jd_ut, index)?.get(index - 1).copied()
    } else {
        search.before(event.jd_ut, index + 1)?.get(index).copied()
    };
    match found {
        Some(jd) => Ok(jd),
        None => Err(KindError::NoReturn {
            planet,
            next: search
                .after(event.jd_ut, 1)
                .ok()
                .and_then(|f| f.first().copied()),
        }),
    }
}

/// Up to `count` returns on each side of the event, in the order of time.
pub fn returns_near(
    ephemeris: &Ephemeris,
    planet: Body,
    base: ChartInput,
    event: ChartInput,
    settings: &Settings,
    count: u32,
) -> Result<Vec<ReturnMoment>, EphemerisError> {
    let search = Search::new(ephemeris, planet, base, event, settings)?;
    let before = search.before(event.jd_ut, count as usize)?;
    let after = search.after(event.jd_ut, count as usize)?;
    let last = match before.first() {
        Some(&jd) => search.number(jd + PRECISION_DAYS)? as i32,
        None => 0,
    };
    let mut moments: Vec<(f64, i32)> = before
        .iter()
        .zip(0_i32..)
        .map(|(&jd, i)| (jd, -i))
        .collect();
    moments.reverse();
    moments.extend(after.iter().copied().zip(1_i32..));
    Ok(moments
        .into_iter()
        .map(|(jd_ut, skip)| ReturnMoment {
            jd_ut,
            number: (last + skip).max(0) as u32,
            skip,
        })
        .collect())
}
