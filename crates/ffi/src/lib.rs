//! Bridge from the engine to Swift. Only conversions live here.

use std::path::Path;
use std::sync::Arc;

use astro_core::{Body, ChartInput, Ephemeris, Settings};

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum EngineError {
    #[error("{0}")]
    Calculation(#[from] astro_core::EphemerisError),
}

#[derive(uniffi::Object)]
pub struct Engine {
    ephemeris: Ephemeris,
}

#[uniffi::export]
impl Engine {
    #[uniffi::constructor]
    pub fn new(ephemeris_dir: String) -> Result<Arc<Self>, EngineError> {
        Ok(Arc::new(Self {
            ephemeris: Ephemeris::open(Path::new(&ephemeris_dir))?,
        }))
    }

    /// Longitude of the Sun with the default settings.
    pub fn sun_longitude(
        &self,
        jd_ut: f64,
        latitude: f64,
        longitude: f64,
    ) -> Result<f64, EngineError> {
        let input = ChartInput {
            jd_ut,
            latitude,
            longitude,
        };
        let chart = astro_core::calculate(&self.ephemeris, input, &Settings::default())?;
        Ok(chart.position(Body::Sun).map_or(f64::NAN, |p| p.longitude))
    }
}
