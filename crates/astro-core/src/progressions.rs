//! Progressions with rules of their own. What each does follows Sotis; the addresses of the rules
//! are in docs/stage-3-findings.md of the project notes.

use serde::{Deserialize, Serialize};

use crate::angle::difference;
use crate::kinds::{Base, KindError, Period, Request, TROPICAL_YEAR, slow_down};
use crate::moments::{DAYS_PER_DEGREE, midheaven_at, midheaven_moment};
use crate::{Body, Chart, ChartInput, Ephemeris, Houses, calculate, norm360};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProgressionWay {
    /// A day for a tropical month; the midheaven goes a degree for a day.
    DayForMonth,
    /// The same planets, the midheaven goes by the arc of the Sun.
    DayForMonthSolarArc,
    /// A day for a week; the houses move evenly between whole days.
    DayForWeek,
    DayForWeekSolarArc,
    /// A tropical month for a tropical year.
    MonthForYear,
    /// A day for a year; the midheaven goes by the arc of the Sun.
    DayForYearSolarArc,
    /// The moment when the midheaven has passed the arc of the Sun, a day for a year.
    MidheavenBySun,
    /// The slow progression of the Saint Petersburg academy: a day and a degree of the midheaven
    /// for a year.
    SpbaaSlow,
    /// The fast one: a day for twelve days, 30.02 degrees of the midheaven for a year.
    SpbaaFast,
    /// 18.6 days for a year.
    Karmic,
    /// 9 days for a year.
    KarmicNine,
    /// A true solar day for a tropical year.
    Goloushkin,
}

/// Sotis uses two lengths of the tropical month.
const MONTH_OF_DAYS: f64 = 27.321_582_1;
/// Sotis slows the planets of the slow progression by the round number.
const SLOW_DAYS: f64 = 365.0;
const FAST_DAYS: f64 = 12.0;
const FAST_DEGREES: f64 = 30.02;

enum HousesBy {
    /// Evenly between the houses of whole days.
    Days,
    SolarArc,
    /// A degree of the midheaven for a day.
    Degree,
}

pub(crate) fn fixed(
    ephemeris: &Ephemeris,
    request: &Request,
    base: &Base,
    way: ProgressionWay,
) -> Result<Chart, KindError> {
    use ProgressionWay as Way;
    let shifted = |ratio, houses| shifted(ephemeris, request, base, ratio, houses);
    match way {
        Way::DayForMonth => shifted(1.0 / MONTH_OF_DAYS, HousesBy::Degree),
        Way::DayForMonthSolarArc => shifted(1.0 / MONTH_OF_DAYS, HousesBy::SolarArc),
        Way::DayForWeek => shifted(1.0 / 7.0, HousesBy::Days),
        Way::DayForWeekSolarArc => shifted(1.0 / 7.0, HousesBy::SolarArc),
        Way::MonthForYear => shifted(Period::TropicalMonth.days() / TROPICAL_YEAR, HousesBy::Days),
        Way::DayForYearSolarArc => shifted(1.0 / TROPICAL_YEAR, HousesBy::SolarArc),
        Way::MidheavenBySun => midheaven_by_sun(ephemeris, request, base),
        Way::SpbaaSlow => {
            let years = (request.event.jd_ut - base.moment()) / TROPICAL_YEAR;
            by_midheaven(
                ephemeris,
                request,
                base,
                1.0 / TROPICAL_YEAR,
                years,
                1.0 / SLOW_DAYS,
            )
        }
        Way::SpbaaFast => {
            // The planets are counted from the moment of the base chart, the degrees from the
            // entered one.
            let years = (request.event.jd_ut - base.event.jd_ut) / TROPICAL_YEAR;
            let ratio = 1.0 / FAST_DAYS;
            by_midheaven(ephemeris, request, base, ratio, FAST_DEGREES * years, ratio)
        }
        Way::Karmic => karmic(ephemeris, request, base, 18.6),
        Way::KarmicNine => karmic(ephemeris, request, base, 9.0),
        Way::Goloushkin => {
            unreachable!("the caller turns it into a true day for a tropical year")
        }
    }
}

fn karmic(
    ephemeris: &Ephemeris,
    request: &Request,
    base: &Base,
    days: f64,
) -> Result<Chart, KindError> {
    let ratio = days / TROPICAL_YEAR;
    let years = (request.event.jd_ut - base.moment()) / TROPICAL_YEAR;
    by_midheaven(ephemeris, request, base, ratio, years, ratio)
}

fn put_houses(chart: &mut Chart, houses: Houses) {
    chart.houses = houses;
    chart.move_fortune();
    chart.refresh();
}

/// The planets of `ratio` days after birth for a day of life. Their speeds stay as they are.
fn shifted(
    ephemeris: &Ephemeris,
    request: &Request,
    base: &Base,
    ratio: f64,
    houses: HousesBy,
) -> Result<Chart, KindError> {
    let start = base.moment();
    let sign = if request.converse { -1.0 } else { 1.0 };
    let days = sign * (request.event.jd_ut - start) * ratio;
    let input = ChartInput {
        jd_ut: start + days,
        ..request.event
    };
    let mut chart = calculate(ephemeris, input, request.settings)?;
    let houses = match houses {
        HousesBy::Days => between_days(ephemeris, request, start, days)?,
        HousesBy::SolarArc => {
            let arc = solar_arc(ephemeris, request, base, days)?;
            turned_houses(ephemeris, request, start, arc, start)?
        }
        HousesBy::Degree => turned_houses(ephemeris, request, start, days, start + days / 360.0)?,
    };
    put_houses(&mut chart, houses);
    Ok(chart)
}

/// Every cusp goes evenly between its places at whole days after birth.
pub(crate) fn between_days(
    ephemeris: &Ephemeris,
    request: &Request,
    start: f64,
    days: f64,
) -> Result<Houses, KindError> {
    let session = ephemeris.session(request.event, request.settings)?;
    let at = |days: f64| {
        let input = ChartInput {
            jd_ut: start + days,
            ..request.event
        };
        session.houses(input, request.settings.house_system)
    };
    let whole = days.trunc();
    let (from, to) = (at(whole)?, at(whole + 1.0)?);
    let between = |a: f64, b: f64| norm360(a + difference(b, a).abs() * (days - whole));
    let mut cusps = from.cusps;
    for (cusp, next) in cusps.iter_mut().zip(to.cusps) {
        *cusp = between(*cusp, next);
    }
    // The system of the chart itself: a day around it changes nothing.
    Ok(Houses {
        cusps,
        ascendant: between(from.ascendant, to.ascendant),
        midheaven: between(from.midheaven, to.midheaven),
        ..from
    })
}

/// How far the Sun goes in so many days after birth, always forward.
fn solar_arc(
    ephemeris: &Ephemeris,
    request: &Request,
    base: &Base,
    days: f64,
) -> Result<f64, KindError> {
    let sun = |jd_ut: f64, place: ChartInput| {
        let session = ephemeris.session(ChartInput { jd_ut, ..place }, request.settings)?;
        session.longitude(Body::Sun, jd_ut)
    };
    let start = base.moment();
    let (from, to) = (
        sun(start, base.event)?.0,
        sun(start + days, request.event)?.0,
    );
    Ok(norm360(to - from))
}

/// Houses of the place of the event after the midheaven has gone by an arc from the birth.
fn turned_houses(
    ephemeris: &Ephemeris,
    request: &Request,
    start: f64,
    arc: f64,
    guess: f64,
) -> Result<Houses, KindError> {
    let system = request.settings.house_system;
    let session = ephemeris.session(request.event, request.settings)?;
    let at = |jd_ut| ChartInput {
        jd_ut,
        ..request.event
    };
    let from = session.houses(at(start), system)?.midheaven;
    midheaven_at(&session, system, at(guess), norm360(from + arc))
}

/// The whole chart of the moment when the midheaven has passed as much as the Sun does in a day
/// for a year. Sotis gives such a chart no converse variant.
fn midheaven_by_sun(
    ephemeris: &Ephemeris,
    request: &Request,
    base: &Base,
) -> Result<Chart, KindError> {
    let start = base.moment();
    let days = (request.event.jd_ut - start) / TROPICAL_YEAR;
    let arc = solar_arc(ephemeris, request, base, days)?;
    let from = ChartInput {
        jd_ut: start,
        ..request.event
    };
    let jd_ut = {
        let session = ephemeris.session(from, request.settings)?;
        let system = request.settings.house_system;
        let target = norm360(session.houses(from, system)?.midheaven + arc);
        midheaven_moment(&session, system, from, target)?
    };
    let input = ChartInput { jd_ut, ..from };
    let mut chart = calculate(ephemeris, input, request.settings)?;
    slow_down(&mut chart, DAYS_PER_DEGREE / TROPICAL_YEAR);
    chart.refresh_aspects();
    Ok(chart)
}

/// The planets of `ratio` days for a day of life; the midheaven of the base chart goes by so many
/// degrees, and the houses are those of its place. There is no converse variant.
fn by_midheaven(
    ephemeris: &Ephemeris,
    request: &Request,
    base: &Base,
    ratio: f64,
    degrees: f64,
    slowness: f64,
) -> Result<Chart, KindError> {
    let start = base.moment();
    let input = ChartInput {
        jd_ut: start + (request.event.jd_ut - start) * ratio,
        ..request.event
    };
    let mut chart = calculate(ephemeris, input, request.settings)?;
    let houses = {
        let home = base.event;
        let system = request.settings.house_system;
        let session = ephemeris.session(home, request.settings)?;
        let target = norm360(session.houses(home, system)?.midheaven + degrees);
        let guess = ChartInput {
            jd_ut: home.jd_ut + degrees * DAYS_PER_DEGREE,
            ..home
        };
        midheaven_at(&session, system, guess, target)?
    };
    slow_down(&mut chart, slowness);
    put_houses(&mut chart, houses);
    Ok(chart)
}

/// The whole chart of the moment when the midheaven has gone by `degrees` for every `life` days.
pub(crate) fn by_arc(
    ephemeris: &Ephemeris,
    request: &Request,
    base: &Base,
    degrees: f64,
    life: f64,
) -> Result<Chart, KindError> {
    if !(degrees.is_finite() && degrees > 0.0 && life.is_finite() && life > 0.0) {
        return Err(KindError::BadNumbers);
    }
    let sign = if request.converse { -1.0 } else { 1.0 };
    let start = base.moment();
    let arc = sign * (request.event.jd_ut - start) / life * degrees;
    let jd_ut = {
        // The arc is counted from the midheaven of the birth, the moment is looked for at the
        // place of the event.
        let home = ChartInput {
            jd_ut: start,
            ..base.event
        };
        let system = request.settings.house_system;
        let session = ephemeris.session(request.event, request.settings)?;
        let target = norm360(session.houses(home, system)?.midheaven + arc);
        let guess = ChartInput {
            jd_ut: start + arc * DAYS_PER_DEGREE,
            ..request.event
        };
        midheaven_moment(&session, system, guess, target)?
    };
    let input = ChartInput {
        jd_ut,
        ..request.event
    };
    let mut chart = calculate(ephemeris, input, request.settings)?;
    slow_down(&mut chart, 1.0 / life);
    chart.refresh_aspects();
    Ok(chart)
}
