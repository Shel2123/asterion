//! "Horary analysis" of two significators: how light passes between them, and their receptions.
//! The rules repeat those of Sotis, including its oddities; see docs/stage-2-findings.md.

use serde::{Deserialize, Serialize};

use crate::{
    Body, Chart, Dignity, Ephemeris, EphemerisError, EventKind, SignEvent, dignities, sign_events,
};

/// One line of the answer, in the order of reading.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum HoraryLine {
    Event(SignEvent),
    /// The planet carries light from one significator to the other.
    Translation {
        planet: Body,
        /// Planets that may interfere.
        possible_prohibition: Vec<Body>,
    },
    /// The slower planet receives light from both significators.
    Collection {
        planet: Body,
        possible_prohibition: Vec<Body>,
    },
    /// The planet meets a significator before the significators meet.
    Prohibition(Body),
    /// The first significator turns.
    Turn(Body),
    /// The planet meets the Sun.
    Combustion(Body),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HoraryAnalysis {
    pub lines: Vec<HoraryLine>,
    /// `lines` hold long-term signs, because there is nothing within the signs.
    pub long_term: bool,
    /// Dignities of the second planet in which the first one stands.
    pub first_in_second: Vec<Dignity>,
    pub second_in_first: Vec<Dignity>,
}

/// Position of a planet at the moment of the chart.
#[derive(Debug, Clone, Copy)]
struct Planet {
    longitude: f64,
    speed: f64,
}

/// Role of a planet while the events are followed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Out,
    Free,
    Significator,
    /// Has met a significator.
    Mediator,
    /// A significator that has met a mediator.
    Engaged,
}

fn number(body: Body) -> usize {
    body as usize
}

/// The first meeting of a significator with another planet.
#[derive(Clone, Copy)]
struct Contact {
    mediator: Body,
    event: SignEvent,
}

struct Search<'a> {
    planets: &'a [Planet; 7],
    significators: [Body; 2],
    roles: [Role; 7],
    contacts: [Option<Contact>; 2],
    /// At the latest first contact the mediator was the slower planet.
    mediator_slower: bool,
    interferers: Vec<Body>,
    lines: Vec<HoraryLine>,
    prohibition: Vec<HoraryLine>,
}

impl Search<'_> {
    fn side(&self, body: Body) -> Option<usize> {
        self.significators.iter().position(|s| *s == body)
    }

    fn speed(&self, body: Body) -> f64 {
        self.planets[number(body)].speed.abs()
    }

    fn note_interferer(&mut self, body: Body) {
        if !self.interferers.contains(&body) {
            self.interferers.push(body);
        }
    }

    /// Planets with a degree between the degrees of the pair, in a sign that aspects the first.
    fn find_interferers(&mut self, first: Body, second: Body) {
        let degree = |b: Body| self.planets[number(b)].longitude % 30.0;
        let sign = |b: Body| (self.planets[number(b)].longitude / 30.0) as i32;
        let (a, b) = (degree(first), degree(second));
        let found: Vec<_> = Body::CLASSICAL
            .into_iter()
            .filter(|&p| p != first && p != second)
            .filter(|&p| (a.min(b)..=a.max(b)).contains(&degree(p)))
            .filter(|&p| {
                let signs = (sign(p) - sign(first)).abs();
                matches!(signs.min(12 - signs), 0 | 2 | 3 | 4 | 6)
            })
            .collect();
        for body in found {
            self.note_interferer(body);
        }
    }

    fn finish_with(&mut self, significator: Body, mediator: Body) {
        let possible_prohibition = self.interferers.clone();
        let collects = self.mediator_slower && self.speed(mediator) < self.speed(significator);
        self.lines.push(if collects {
            HoraryLine::Collection {
                planet: mediator,
                possible_prohibition,
            }
        } else {
            HoraryLine::Translation {
                planet: mediator,
                possible_prohibition,
            }
        });
    }

    fn engage(
        &mut self,
        side: usize,
        mediator: Body,
        event: SignEvent,
        [first, second]: [Body; 2],
    ) {
        let significator = self.significators[side];
        self.roles[number(significator)] = Role::Engaged;
        self.roles[number(mediator)] = Role::Mediator;
        self.contacts[side] = Some(Contact { mediator, event });
        self.mediator_slower = if significator == first {
            // Sotis compares the planet that is ahead after the aspect with the one behind it.
            let EventKind::Aspect { other_speed, .. } = event.kind else {
                return;
            };
            let (ahead, behind) = if event.speed >= other_speed {
                (event.speed, other_speed)
            } else {
                (other_speed, event.speed)
            };
            behind.abs() < ahead.abs()
        } else {
            self.speed(mediator) < self.speed(significator)
        };
        self.find_interferers(first, second);
    }

    /// An aspect after the chart. Returns true when the search is over.
    fn ahead(&mut self, event: SignEvent, pair: [Body; 2]) -> bool {
        use Role::{Engaged, Mediator, Out, Significator};
        let roles = pair.map(|b| self.roles[number(b)]);
        let sides = pair.map(|b| self.side(b));

        for (i, j) in [(0, 1), (1, 0)] {
            if roles[i] == Engaged && sides[j].is_some() {
                let contact = sides[i].and_then(|s| self.contacts[s]);
                if let Some(Contact {
                    mediator,
                    event: first,
                }) = contact
                {
                    self.prohibition = vec![
                        HoraryLine::Event(first),
                        HoraryLine::Event(event),
                        HoraryLine::Prohibition(mediator),
                    ];
                    self.note_interferer(mediator);
                }
                return true;
            }
        }
        for i in [0, 1] {
            if roles[i] == Engaged {
                self.roles[number(pair[i])] = Out;
                return false;
            }
        }
        if roles == [Significator; 2] {
            self.lines.push(HoraryLine::Event(event));
            self.contacts = [None; 2];
            return true;
        }
        for (i, j) in [(0, 1), (1, 0)] {
            if let (Significator, Mediator, Some(side)) = (roles[i], roles[j], sides[i]) {
                if let Some(contact) = self.contacts[1 - side] {
                    self.lines.push(HoraryLine::Event(contact.event));
                }
                self.lines.push(HoraryLine::Event(event));
                self.finish_with(pair[i], pair[j]);
                return true;
            }
        }
        for (i, j) in [(0, 1), (1, 0)] {
            if let (Significator, Some(side)) = (roles[i], sides[i]) {
                self.engage(side, pair[j], event, pair);
                return false;
            }
        }
        for body in pair {
            self.roles[number(body)] = Out;
        }
        false
    }

    /// An aspect before the chart: did the mediator leave the other significator?
    fn behind(&mut self, event: SignEvent, pair: [Body; 2]) -> bool {
        for side in [0, 1] {
            let Some(contact) = self.contacts[1 - side] else {
                continue;
            };
            let significator = self.significators[side];
            if pair.contains(&significator) && pair.contains(&contact.mediator) {
                self.lines.push(HoraryLine::Event(event));
                self.lines.push(HoraryLine::Event(contact.event));
                self.finish_with(significator, contact.mediator);
                return true;
            }
        }
        for body in pair {
            self.roles[number(body)] = Role::Out;
        }
        false
    }

    fn follow<'e>(
        &mut self,
        events: impl Iterator<Item = &'e SignEvent>,
        step: impl Fn(&mut Self, SignEvent, [Body; 2]) -> bool,
    ) {
        for event in events {
            match event.kind {
                EventKind::Enters | EventKind::Leaves => {
                    self.roles[number(event.body)] = Role::Out;
                }
                EventKind::Aspect { other, .. } => {
                    let mut pair = [event.body, other];
                    pair.sort_by_key(|b| number(*b));
                    if pair.iter().all(|b| self.roles[number(*b)] != Role::Out)
                        && step(self, *event, pair)
                    {
                        return;
                    }
                }
                EventKind::TurnsRetrograde | EventKind::TurnsDirect => {}
            }
        }
    }
}

/// The first sign that comes true after the chart, when nothing happens within the signs.
fn long_term<'e>(
    mut events: impl Iterator<Item = &'e SignEvent>,
    significators: [Body; 2],
) -> Option<HoraryLine> {
    events.find_map(|event| match event.kind {
        EventKind::TurnsRetrograde | EventKind::TurnsDirect => {
            (event.body == significators[0]).then_some(HoraryLine::Turn(event.body))
        }
        EventKind::Aspect { other, angle, .. } => {
            let pair = [event.body, other];
            if significators.iter().all(|s| pair.contains(s)) {
                Some(HoraryLine::Event(*event))
            } else if angle == 0.0 && pair.contains(&Body::Sun) {
                let planet = if event.body == Body::Sun {
                    other
                } else {
                    event.body
                };
                Some(HoraryLine::Combustion(planet))
            } else {
                None
            }
        }
        EventKind::Enters | EventKind::Leaves => None,
    })
}

/// `events` are in the order of time. The flag tells that the lines are long-term signs.
fn passage_of_light(
    events: &[SignEvent],
    now: f64,
    planets: &[Planet; 7],
    significators: [Body; 2],
) -> (Vec<HoraryLine>, bool) {
    let (past, future) = events.split_at(events.partition_point(|e| e.jd_ut <= now));
    let mut search = Search {
        planets,
        significators,
        roles: [Role::Free; 7],
        contacts: [None; 2],
        mediator_slower: false,
        interferers: Vec::new(),
        lines: Vec::new(),
        prohibition: Vec::new(),
    };
    for body in significators {
        search.roles[number(body)] = Role::Significator;
    }
    search.follow(future.iter(), Search::ahead);
    if search.contacts.iter().any(Option::is_some) {
        search.roles = [Role::Free; 7];
        search.follow(past.iter().rev(), Search::behind);
    }
    let mut lines = search.lines;
    lines.append(&mut search.prohibition);
    if !lines.is_empty() {
        return (lines, false);
    }
    (
        long_term(future.iter(), significators)
            .into_iter()
            .collect(),
        true,
    )
}

/// Follows the aspects between two of the seven classical planets.
pub fn horary_analysis(
    ephemeris: &Ephemeris,
    chart: &Chart,
    first: Body,
    second: Body,
) -> Result<HoraryAnalysis, EphemerisError> {
    let classical = |b| Body::CLASSICAL.contains(&b);
    if first == second || !classical(first) || !classical(second) {
        return Err(EphemerisError::BadInput);
    }
    let events = sign_events(ephemeris, chart.input, &chart.settings)?;
    let planets = Body::CLASSICAL.map(|body| {
        let p = chart.position(body);
        Planet {
            longitude: p.map_or(0.0, |p| p.longitude),
            speed: p.map_or(0.0, |p| p.speed),
        }
    });
    let (lines, long_term) =
        passage_of_light(&events, chart.input.jd_ut, &planets, [first, second]);
    let within = |planet: Body, ruler: Body| {
        dignities(ruler, planets[number(planet)].longitude, chart.is_day)
    };
    Ok(HoraryAnalysis {
        lines,
        long_term,
        first_in_second: within(first, second),
        second_in_first: within(second, first),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Body::{Jupiter, Mars, Mercury, Moon, Saturn, Sun, Venus};

    // Expected answers are worked out by hand from docs/stage-2-findings.md.

    const NOW: f64 = 100.0;

    /// Usual speeds. Every planet stands in the next sign and one degree further.
    fn planets() -> [Planet; 7] {
        [
            (1.0, 1.0),
            (32.0, 13.0),
            (63.0, 1.5),
            (94.0, 1.2),
            (125.0, 0.6),
            (156.0, 0.1),
            (187.0, 0.05),
        ]
        .map(|(longitude, speed)| Planet { longitude, speed })
    }

    fn aspect(jd_ut: f64, body: Body, other: Body) -> SignEvent {
        aspect_of(jd_ut, body, other, 60.0)
    }

    fn aspect_of(jd_ut: f64, body: Body, other: Body, angle: f64) -> SignEvent {
        let speed = |b| planets()[number(b)].speed;
        SignEvent {
            jd_ut,
            body,
            retrograde: false,
            speed: speed(body),
            kind: EventKind::Aspect {
                other,
                other_retrograde: false,
                other_speed: speed(other),
                angle,
            },
            longitude: 0.0,
            distance: None,
        }
    }

    fn plain(jd_ut: f64, body: Body, kind: EventKind) -> SignEvent {
        SignEvent {
            kind,
            ..aspect(jd_ut, body, body)
        }
    }

    /// Without the possible prohibitions, which have their own test.
    fn run(events: &[SignEvent], pair: [Body; 2]) -> (Vec<HoraryLine>, bool) {
        let (mut lines, long_term) = passage_of_light(events, NOW, &planets(), pair);
        for line in &mut lines {
            if let HoraryLine::Translation {
                possible_prohibition,
                ..
            }
            | HoraryLine::Collection {
                possible_prohibition,
                ..
            } = line
            {
                possible_prohibition.clear();
            }
        }
        (lines, long_term)
    }

    fn translation(planet: Body) -> HoraryLine {
        HoraryLine::Translation {
            planet,
            possible_prohibition: vec![],
        }
    }

    #[test]
    fn a_direct_aspect_ends_the_search() {
        let direct = aspect(101.0, Venus, Saturn);
        let events = [
            aspect(99.0, Moon, Venus),
            direct,
            aspect(102.0, Moon, Venus),
        ];
        for pair in [[Venus, Saturn], [Saturn, Venus]] {
            assert_eq!(run(&events, pair), (vec![HoraryLine::Event(direct)], false));
        }
    }

    #[test]
    fn the_moon_translates_light_ahead_of_the_chart() {
        let (a, b) = (aspect(101.0, Moon, Venus), aspect(102.0, Moon, Saturn));
        let expected = vec![
            HoraryLine::Event(a),
            HoraryLine::Event(b),
            translation(Moon),
        ];
        for pair in [[Venus, Saturn], [Saturn, Venus]] {
            assert_eq!(run(&[a, b], pair), (expected.clone(), false));
        }
    }

    #[test]
    fn a_separating_mediator_translates_light_too() {
        let (a, b) = (aspect(98.0, Moon, Venus), aspect(102.0, Moon, Saturn));
        let expected = vec![
            HoraryLine::Event(a),
            HoraryLine::Event(b),
            translation(Moon),
        ];
        for pair in [[Venus, Saturn], [Saturn, Venus]] {
            assert_eq!(run(&[a, b], pair).0, expected);
        }
        // The Moon met Mars after Venus, so its light comes from Mars.
        let events = [a, aspect(99.0, Moon, Mars), b];
        assert_eq!(run(&events, [Venus, Saturn]), (vec![], true));
    }

    #[test]
    fn a_slow_planet_collects_light() {
        let (a, b) = (aspect(101.0, Mercury, Saturn), aspect(102.0, Venus, Saturn));
        for pair in [[Mercury, Venus], [Venus, Mercury]] {
            let lines = run(&[a, b], pair).0;
            assert_eq!(
                lines[2],
                HoraryLine::Collection {
                    planet: Saturn,
                    possible_prohibition: vec![]
                }
            );
        }
    }

    #[test]
    fn an_earlier_aspect_of_a_significator_prohibits() {
        let (a, b) = (
            aspect(101.0, Mercury, Mars),
            aspect(102.0, Mercury, Jupiter),
        );
        let expected = vec![
            HoraryLine::Event(a),
            HoraryLine::Event(b),
            HoraryLine::Prohibition(Mars),
        ];
        for pair in [[Mercury, Jupiter], [Jupiter, Mercury]] {
            assert_eq!(run(&[a, b], pair), (expected.clone(), false));
        }
    }

    #[test]
    fn leaving_the_sign_breaks_the_passage() {
        let events = [
            aspect(101.0, Moon, Venus),
            plain(101.5, Moon, EventKind::Leaves),
            aspect(102.0, Moon, Saturn),
        ];
        assert_eq!(run(&events, [Venus, Saturn]), (vec![], true));
    }

    #[test]
    fn strangers_that_meet_no_longer_take_part() {
        let events = [
            aspect(101.0, Moon, Mars),
            aspect(102.0, Moon, Venus),
            aspect(103.0, Moon, Saturn),
        ];
        assert_eq!(run(&events, [Venus, Saturn]), (vec![], true));
    }

    #[test]
    fn a_planet_between_the_degrees_may_prohibit() {
        let mut planets = planets();
        // Moon 2° Taurus and Venus 20° Cancer; Mars 10° Leo squares Taurus, Jupiter 10° Aries
        // is next to it, Saturn 7° Libra is five signs away.
        planets[number(Venus)].longitude = 110.0;
        planets[number(Mars)].longitude = 130.0;
        planets[number(Jupiter)].longitude = 10.0;
        let events = [aspect(101.0, Moon, Venus), aspect(102.0, Moon, Saturn)];
        let (lines, _) = passage_of_light(&events, NOW, &planets, [Venus, Saturn]);
        assert_eq!(
            lines[2],
            HoraryLine::Translation {
                planet: Moon,
                possible_prohibition: vec![Mars]
            }
        );
    }

    #[test]
    fn long_term_signs_come_from_the_first_significator_and_the_sun() {
        let turn = plain(103.0, Venus, EventKind::TurnsRetrograde);
        let meeting = aspect_of(104.0, Mercury, Sun, 0.0);
        assert_eq!(
            run(&[turn, meeting], [Venus, Saturn]),
            (vec![HoraryLine::Turn(Venus)], true)
        );
        assert_eq!(
            run(&[turn, meeting], [Saturn, Venus]),
            (vec![HoraryLine::Combustion(Mercury)], true)
        );
        assert_eq!(run(&[], [Saturn, Venus]), (vec![], true));
    }
}
