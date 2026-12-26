use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::{AmbiguousOffset, Offset};
use serde::{Deserialize, Serialize};

use crate::Zones;

const UNIX_EPOCH_JD: f64 = 2_440_587.5;
/// Before this year the bundled calendar would silently differ from the Julian one.
const FIRST_YEAR: i16 = 1583;
const MAX_OFFSET: i32 = 18 * 3600;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TimeError {
    #[error("unknown time zone: {0}")]
    UnknownZone(String),
    #[error("the date or time does not exist")]
    BadDate,
    #[error("dates before 1583 are not supported")]
    TooEarly,
    #[error("the UTC offset is out of range")]
    BadOffset,
}

/// Date and time as shown on a clock, Gregorian calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Civil {
    pub year: i16,
    pub month: i8,
    pub day: i8,
    pub hour: i8,
    pub minute: i8,
    pub second: i8,
}

impl Civil {
    fn to_jiff(self) -> Result<DateTime, TimeError> {
        if self.year < FIRST_YEAR {
            return Err(TimeError::TooEarly);
        }
        DateTime::new(
            self.year,
            self.month,
            self.day,
            self.hour,
            self.minute,
            self.second,
            0,
        )
        .map_err(|_| TimeError::BadDate)
    }
}

/// An instant together with the offset that was applied to get it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Moment {
    pub jd_ut: f64,
    /// Seconds east of UTC.
    pub offset_seconds: i32,
}

/// What a clock reading means in a zone. The program never chooses for the user.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LocalResolution {
    Unique(Moment),
    /// The hour happened twice; `first` is the earlier instant.
    Repeated {
        first: Moment,
        second: Moment,
    },
    /// The clock jumped over this reading.
    Skipped {
        offset_before: i32,
        offset_after: i32,
    },
}

/// The instant of a clock reading with a known offset.
pub fn jd_of(local: Civil, offset_seconds: i32) -> Result<Moment, TimeError> {
    if offset_seconds.abs() > MAX_OFFSET {
        return Err(TimeError::BadOffset);
    }
    let offset = Offset::from_seconds(offset_seconds).map_err(|_| TimeError::BadOffset)?;
    let instant = offset
        .to_timestamp(local.to_jiff()?)
        .map_err(|_| TimeError::BadDate)?;
    Ok(Moment {
        jd_ut: instant.as_second() as f64 / 86400.0 + UNIX_EPOCH_JD,
        offset_seconds,
    })
}

fn timestamp(jd_ut: f64) -> Result<Timestamp, TimeError> {
    let seconds = (jd_ut - UNIX_EPOCH_JD) * 86400.0;
    if !seconds.is_finite() {
        return Err(TimeError::BadDate);
    }
    Timestamp::from_second(seconds.round() as i64).map_err(|_| TimeError::BadDate)
}

/// The clock reading at an instant, rounded to a second.
pub fn civil_at(moment: Moment) -> Result<Civil, TimeError> {
    if moment.offset_seconds.abs() > MAX_OFFSET {
        return Err(TimeError::BadOffset);
    }
    let offset = Offset::from_seconds(moment.offset_seconds).map_err(|_| TimeError::BadOffset)?;
    let t = offset.to_datetime(timestamp(moment.jd_ut)?);
    if t.year() < FIRST_YEAR {
        return Err(TimeError::TooEarly);
    }
    Ok(Civil {
        year: t.year(),
        month: t.month(),
        day: t.day(),
        hour: t.hour(),
        minute: t.minute(),
        second: t.second(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeUnit {
    Second,
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Year,
}

impl Zones {
    /// The clock of a place at an instant. Without a zone the offset stays as it is.
    pub fn clock_at(
        &self,
        jd_ut: f64,
        zone: Option<&str>,
        offset_seconds: i32,
    ) -> Result<(Civil, i32), TimeError> {
        let offset_seconds = match zone {
            Some(zone) => self.offset_at(zone, jd_ut)?,
            None => offset_seconds,
        };
        let moment = Moment {
            jd_ut,
            offset_seconds,
        };
        Ok((civil_at(moment)?, offset_seconds))
    }

    /// Moves a local time. Seconds, minutes and hours are real time. Days and longer units keep
    /// the clock reading, and a day that the month does not have becomes its last day.
    pub fn shift(
        &self,
        local: Civil,
        offset_seconds: i32,
        zone: Option<&str>,
        unit: TimeUnit,
        amount: i32,
    ) -> Result<(Civil, i32), TimeError> {
        let seconds = match unit {
            TimeUnit::Second => 1.0,
            TimeUnit::Minute => 60.0,
            TimeUnit::Hour => 3600.0,
            _ => 0.0,
        };
        if seconds > 0.0 {
            let jd = jd_of(local, offset_seconds)?.jd_ut + f64::from(amount) * seconds / 86400.0;
            return self.clock_at(jd, zone, offset_seconds);
        }
        let span = match unit {
            TimeUnit::Year => jiff::Span::new().try_years(amount),
            TimeUnit::Month => jiff::Span::new().try_months(amount),
            TimeUnit::Week => jiff::Span::new().try_weeks(amount),
            _ => jiff::Span::new().try_days(amount),
        }
        .map_err(|_| TimeError::BadDate)?;
        let moved = local
            .to_jiff()?
            .checked_add(span)
            .map_err(|_| TimeError::BadDate)?;
        let Some(zone) = zone else {
            let moved = Civil {
                year: moved.year(),
                month: moved.month(),
                day: moved.day(),
                ..local
            };
            jd_of(moved, offset_seconds)?;
            return Ok((moved, offset_seconds));
        };
        // A skipped hour moves forward and a repeated one takes the first of the two.
        let zoned = self
            .get(zone)?
            .to_ambiguous_timestamp(moved)
            .compatible()
            .map_err(|_| TimeError::BadDate)?;
        let jd = zoned.as_second() as f64 / 86400.0 + 2_440_587.5;
        self.clock_at(jd, Some(zone), offset_seconds)
    }

    pub fn resolve(&self, zone: &str, local: Civil) -> Result<LocalResolution, TimeError> {
        let with = |offset: Offset| jd_of(local, offset.seconds());
        Ok(
            match self
                .get(zone)?
                .to_ambiguous_timestamp(local.to_jiff()?)
                .offset()
            {
                AmbiguousOffset::Unambiguous { offset } => LocalResolution::Unique(with(offset)?),
                AmbiguousOffset::Fold { before, after } => LocalResolution::Repeated {
                    first: with(before)?,
                    second: with(after)?,
                },
                AmbiguousOffset::Gap { before, after } => LocalResolution::Skipped {
                    offset_before: before.seconds(),
                    offset_after: after.seconds(),
                },
            },
        )
    }

    /// Offset in force at an instant. Always unambiguous.
    pub fn offset_at(&self, zone: &str, jd_ut: f64) -> Result<i32, TimeError> {
        Ok(self.get(zone)?.to_offset(timestamp(jd_ut)?).seconds())
    }
}
