//! Charts of one moment with a rule of their own.

use serde::{Deserialize, Serialize};

use crate::directions::put;
use crate::ephemeris::Session;
use crate::kinds::{KindError, Request};
use crate::moments::on_cusp;
use crate::{Body, Chart, Ephemeris, Houses};

/// What the circle of a baresma stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BaresmaWay {
    /// Every sign is a circle that begins at the sign itself, as in dodecatemoria.
    Sign,
    /// Every sign is a circle that begins at Aries.
    SignFromAries,
    /// Every degree is a circle.
    Degree,
}

/// What stands on the cusp of a thematic chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThematicTarget {
    Object {
        body: Body,
    },
    /// The beginning of a sign, 0 for Aries.
    Sign {
        sign: u8,
    },
}

impl ThematicTarget {
    pub fn is_valid(self) -> bool {
        match self {
            Self::Object { body } => !matches!(body, Body::Lilith | Body::Fortune | Body::Selena),
            Self::Sign { sign } => sign < 12,
        }
    }
}

pub(crate) fn baresma(mut chart: Chart, way: BaresmaWay) -> Chart {
    let place = |longitude: f64| {
        let sign = (longitude / 30.0).floor() * 30.0;
        match way {
            BaresmaWay::Sign => sign + (longitude - sign) * 12.0,
            BaresmaWay::SignFromAries => (longitude - sign) * 12.0,
            BaresmaWay::Degree => longitude.fract() * 360.0,
        }
    };
    put(&mut chart, |p| place(p.longitude), |c| c);
    for p in chart.movers() {
        p.stationary = false;
    }
    chart.houses = Houses {
        exist: false,
        cusps: std::array::from_fn(|i| i as f64 * 30.0),
        ascendant: 0.0,
        midheaven: 270.0,
        ..chart.houses
    };
    chart.refresh();
    chart
}

/// Longitudes are counted from the north node.
pub(crate) fn draconic(mut chart: Chart) -> Chart {
    let node = chart.position(Body::NorthNode).map_or(0.0, |p| p.longitude);
    put(&mut chart, |p| p.longitude - node, |c| c - node);
    chart.refresh();
    chart
}

/// The first moment not before the event when the target stands on the cusp.
pub(crate) fn thematic(
    ephemeris: &Ephemeris,
    request: &Request,
    target: ThematicTarget,
    cusp: u8,
) -> Result<f64, KindError> {
    if !target.is_valid() {
        return Err(KindError::BadNumbers);
    }
    let session = ephemeris.session(request.event, request.settings)?;
    let place = |session: &Session, jd: f64| match target {
        ThematicTarget::Object { body } => Ok(session.longitude(body, jd)?.0),
        ThematicTarget::Sign { sign } => Ok(f64::from(sign) * 30.0),
    };
    let system = request.settings.house_system;
    on_cusp(&session, system, request.event, cusp, place)
}
