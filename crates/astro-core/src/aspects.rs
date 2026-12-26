use serde::{Deserialize, Serialize};

use crate::settings::AspectOrbs;
use crate::{Body, OrbRule, Position, Settings, norm360, separation};

/// Degrees per day, the speed Sotis gives to house cusps.
pub(crate) const CUSP_SPEED: f64 = 360.985_647;
/// Both objects move for five seconds to tell applying from separating.
const MOTION_STEP_DAYS: f64 = 5.0 / 86400.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Motion {
    Applying,
    Separating,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PairMember {
    Body(Body),
    /// House cusp, 1..=12.
    Cusp(u8),
}

impl PairMember {
    fn orb_slot(self) -> usize {
        match self {
            Self::Body(body) => match body {
                Body::Sun => 0,
                Body::Moon => 1,
                Body::Mercury => 2,
                Body::Venus => 3,
                Body::Mars => 4,
                Body::Jupiter => 5,
                Body::Saturn => 6,
                Body::Uranus => 7,
                Body::Neptune => 8,
                Body::Pluto => 9,
                Body::NorthNode | Body::SouthNode => 10,
                Body::Lilith => 12,
                Body::Fortune => 15,
            },
            Self::Cusp(1 | 4 | 7 | 10) => 13,
            Self::Cusp(_) => 14,
        }
    }

    fn is_cusp(self) -> bool {
        matches!(self, Self::Cusp(_))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Aspect {
    pub first: PairMember,
    pub second: PairMember,
    /// The exact angle of the aspect.
    pub angle: f64,
    /// Distance from the exact angle, in degrees.
    pub orb: f64,
    pub motion: Motion,
    /// The orb is below one degree.
    pub exact: bool,
}

/// The applying and separating orb of a pair. A house cusp always takes the smaller orb.
pub fn pair_orbs(orbs: &AspectOrbs, rule: OrbRule, a: PairMember, b: PairMember) -> (f64, f64) {
    let rule = if a.is_cusp() || b.is_cusp() {
        OrbRule::Smaller
    } else {
        rule
    };
    let (i, j) = (a.orb_slot(), b.orb_slot());
    let combine = |t: &[f64]| match rule {
        OrbRule::HalfSum => (t[i] + t[j]) / 2.0,
        OrbRule::Larger => t[i].max(t[j]),
        OrbRule::Smaller => t[i].min(t[j]),
    };
    (combine(&orbs.applying), combine(&orbs.separating))
}

/// Returns the first aspect of the scheme formed by two moving points (longitude, speed).
pub fn test_aspect(
    settings: &Settings,
    a: (PairMember, f64, f64),
    b: (PairMember, f64, f64),
) -> Option<Aspect> {
    let distance = separation(a.1, b.1);
    let later = separation(a.1 + a.2 * MOTION_STEP_DAYS, b.1 + b.2 * MOTION_STEP_DAYS);
    let scheme = &settings.orbs;
    let (row, orb, separating_limit) = scheme.aspects.iter().find_map(|row| {
        let (applying, separating) = pair_orbs(row, scheme.rule, a.0, b.0);
        let orb = (row.angle - distance).abs();
        (orb < applying).then_some((row, orb, separating))
    })?;

    let applies = (row.angle - later).abs() < orb;
    if !applies && orb > separating_limit {
        return None;
    }
    if settings.major_aspects_within_signs && row.angle % 30.0 == 0.0 {
        let sign = |x: f64| (norm360(x) / 30.0).floor() * 30.0;
        if separation(sign(a.1), sign(b.1)) != row.angle {
            return None;
        }
    }
    Some(Aspect {
        first: a.0,
        second: b.0,
        angle: row.angle,
        orb,
        motion: if applies {
            Motion::Applying
        } else {
            Motion::Separating
        },
        exact: orb < 1.0,
    })
}

pub(crate) fn find(positions: &[Position], cusps: &[f64; 12], settings: &Settings) -> Vec<Aspect> {
    let bodies: Vec<_> = positions
        .iter()
        .map(|p| (PairMember::Body(p.body), p.longitude, p.speed))
        .collect();
    let mut found = Vec::new();
    for (i, &a) in bodies.iter().enumerate() {
        for &b in &bodies[i + 1..] {
            // The nodes are always opposite; that is not an aspect.
            if (a.0, b.0)
                != (
                    PairMember::Body(Body::NorthNode),
                    PairMember::Body(Body::SouthNode),
                )
            {
                found.extend(test_aspect(settings, a, b));
            }
        }
    }
    for &a in &bodies {
        for (n, &cusp) in cusps.iter().enumerate() {
            let b = (PairMember::Cusp(n as u8 + 1), cusp, CUSP_SPEED);
            found.extend(test_aspect(settings, a, b));
        }
    }
    found
}
