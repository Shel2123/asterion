use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HouseSystem {
    Placidus,
    Koch,
    Porphyry,
    Regiomontanus,
    Campanus,
    Equal,
    /// Equal houses, the tenth one starts at the midheaven.
    EqualMidheaven,
    WholeSign,
    Alcabitius,
    Topocentric,
    Morinus,
    Meridian,
    Horizontal,
}

impl HouseSystem {
    pub(crate) fn code(self) -> u8 {
        match self {
            Self::Placidus => b'P',
            Self::Koch => b'K',
            Self::Porphyry => b'O',
            Self::Regiomontanus => b'R',
            Self::Campanus => b'C',
            Self::Equal => b'A',
            Self::EqualMidheaven => b'D',
            Self::WholeSign => b'W',
            Self::Alcabitius => b'B',
            Self::Topocentric => b'T',
            Self::Morinus => b'M',
            Self::Meridian => b'X',
            Self::Horizontal => b'H',
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeKind {
    True,
    Mean,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LilithKind {
    Mean,
    Osculating,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Zodiac {
    Tropical,
    /// Swiss Ephemeris ayanamsa number.
    Sidereal(i32),
}

/// How the orbs of two objects combine into the orb of the pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrbRule {
    HalfSum,
    Larger,
    Smaller,
}

/// 0–9 Sun to Pluto, 10 nodes, 11 Lilith and Selena, 12 asteroids, 13 angular cusps, 14 other
/// cusps, 15 other points.
pub const ORB_SLOTS: usize = 16;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AspectOrbs {
    pub angle: f64,
    pub applying: [f64; ORB_SLOTS],
    pub separating: [f64; ORB_SLOTS],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrbScheme {
    pub name: String,
    pub rule: OrbRule,
    /// Only enabled aspects, in the order in which a pair is tested.
    pub aspects: Vec<AspectOrbs>,
}

impl OrbScheme {
    /// The natal scheme of the Moscow Academy of Astrology, the default in Sotis.
    pub fn natal_maa() -> Self {
        // Sun, Moon, Mercury–Mars, Jupiter, Saturn, Uranus–slot 12, cusps (13, 14), slot 15.
        let row = |angle, sun, moon, inner, jupiter, saturn, outer, cusps, other| {
            let mut o = [outer; ORB_SLOTS];
            o[0] = sun;
            o[1] = moon;
            o[2..5].fill(inner);
            o[5] = jupiter;
            o[6] = saturn;
            o[13..15].fill(cusps);
            o[15] = other;
            AspectOrbs {
                angle,
                applying: o,
                separating: o,
            }
        };
        let minor = |angle| row(angle, 1.5, 1.0, 1.0, 1.0, 1.0, 1.0, 1.5, 1.0);
        let mut conjunction = row(0.0, 17.0, 12.0, 5.0, 8.0, 8.0, 5.0, 5.0, 5.0);
        conjunction.separating[0] = 15.0;
        Self {
            name: "Natal (maa)".into(),
            rule: OrbRule::Larger,
            aspects: vec![
                conjunction,
                minor(30.0),
                minor(36.0),
                minor(40.0),
                minor(45.0),
                row(60.0, 6.0, 5.5, 5.0, 5.0, 5.0, 5.0, 5.0, 5.0),
                row(72.0, 4.0, 3.0, 2.0, 2.0, 2.0, 2.0, 4.0, 2.0),
                minor(80.0),
                row(90.0, 8.0, 7.5, 5.0, 7.0, 6.5, 5.0, 5.0, 5.0),
                minor(100.0),
                minor(108.0),
                row(120.0, 10.0, 8.0, 5.0, 7.0, 6.0, 5.0, 5.0, 5.0),
                minor(135.0),
                minor(144.0),
                row(150.0, 3.0, 2.5, 2.0, 2.0, 2.0, 2.0, 3.0, 2.0),
                row(180.0, 17.0, 10.0, 5.0, 9.0, 7.0, 5.0, 5.0, 5.0),
            ],
        }
    }
}

/// Everything besides the moment and the place that affects the numbers of a chart.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub topocentric: bool,
    /// Geometric positions, without light time and aberration.
    pub true_positions: bool,
    pub house_system: HouseSystem,
    pub node: NodeKind,
    pub lilith: LilithKind,
    pub zodiac: Zodiac,
    pub orbs: OrbScheme,
    /// Major aspects count only between matching signs.
    pub major_aspects_within_signs: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            topocentric: true,
            true_positions: true,
            house_system: HouseSystem::Placidus,
            node: NodeKind::True,
            lilith: LilithKind::Mean,
            zodiac: Zodiac::Tropical,
            orbs: OrbScheme::natal_maa(),
            major_aspects_within_signs: false,
        }
    }
}
