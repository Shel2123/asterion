use serde::{Deserialize, Serialize};

use crate::Body::{self, Jupiter, Mars, Mercury, Moon, Saturn, Sun, Venus};
use crate::{Position, norm360};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dignity {
    Domicile,
    Exaltation,
    Triplicity,
    Term,
    Face,
    Detriment,
    Fall,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dignities {
    pub body: Body,
    pub held: Vec<Dignity>,
}

// Each table starts with Aries.
const DOMICILE: [Body; 12] = [
    Mars, Venus, Mercury, Moon, Sun, Mercury, Venus, Mars, Jupiter, Saturn, Saturn, Jupiter,
];
const EXALTATION: [Option<Body>; 12] = [
    Some(Sun),
    Some(Moon),
    None,
    Some(Jupiter),
    None,
    Some(Mercury),
    Some(Saturn),
    None,
    None,
    Some(Mars),
    None,
    Some(Venus),
];
const TRIPLICITY_DAY: [Body; 4] = [Sun, Venus, Saturn, Mars];
const TRIPLICITY_NIGHT: [Body; 4] = [Jupiter, Moon, Mercury, Mars];
/// Rulers of the 36 decans follow one descending order that starts with Mars.
const FACES: [Body; 7] = [Mars, Sun, Venus, Mercury, Moon, Saturn, Jupiter];
/// Ruler and the degree where its term ends.
const TERMS: [[(Body, f64); 5]; 12] = [
    [
        (Jupiter, 6.0),
        (Venus, 14.0),
        (Mercury, 21.0),
        (Mars, 26.0),
        (Saturn, 30.0),
    ],
    [
        (Venus, 8.0),
        (Mercury, 15.0),
        (Jupiter, 22.0),
        (Saturn, 26.0),
        (Mars, 30.0),
    ],
    [
        (Mercury, 7.0),
        (Jupiter, 14.0),
        (Venus, 21.0),
        (Saturn, 25.0),
        (Mars, 30.0),
    ],
    [
        (Mars, 6.0),
        (Jupiter, 13.0),
        (Mercury, 20.0),
        (Venus, 27.0),
        (Saturn, 30.0),
    ],
    [
        (Saturn, 6.0),
        (Mercury, 13.0),
        (Venus, 19.0),
        (Jupiter, 25.0),
        (Mars, 30.0),
    ],
    [
        (Mercury, 7.0),
        (Venus, 13.0),
        (Jupiter, 18.0),
        (Saturn, 24.0),
        (Mars, 30.0),
    ],
    [
        (Saturn, 6.0),
        (Venus, 11.0),
        (Jupiter, 19.0),
        (Mercury, 24.0),
        (Mars, 30.0),
    ],
    [
        (Mars, 6.0),
        (Jupiter, 14.0),
        (Venus, 21.0),
        (Mercury, 27.0),
        (Saturn, 30.0),
    ],
    [
        (Jupiter, 8.0),
        (Venus, 14.0),
        (Mercury, 19.0),
        (Saturn, 25.0),
        (Mars, 30.0),
    ],
    [
        (Venus, 6.0),
        (Mercury, 12.0),
        (Jupiter, 19.0),
        (Mars, 25.0),
        (Saturn, 30.0),
    ],
    [
        (Saturn, 6.0),
        (Mercury, 12.0),
        (Venus, 20.0),
        (Jupiter, 25.0),
        (Mars, 30.0),
    ],
    [
        (Venus, 8.0),
        (Jupiter, 14.0),
        (Mercury, 20.0),
        (Mars, 26.0),
        (Saturn, 30.0),
    ],
];

/// Essential dignities and debilities of a classical planet at a longitude.
pub fn dignities(body: Body, longitude: f64, day: bool) -> Vec<Dignity> {
    let longitude = norm360(longitude);
    let sign = (longitude / 30.0) as usize;
    let degree = longitude - sign as f64 * 30.0;
    let opposite = (sign + 6) % 12;
    let triplicity = if day {
        TRIPLICITY_DAY
    } else {
        TRIPLICITY_NIGHT
    };
    let term = TERMS[sign].iter().find(|t| degree < t.1).map(|t| t.0);

    [
        (Dignity::Domicile, DOMICILE[sign] == body),
        (Dignity::Exaltation, EXALTATION[sign] == Some(body)),
        (Dignity::Triplicity, triplicity[sign % 4] == body),
        (Dignity::Term, term == Some(body)),
        (
            Dignity::Face,
            FACES[(longitude / 10.0) as usize % 7] == body,
        ),
        (Dignity::Detriment, DOMICILE[opposite] == body),
        (Dignity::Fall, EXALTATION[opposite] == Some(body)),
    ]
    .into_iter()
    .filter_map(|(d, holds)| holds.then_some(d))
    .collect()
}

pub(crate) fn table(positions: &[Position], day: bool) -> Vec<Dignities> {
    positions
        .iter()
        .filter(|p| Body::CLASSICAL.contains(&p.body))
        .map(|p| Dignities {
            body: p.body,
            held: dignities(p.body, p.longitude, day),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tables as stored in Sotis, planets numbered from the Sun to Saturn.
    #[test]
    fn tables_match_sotis() {
        let number = |b: Body| Body::CLASSICAL.iter().position(|c| *c == b).unwrap() as i32;
        let detriment = [3, 4, 5, 6, 6, 5, 4, 3, 2, 1, 0, 2];
        let fall = [6, -1, -1, 4, -1, 3, 0, 1, -1, 5, -1, 2];
        let faces = [
            [4, 0, 3],
            [2, 1, 6],
            [5, 4, 0],
            [3, 2, 1],
            [6, 5, 4],
            [0, 3, 2],
            [1, 6, 5],
            [4, 0, 3],
            [2, 1, 6],
            [5, 4, 0],
            [3, 2, 1],
            [6, 5, 4],
        ];
        for sign in 0..12 {
            assert_eq!(number(DOMICILE[(sign + 6) % 12]), detriment[sign]);
            assert_eq!(EXALTATION[(sign + 6) % 12].map_or(-1, number), fall[sign]);
            for decan in 0..3 {
                assert_eq!(number(FACES[(sign * 3 + decan) % 7]), faces[sign][decan]);
            }
        }
    }

    #[test]
    fn term_changes_exactly_on_its_degree() {
        assert!(dignities(Jupiter, 5.9999, true).contains(&Dignity::Term));
        assert!(!dignities(Jupiter, 6.0, true).contains(&Dignity::Term));
        assert!(dignities(Venus, 6.0, true).contains(&Dignity::Term));
    }

    #[test]
    fn triplicity_depends_on_day_and_night() {
        assert!(dignities(Sun, 1.0, true).contains(&Dignity::Triplicity));
        assert!(!dignities(Sun, 1.0, false).contains(&Dignity::Triplicity));
        assert!(dignities(Jupiter, 1.0, false).contains(&Dignity::Triplicity));
    }
}
