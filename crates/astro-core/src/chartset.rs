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
    /// Counted backwards from the base chart. Kinds that have no such variant ignore it.
    pub converse: bool,
    /// The composite and the average chart take the mean of their base charts instead.
    pub event: ChartInput,
    pub settings: Settings,
}

/// Links that cannot be calculated at all.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LinkError {
    #[error("two charts have the number {id}")]
    Repeated { id: ChartId },
    #[error("chart {id} is based on chart {base}, which does not exist")]
    Missing { id: ChartId, base: ChartId },
    #[error("chart {id} has a wrong number of base charts")]
    BaseCount { id: ChartId },
    #[error("charts {ids:?} depend on themselves")]
    Cycle { ids: Vec<ChartId> },
}

/// Why one chart of a set has no numbers.
#[derive(Debug, Clone, PartialEq)]
pub enum ChartProblem {
    /// The chart it is based on has a problem of its own.
    Base {
        id: ChartId,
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

/// Checks the links and gives the places of the charts in an order where every base comes first.
fn order(charts: &[ChartSpec]) -> Result<Vec<usize>, LinkError> {
    let mut places = HashMap::with_capacity(charts.len());
    for (place, c) in charts.iter().enumerate() {
        if places.insert(c.id, place).is_some() {
            return Err(LinkError::Repeated { id: c.id });
        }
    }
    for c in charts {
        let (min, max) = c.kind.base_count();
        let count = u32::try_from(c.bases.len()).unwrap_or(u32::MAX);
        if count < min || count > max {
            return Err(LinkError::BaseCount { id: c.id });
        }
        if let Some(&base) = c.bases.iter().find(|b| !places.contains_key(b)) {
            return Err(LinkError::Missing { id: c.id, base });
        }
    }
    let mut ordered = Vec::with_capacity(charts.len());
    let mut done = vec![false; charts.len()];
    // Every pass places at least one chart, or the rest is a cycle.
    while ordered.len() < charts.len() {
        let before = ordered.len();
        for (place, c) in charts.iter().enumerate() {
            if !done[place] && c.bases.iter().all(|b| done[places[b]]) {
                done[place] = true;
                ordered.push(place);
            }
        }
        if ordered.len() == before {
            let ids = charts
                .iter()
                .zip(&done)
                .filter(|(_, done)| !**done)
                .map(|(c, _)| c.id)
                .collect();
            return Err(LinkError::Cycle { ids });
        }
    }
    Ok(ordered)
}

pub fn check_links(charts: &[ChartSpec]) -> Result<(), LinkError> {
    order(charts).map(|_| ())
}

/// Charts that depend on this one, directly or through others, in the order of the list.
pub fn dependents(charts: &[ChartSpec], id: ChartId) -> Vec<ChartId> {
    let mut found = vec![id];
    // Every pass adds a chart or is the last one.
    loop {
        let next = charts
            .iter()
            .find(|c| !found.contains(&c.id) && c.bases.iter().any(|b| found.contains(b)));
        match next {
            Some(c) => found.push(c.id),
            None => break,
        }
    }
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
    let ordered = order(charts)?;
    let events = events(charts, &ordered);
    let mut done = HashMap::with_capacity(charts.len());
    for place in ordered {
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
    let ordered = order(charts)?;
    let Some(spec) = charts.iter().find(|c| c.id == id) else {
        return Ok(Vec::new());
    };
    let ChartKind::Return { planet, .. } = spec.kind else {
        return Ok(Vec::new());
    };
    let base = events(charts, &ordered)[&spec.bases[0]];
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
    let rules = aspects::Rules {
        orbs,
        within_signs: first.chart.settings.major_aspects_within_signs,
        steps,
    };
    aspects::cross(&rules, &first.chart, &second.chart)
}
