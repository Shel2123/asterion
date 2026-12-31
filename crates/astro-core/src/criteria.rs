//! Conditions of the search in the database. The rules repeat those of Sotis.

use serde::{Deserialize, Serialize};

use crate::{Chart, PairMember, separation};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Condition {
    /// Signs are 0 for Aries to 11 for Pisces.
    InSign {
        object: PairMember,
        signs: Vec<u8>,
        absent: bool,
    },
    /// Houses are 1..=12.
    InHouse {
        object: PairMember,
        houses: Vec<u8>,
        absent: bool,
    },
    /// The degree is 0..360: 0 means the first degree of Aries, from 0°00′ to 0°59′59″.
    InDegree { object: PairMember, degree: u16 },
    Motion {
        object: PairMember,
        retrograde: bool,
    },
    /// An angle from the list, closer than the orb. The orbs of the chart play no part.
    Aspect {
        first: PairMember,
        second: PairMember,
        angles: Vec<f64>,
        orb: f64,
        absent: bool,
    },
}

/// Longitude, house and speed.
fn place(chart: &Chart, object: PairMember) -> Option<(f64, u8, f64)> {
    match object {
        PairMember::Body(body) => chart
            .position(body)
            .map(|p| (p.longitude, p.house, p.speed)),
        PairMember::Cusp(n) => {
            if !chart.houses.exist {
                return None;
            }
            let cusp = chart.houses.cusps.get(usize::from(n).checked_sub(1)?)?;
            Some((*cusp, n, crate::aspects::CUSP_SPEED))
        }
    }
}

impl Condition {
    /// An object that the chart does not have satisfies nothing, not even "absent".
    pub fn holds(&self, chart: &Chart) -> bool {
        self.check(chart).unwrap_or(false)
    }

    fn check(&self, chart: &Chart) -> Option<bool> {
        Some(match self {
            Self::InSign {
                object,
                signs,
                absent,
            } => {
                let sign = (place(chart, *object)?.0 / 30.0) as u8;
                signs.contains(&sign) != *absent
            }
            Self::InHouse {
                object,
                houses,
                absent,
            } => houses.contains(&place(chart, *object)?.1) != *absent,
            Self::InDegree { object, degree } => place(chart, *object)?.0 as u16 == *degree,
            Self::Motion { object, retrograde } => (place(chart, *object)?.2 < 0.0) == *retrograde,
            Self::Aspect {
                first,
                second,
                angles,
                orb,
                absent,
            } => {
                let distance = separation(place(chart, *first)?.0, place(chart, *second)?.0);
                angles.iter().any(|a| (a - distance).abs() < *orb) != *absent
            }
        })
    }
}
