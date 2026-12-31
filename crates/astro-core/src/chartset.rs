//! Several charts that depend on each other. Links go by the number of a chart, never by its place
//! in the list, so the order of the rings changes nothing.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::aspects::{self, Aspect, Steps};
use crate::kinds::{Base, Request, derive, mean_input};
use crate::{
    Body, Chart, ChartInput, ChartKind, Ephemeris, EphemerisError, KindError, OrbScheme, OrbSet,
    ReturnMoment, Settings, returns_near,
};

pub type ChartId = u32;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartSpec {
    pub id: ChartId,
    pub kind: ChartKind,
    pub bases: Vec<ChartId>,
    /// The chart whose clock time this one takes. The event already holds the result.
    pub source: Option<ChartId>,
    /// Counted backwards from the base chart. Kinds that have no such variant ignore it.
    pub converse: bool,
    /// The composite and the average chart take the mean of their base charts instead.
    pub event: ChartInput,
    pub settings: Settings,
}

impl ChartSpec {
    /// Every chart this one cannot exist without.
    fn links(&self) -> impl Iterator<Item = ChartId> + '_ {
        self.bases.iter().copied().chain(self.source)
    }
}

/// A list of charts that makes no sense as a whole.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LinkError {
    #[error("two charts have the number {id}")]
    Repeated { id: ChartId },
    #[error("chart {id} has a wrong number of base charts")]
    BaseCount { id: ChartId },
}

/// Why one chart of a set has no numbers.
#[derive(Debug, Clone, PartialEq)]
pub enum ChartProblem {
    /// The chart it is based on or takes its time from has a problem of its own.
    Base {
        id: ChartId,
    },
    /// It refers to a chart that is not in the set.
    Missing {
        id: ChartId,
    },
    /// These charts, this one among them, depend on each other in a circle.
    Cycle {
        ids: Vec<ChartId>,
    },
    NoReturn {
        planet: Body,
        next: Option<f64>,
    },
    /// The sky never comes to what the chart asks for, or not within reach.
    NoMoment,
    BadNumbers,
    Calculation {
        detail: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::large_enum_variant,
    reason = "UniFFI has no boxes, and a set holds only a few charts"
)]
pub enum ChartOutcome {
    Ready { chart: Chart },
    Failed { problem: ChartProblem },
}

impl From<KindError> for ChartProblem {
    fn from(e: KindError) -> Self {
        match e {
            KindError::NoReturn { planet, next } => Self::NoReturn { planet, next },
            KindError::NoMoment => Self::NoMoment,
            KindError::BadNumbers => Self::BadNumbers,
            KindError::Ephemeris(e) => Self::Calculation {
                detail: e.to_string(),
            },
        }
    }
}

/// The charts that can be calculated, every link before what needs it, and what is wrong with the
/// rest.
struct Order {
    places: Vec<usize>,
    faults: HashMap<ChartId, ChartProblem>,
}

fn order(charts: &[ChartSpec]) -> Result<Order, LinkError> {
    let places = check_list(charts)?;
    let missing = charts.iter().filter_map(|c| {
        let id = c.links().find(|l| !places.contains_key(l))?;
        Some((c.id, ChartProblem::Missing { id }))
    });
    let mut faults: HashMap<_, _> = missing.collect();
    faults.extend(cycles(charts));

    let mut ordered = Vec::with_capacity(charts.len());
    let mut done = vec![false; charts.len()];
    // Without the circles every pass settles at least one chart, and the last one settles none.
    loop {
        let before = ordered.len() + faults.len();
        for (place, c) in charts.iter().enumerate() {
            if done[place] || faults.contains_key(&c.id) {
                continue;
            }
            if let Some(id) = c.links().find(|l| faults.contains_key(l)) {
                faults.insert(c.id, ChartProblem::Base { id });
            } else if c.links().all(|l| done[places[&l]]) {
                done[place] = true;
                ordered.push(place);
            }
        }
        if ordered.len() + faults.len() == before {
            break;
        }
    }
    debug_assert_eq!(ordered.len() + faults.len(), charts.len());
    Ok(Order {
        places: ordered,
        faults,
    })
}

/// The place of every chart by its number.
fn check_list(charts: &[ChartSpec]) -> Result<HashMap<ChartId, usize>, LinkError> {
    let mut places = HashMap::with_capacity(charts.len());
    for (place, c) in charts.iter().enumerate() {
        if places.insert(c.id, place).is_some() {
            return Err(LinkError::Repeated { id: c.id });
        }
        let (min, max) = c.kind.base_count();
        let count = u32::try_from(c.bases.len()).unwrap_or(u32::MAX);
        if count < min || count > max {
            return Err(LinkError::BaseCount { id: c.id });
        }
    }
    Ok(places)
}

/// Every chart that depends on itself, with all charts of its circle.
fn cycles(charts: &[ChartSpec]) -> Vec<(ChartId, ChartProblem)> {
    let after: HashMap<_, _> = charts
        .iter()
        .map(|c| (c.id, reached_from(charts, c.id)))
        .collect();
    let in_circle = |a: ChartId, b: ChartId| after[&a].contains(&b) && after[&b].contains(&a);
    charts
        .iter()
        .filter(|c| in_circle(c.id, c.id))
        .map(|c| {
            let ids = charts.iter().map(|other| other.id);
            let ids = ids.filter(|&other| in_circle(c.id, other)).collect();
            (c.id, ChartProblem::Cycle { ids })
        })
        .collect()
}

/// Checks what no chart of the list can be calculated without. Broken links are not among it: they
/// stop only the charts that have them.
pub fn check_links(charts: &[ChartSpec]) -> Result<(), LinkError> {
    check_list(charts).map(|_| ())
}

/// Everything that needs this chart. The chart itself is there only when it is in a circle.
fn reached_from(charts: &[ChartSpec], id: ChartId) -> Vec<ChartId> {
    let mut found = Vec::new();
    // Every pass adds a chart or is the last one.
    loop {
        let next = charts
            .iter()
            .find(|c| !found.contains(&c.id) && c.links().any(|l| l == id || found.contains(&l)));
        match next {
            Some(c) => found.push(c.id),
            None => return found,
        }
    }
}

/// Charts that depend on this one, directly or through others, in the order of the list.
pub fn dependents(charts: &[ChartSpec], id: ChartId) -> Vec<ChartId> {
    let found = reached_from(charts, id);
    charts
        .iter()
        .map(|c| c.id)
        .filter(|c| *c != id && found.contains(c))
        .collect()
}

/// Charts that this one may be based on without a cycle.
pub fn possible_bases(charts: &[ChartSpec], id: ChartId) -> Vec<ChartId> {
    let after = dependents(charts, id);
    charts
        .iter()
        .map(|c| c.id)
        .filter(|c| *c != id && !after.contains(c))
        .collect()
}

/// The moment and place of every chart as entered, or the mean of the base charts.
fn events(charts: &[ChartSpec], ordered: &[usize]) -> HashMap<ChartId, ChartInput> {
    let mut events = HashMap::with_capacity(charts.len());
    for c in ordered.iter().map(|&place| &charts[place]) {
        let event = match c.kind {
            ChartKind::Composite | ChartKind::Average => {
                let bases: Vec<_> = c.bases.iter().map(|b| events[b]).collect();
                mean_input(&bases)
            }
            _ => c.event,
        };
        events.insert(c.id, event);
    }
    events
}

/// Calculates every chart. A chart that fails takes only its dependents with it. The results are
/// in the order of the list.
pub fn calculate_set(
    ephemeris: &Ephemeris,
    charts: &[ChartSpec],
) -> Result<Vec<ChartOutcome>, LinkError> {
    let order = order(charts)?;
    let events = events(charts, &order.places);
    let failed = |(id, problem)| (id, ChartOutcome::Failed { problem });
    let mut done: HashMap<_, _> = order.faults.into_iter().map(failed).collect();
    for place in order.places {
        let spec = &charts[place];
        let outcome = match one(ephemeris, spec, &events, &done) {
            Ok(chart) => ChartOutcome::Ready { chart },
            Err(problem) => ChartOutcome::Failed { problem },
        };
        done.insert(spec.id, outcome);
    }
    Ok(charts.iter().filter_map(|c| done.remove(&c.id)).collect())
}

fn one(
    ephemeris: &Ephemeris,
    spec: &ChartSpec,
    events: &HashMap<ChartId, ChartInput>,
    done: &HashMap<ChartId, ChartOutcome>,
) -> Result<Chart, ChartProblem> {
    let base = |&id: &ChartId| match &done[&id] {
        ChartOutcome::Ready { chart } => Ok(Base {
            event: events[&id],
            chart,
        }),
        ChartOutcome::Failed { .. } => Err(ChartProblem::Base { id }),
    };
    let bases = spec.bases.iter().map(base).collect::<Result<Vec<_>, _>>()?;
    let request = Request {
        kind: spec.kind,
        event: events[&spec.id],
        converse: spec.converse,
        settings: &spec.settings,
    };
    Ok(derive(ephemeris, &request, &bases)?)
}

/// Up to `count` returns on each side of the event of a chart. Nothing for charts of other kinds.
pub fn returns_of(
    ephemeris: &Ephemeris,
    charts: &[ChartSpec],
    id: ChartId,
    count: u32,
) -> Result<Vec<ReturnMoment>, SetError> {
    let order = order(charts)?;
    let Some(spec) = charts.iter().find(|c| c.id == id) else {
        return Ok(Vec::new());
    };
    let ChartKind::Return { planet, .. } = spec.kind else {
        return Ok(Vec::new());
    };
    let events = events(charts, &order.places);
    let Some(&base) = events.get(&spec.bases[0]) else {
        return Ok(Vec::new());
    };
    Ok(returns_near(
        ephemeris,
        planet,
        base,
        spec.event,
        &spec.settings,
        count,
    )?)
}

#[derive(Debug, thiserror::Error)]
pub enum SetError {
    #[error(transparent)]
    Links(#[from] LinkError),
    #[error(transparent)]
    Ephemeris(#[from] EphemerisError),
}

/// One side of a table of aspects between two charts.
#[derive(Debug, Clone, PartialEq)]
pub struct Side {
    pub kind: ChartKind,
    pub chart: Chart,
    /// Orbs towards other charts. Inside the chart its settings hold.
    pub cross_orbs: OrbScheme,
}

/// Aspects of the objects of the first chart to the objects and cusps of the second. The orbs are
/// those of the first chart, as in Sotis.
pub fn aspects_between(first: &Side, second: &Side) -> Vec<Aspect> {
    aspects::cross(&cross_rules(first, second), &first.chart, &second.chart)
}

/// The same for the cusps of the first chart.
pub fn cusp_aspects_between(first: &Side, second: &Side) -> Vec<Aspect> {
    aspects::cross_from_cusps(&cross_rules(first, second), &first.chart, &second.chart)
}

fn cross_rules<'a>(first: &'a Side, second: &Side) -> aspects::Rules<'a> {
    let natal = |side: &Side| side.kind.orb_set() == OrbSet::Natal;
    // Two natal charts are a synastry; a natal chart looks at the others with its own orbs.
    let orbs = if natal(first) && !natal(second) {
        &first.chart.settings.orbs
    } else {
        &first.cross_orbs
    };
    let steps = if first.kind.moves_alone() {
        Steps::FIRST_ONLY
    } else {
        Steps::BOTH
    };
    aspects::Rules {
        orbs,
        within_signs: first.chart.settings.major_aspects_within_signs,
        steps,
    }
}
