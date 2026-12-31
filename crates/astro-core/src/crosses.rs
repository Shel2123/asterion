//! How many planets stand in every sign, and so in every element and cross. The rules are those of
//! the table of Sotis.

use crate::Chart;

/// The Sun, the Moon and the other planets up to Pluto stand first among the positions.
const PLANETS: usize = 10;
const CLASSICAL: usize = 7;
const LIGHTS: usize = 2;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SignCount {
    /// All ten planets, and the angles when they are asked for.
    pub all: u32,
    pub classical: u32,
    pub lights: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crosses {
    /// From Aries. The place divided by four leaves the element, fire first; divided by three, the
    /// cross, cardinal first.
    pub signs: Vec<SignCount>,
    /// Signs whose element and cross both have the most, from 0.
    pub leading: Vec<u32>,
}

pub fn crosses(chart: &Chart, with_angles: bool) -> Crosses {
    let mut signs = vec![SignCount::default(); 12];
    for (place, position) in chart.positions.iter().take(PLANETS).enumerate() {
        let count = &mut signs[sign(position.longitude)];
        count.all += 1;
        count.classical += u32::from(place < CLASSICAL);
        count.lights += u32::from(place < LIGHTS);
    }
    if with_angles {
        for angle in [chart.houses.ascendant, chart.houses.midheaven] {
            signs[sign(angle)].all += 1;
        }
    }
    let leading = leading(&signs);
    Crosses { signs, leading }
}

fn sign(longitude: f64) -> usize {
    (longitude / 30.0) as usize % 12
}

fn leading(signs: &[SignCount]) -> Vec<u32> {
    let sum = |step: usize, rest: usize| -> u32 {
        signs.iter().skip(rest).step_by(step).map(|s| s.all).sum()
    };
    let most = |step| (0..step).map(|rest| sum(step, rest)).max();
    let (element, cross) = (most(4), most(3));
    (0..12_u32)
        .filter(|&s| {
            let s = s as usize;
            Some(sum(4, s % 4)) == element && Some(sum(3, s % 3)) == cross
        })
        .collect()
}
