use serde::{Deserialize, Serialize};

use crate::settings::AspectOrbs;
use crate::{Body, Chart, Houses, OrbRule, OrbScheme, Position, Settings, norm360, separation};

/// Degrees per day, the speed Sotis gives to house cusps.
pub(crate) const CUSP_SPEED: f64 = 360.985_647;
/// Objects of equal speed keep their distance; rounding must not look like motion.
const STILL: f64 = 1e-11;

/// How long, in days, each object moves to tell applying from separating.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Steps {
    first: f64,
    second: f64,
}

impl Steps {
    pub const BOTH: Self = Self {
        first: 5.0 / 86400.0,
        second: 5.0 / 86400.0,
    };
    /// A chart of a moment of a life against a chart that stands still.
    pub const FIRST_ONLY: Self = Self {
        first: 1.0 / 86400.0,
        second: 0.0,
    };
}

pub(crate) struct Rules<'a> {
    pub orbs: &'a OrbScheme,
    pub within_signs: bool,
    pub steps: Steps,
}

/// An object with its longitude and speed.
type Mover = (PairMember, f64, f64);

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
                // 12 is for asteroids and the planets of the Hamburg school.
                Body::Lilith | Body::Selena => 11,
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
pub fn test_aspect(settings: &Settings, a: Mover, b: Mover) -> Option<Aspect> {
    test(&inside(settings), a, b)
}

/// The rules inside one chart.
fn inside(settings: &Settings) -> Rules<'_> {
    Rules {
        orbs: &settings.orbs,
        within_signs: settings.major_aspects_within_signs,
        steps: Steps::BOTH,
    }
}

fn test(rules: &Rules, a: Mover, b: Mover) -> Option<Aspect> {
    let distance = separation(a.1, b.1);
    let later = separation(
        a.1 + a.2 * rules.steps.first,
        b.1 + b.2 * rules.steps.second,
    );
    let scheme = rules.orbs;
    let (row, orb, separating_limit) = scheme.aspects.iter().find_map(|row| {
        let (applying, separating) = pair_orbs(row, scheme.rule, a.0, b.0);
        let orb = (row.angle - distance).abs();
        (orb < applying).then_some((row, orb, separating))
    })?;

    let applies = (row.angle - later).abs() < orb - STILL;
    if !applies && orb > separating_limit {
        return None;
    }
    if rules.within_signs && row.angle % 30.0 == 0.0 {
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

fn bodies(positions: &[Position]) -> Vec<Mover> {
    positions
        .iter()
        .map(|p| (PairMember::Body(p.body), p.longitude, p.speed))
        .collect()
}

fn cusps(houses: &Houses) -> Vec<Mover> {
    if !houses.exist {
        return Vec::new();
    }
    let cusps = (1..).zip(&houses.cusps);
    cusps
        .map(|(n, &cusp)| (PairMember::Cusp(n), cusp, CUSP_SPEED))
        .collect()
}

fn to_cusps(rules: &Rules, bodies: &[Mover], houses: &Houses) -> Vec<Aspect> {
    let cusps = cusps(houses);
    let pairs = bodies
        .iter()
        .flat_map(|a| cusps.iter().map(move |b| (*a, *b)));
    pairs.filter_map(|(a, b)| test(rules, a, b)).collect()
}

pub(crate) fn find(positions: &[Position], houses: &Houses, settings: &Settings) -> Vec<Aspect> {
    let rules = inside(settings);
    let bodies = bodies(positions);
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
                found.extend(test(&rules, a, b));
            }
        }
    }
    found.extend(to_cusps(&rules, &bodies, houses));
    found
}

/// Every object of one chart against every object and cusp of another.
pub(crate) fn cross(rules: &Rules, first: &Chart, second: &Chart) -> Vec<Aspect> {
    let (from, to) = (bodies(&first.positions), bodies(&second.positions));
    let pairs = from.iter().flat_map(|a| to.iter().map(move |b| (*a, *b)));
    let mut found: Vec<_> = pairs.filter_map(|(a, b)| test(rules, a, b)).collect();
    found.extend(to_cusps(rules, &from, &second.houses));
    found
}

/// Every cusp of one chart against every object and cusp of another.
pub(crate) fn cross_from_cusps(rules: &Rules, first: &Chart, second: &Chart) -> Vec<Aspect> {
    let from = cusps(&first.houses);
    let mut to = bodies(&second.positions);
    to.extend(cusps(&second.houses));
    let pairs = from.iter().flat_map(|a| to.iter().map(move |b| (*a, *b)));
    pairs.filter_map(|(a, b)| test(rules, a, b)).collect()
}
