use std::ffi::{CStr, CString, c_char, c_int};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use swe_sys as swe;

use crate::{
    Body, ChartInput, HouseSystem, Houses, LilithKind, NodeKind, Position, Settings, Zodiac,
    norm360,
};

/// Swiss Ephemeris keeps its configuration in process-wide variables. The lock is held from the
/// first configuration call to the last result of one chart.
static LIBRARY: Mutex<()> = Mutex::new(());

const REQUIRED_FILES: [&str; 3] = ["sepl_18.se1", "semo_18.se1", "seas_18.se1"];

#[derive(Debug, thiserror::Error)]
pub enum EphemerisError {
    #[error("ephemeris file is missing: {0}")]
    MissingFile(PathBuf),
    #[error("the ephemeris path is not valid: {0}")]
    BadPath(PathBuf),
    #[error("latitude, longitude or date is out of range")]
    BadInput,
    #[error("Swiss Ephemeris files were not used for {body:?}: {message}")]
    WrongSource { body: Body, message: String },
    #[error("calculation of {body:?} failed: {message}")]
    Body { body: Body, message: String },
    #[error("calculation of houses failed: {0}")]
    Houses(String),
    #[error("search for an eclipse failed: {0}")]
    Eclipse(String),
    #[error("calculation of the ayanamsa failed: {0}")]
    Ayanamsa(String),
}

pub(crate) struct Raw {
    pub bodies: Vec<Position>,
    pub houses: Houses,
    pub stamp: Stamp,
}

/// What depends only on the date.
pub(crate) struct Stamp {
    pub ayanamsa: f64,
    pub delta_t_seconds: f64,
    pub version: String,
}

/// A directory with Swiss Ephemeris `.se1` files.
#[derive(Debug, Clone)]
pub struct Ephemeris {
    path: CString,
}

/// Holds the lock while the library is configured for one calculation.
pub(crate) struct Session {
    flags: c_int,
    zodiac_flag: c_int,
    ayanamsa: f64,
    node: c_int,
    lilith: c_int,
    _guard: MutexGuard<'static, ()>,
}

impl Session {
    /// Longitude and speed of a planet, a node or Lilith.
    pub fn longitude(&self, body: Body, jd_ut: f64) -> Result<(f64, f64), EphemerisError> {
        let id = match body {
            Body::Sun => swe::SE_SUN,
            Body::Moon => swe::SE_MOON,
            Body::Mercury => swe::SE_MERCURY,
            Body::Venus => swe::SE_VENUS,
            Body::Mars => swe::SE_MARS,
            Body::Jupiter => swe::SE_JUPITER,
            Body::Saturn => swe::SE_SATURN,
            Body::Uranus => swe::SE_URANUS,
            Body::Neptune => swe::SE_NEPTUNE,
            Body::Pluto => swe::SE_PLUTO,
            Body::NorthNode | Body::SouthNode => self.node,
            Body::Lilith => self.lilith,
            Body::Fortune | Body::Selena => return Err(EphemerisError::BadInput),
        };
        let p = Ephemeris::body(jd_ut, body, id, self.flags)?;
        let opposite = if body == Body::SouthNode { 180.0 } else { 0.0 };
        Ok((norm360(p.longitude + opposite), p.speed))
    }

    /// Houses at any moment and place, in the zodiac of the session.
    pub fn houses(&self, input: ChartInput, system: HouseSystem) -> Result<Houses, EphemerisError> {
        Ephemeris::houses(input, system, self.zodiac_flag)
    }

    /// Apparent longitude, latitude and distance in astronomical units from the centre of the Earth.
    pub fn geocentric(&self, body: Body, jd_ut: f64) -> Result<[f64; 3], EphemerisError> {
        let id = match body {
            Body::Sun => swe::SE_SUN,
            Body::Moon => swe::SE_MOON,
            _ => return Err(EphemerisError::BadInput),
        };
        let mut xx = [0.0; 6];
        let mut message = Message::new();
        // SAFETY: the session holds the lock; the library writes six doubles and at most 256 bytes.
        let rc = unsafe {
            swe::swe_calc_ut(
                jd_ut,
                id,
                swe::SEFLG_SWIEPH,
                xx.as_mut_ptr(),
                message.0.as_mut_ptr(),
            )
        };
        if rc < 0 {
            return Err(EphemerisError::Body {
                body,
                message: message.text(),
            });
        }
        Ok([xx[0], xx[1], xx[2]])
    }

    /// The greatest moment and the flags of the nearest eclipse after a moment, or before it.
    pub fn eclipse(
        &self,
        is_solar: bool,
        jd_ut: f64,
        backward: bool,
    ) -> Result<(f64, c_int), EphemerisError> {
        let when = if is_solar {
            swe::swe_sol_eclipse_when_glob
        } else {
            swe::swe_lun_eclipse_when
        };
        let mut times = [0.0; 10];
        let mut message = Message::new();
        // SAFETY: the session holds the lock; the library writes ten doubles and at most 256 bytes.
        let flags = unsafe {
            when(
                jd_ut,
                swe::SEFLG_SWIEPH,
                0,
                times.as_mut_ptr(),
                c_int::from(backward),
                message.0.as_mut_ptr(),
            )
        };
        if flags <= 0 {
            return Err(EphemerisError::Eclipse(message.text()));
        }
        Ok((times[0], flags))
    }

    /// The number of the saros series.
    pub fn saros(&self, is_solar: bool, jd_ut: f64) -> Option<i32> {
        let mut place = [0.0; 10];
        let mut about = [0.0; 20];
        let mut message = Message::new();
        let how = if is_solar {
            swe::swe_sol_eclipse_where
        } else {
            swe::swe_lun_eclipse_how
        };
        // SAFETY: the session holds the lock; the buffers have the sizes the library documents.
        let flags = unsafe {
            how(
                jd_ut,
                swe::SEFLG_SWIEPH,
                place.as_mut_ptr(),
                about.as_mut_ptr(),
                message.0.as_mut_ptr(),
            )
        };
        // Zero flags only mean that the Moon is under the horizon somewhere. The library puts
        // -99999999 where the series is unknown.
        (flags >= 0 && about[9] > 0.0 && about[9].abs() < 1000.0).then_some(about[9] as i32)
    }
}

struct Message([c_char; 256]);

impl Message {
    fn new() -> Self {
        Self([0; 256])
    }
    fn text(&self) -> String {
        // SAFETY: the buffer starts zeroed and the library writes at most 256 bytes with a NUL.
        unsafe { CStr::from_ptr(self.0.as_ptr()) }
            .to_string_lossy()
            .trim()
            .to_owned()
    }
}

impl Ephemeris {
    pub fn open(dir: &Path) -> Result<Self, EphemerisError> {
        for name in REQUIRED_FILES {
            let file = dir.join(name);
            if !file.is_file() {
                return Err(EphemerisError::MissingFile(file));
            }
        }
        let path = dir
            .to_str()
            .and_then(|s| CString::new(s).ok())
            // The library copies the path into a buffer of 256 bytes.
            .filter(|p| p.as_bytes().len() < 240)
            .ok_or_else(|| EphemerisError::BadPath(dir.to_owned()))?;
        Ok(Self { path })
    }

    fn lock() -> MutexGuard<'static, ()> {
        // The guarded state is configured from scratch each time, so poisoning is harmless.
        LIBRARY.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Locks the library and configures it for one place and one set of settings.
    pub(crate) fn session(
        &self,
        input: ChartInput,
        settings: &Settings,
    ) -> Result<Session, EphemerisError> {
        let ChartInput {
            jd_ut,
            latitude,
            longitude,
        } = input;
        if !jd_ut.is_finite()
            || !(-90.0..=90.0).contains(&latitude)
            || !(-180.0..=180.0).contains(&longitude)
        {
            return Err(EphemerisError::BadInput);
        }

        let mut flags = swe::SEFLG_SWIEPH | swe::SEFLG_SPEED;
        if settings.true_positions {
            flags |= swe::SEFLG_TRUEPOS;
        }
        if settings.topocentric {
            flags |= swe::SEFLG_TOPOCTR;
        }

        let guard = Self::lock();
        // SAFETY: the lock is held and the path is a valid C string.
        unsafe {
            swe::swe_set_ephe_path(self.path.as_ptr());
            swe::swe_set_topo(longitude, latitude, 0.0);
        }
        let mut zodiac_flag = 0;
        let mut ayanamsa = 0.0;
        if let Zodiac::Sidereal(mode) = settings.zodiac {
            zodiac_flag = swe::SEFLG_SIDEREAL;
            let mut message = Message::new();
            // SAFETY: the lock is held; both pointers are valid for the call.
            let rc = unsafe {
                swe::swe_set_sid_mode(mode, 0.0, 0.0);
                swe::swe_get_ayanamsa_ex_ut(
                    jd_ut,
                    swe::SEFLG_SWIEPH,
                    &mut ayanamsa,
                    message.0.as_mut_ptr(),
                )
            };
            if rc < 0 {
                return Err(EphemerisError::Ayanamsa(message.text()));
            }
        }
        Ok(Session {
            flags: flags | zodiac_flag,
            zodiac_flag,
            ayanamsa,
            node: match settings.node {
                NodeKind::True => swe::SE_TRUE_NODE,
                NodeKind::Mean => swe::SE_MEAN_NODE,
            },
            lilith: match settings.lilith {
                LilithKind::Mean => swe::SE_MEAN_APOG,
                LilithKind::Osculating => swe::SE_OSCU_APOG,
            },
            _guard: guard,
        })
    }

    pub(crate) fn raw(
        &self,
        input: ChartInput,
        settings: &Settings,
    ) -> Result<Raw, EphemerisError> {
        let session = self.session(input, settings)?;
        let flags = session.flags;
        let jd_ut = input.jd_ut;

        let list = [
            (Body::Sun, swe::SE_SUN),
            (Body::Moon, swe::SE_MOON),
            (Body::Mercury, swe::SE_MERCURY),
            (Body::Venus, swe::SE_VENUS),
            (Body::Mars, swe::SE_MARS),
            (Body::Jupiter, swe::SE_JUPITER),
            (Body::Saturn, swe::SE_SATURN),
            (Body::Uranus, swe::SE_URANUS),
            (Body::Neptune, swe::SE_NEPTUNE),
            (Body::Pluto, swe::SE_PLUTO),
            (Body::NorthNode, session.node),
            (Body::Lilith, session.lilith),
        ];
        let mut bodies = Vec::with_capacity(list.len() + 2);
        for (body, id) in list {
            let p = Self::body(jd_ut, body, id, flags)?;
            bodies.push(p);
            if body == Body::NorthNode {
                bodies.push(Position {
                    body: Body::SouthNode,
                    longitude: norm360(p.longitude + 180.0),
                    latitude: -p.latitude,
                    ..p
                });
            }
        }

        let houses = session.houses(input, settings.house_system)?;

        Ok(Raw {
            bodies,
            houses,
            stamp: Self::stamp_in(&session, jd_ut),
        })
    }

    pub(crate) fn stamp(
        &self,
        input: ChartInput,
        settings: &Settings,
    ) -> Result<Stamp, EphemerisError> {
        let session = self.session(input, settings)?;
        Ok(Self::stamp_in(&session, input.jd_ut))
    }

    /// The session holds the lock.
    fn stamp_in(session: &Session, jd_ut: f64) -> Stamp {
        let mut version = Message::new();
        // SAFETY: the lock is held; the buffer is 256 bytes, as the library requires.
        let delta_t = unsafe {
            swe::swe_version(version.0.as_mut_ptr());
            swe::swe_deltat_ex(jd_ut, swe::SEFLG_SWIEPH, std::ptr::null_mut())
        };
        Stamp {
            ayanamsa: session.ayanamsa,
            delta_t_seconds: delta_t * 86400.0,
            version: version.text(),
        }
    }

    /// Call only with the lock held.
    fn body(jd_ut: f64, body: Body, id: c_int, flags: c_int) -> Result<Position, EphemerisError> {
        let mut xx = [0.0; 6];
        let mut message = Message::new();
        // SAFETY: the library writes six doubles and at most 256 bytes.
        let rc =
            unsafe { swe::swe_calc_ut(jd_ut, id, flags, xx.as_mut_ptr(), message.0.as_mut_ptr()) };
        if rc < 0 {
            return Err(EphemerisError::Body {
                body,
                message: message.text(),
            });
        }
        // The library silently falls back to the Moshier model when a file is absent.
        if rc & swe::SEFLG_SWIEPH == 0 || rc & swe::SEFLG_MOSEPH != 0 {
            return Err(EphemerisError::WrongSource {
                body,
                message: message.text(),
            });
        }
        Ok(Position {
            body,
            longitude: norm360(xx[0]),
            latitude: xx[1],
            speed: xx[3],
            house: 0,
            antiscion: 0.0,
            stationary: false,
        })
    }

    /// Call only with the lock held.
    fn houses(
        input: ChartInput,
        requested: HouseSystem,
        flags: c_int,
    ) -> Result<Houses, EphemerisError> {
        let call = |system: HouseSystem| {
            let mut cusps = [0.0; 37];
            let mut angles = [0.0; 10];
            let mut message = Message::new();
            // SAFETY: the buffers have the documented sizes; speeds are optional.
            let rc = unsafe {
                swe::swe_houses_ex2(
                    input.jd_ut,
                    flags,
                    input.latitude,
                    input.longitude,
                    c_int::from(system.code()),
                    cusps.as_mut_ptr(),
                    angles.as_mut_ptr(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    message.0.as_mut_ptr(),
                )
            };
            if rc < 0 {
                Err(message.text())
            } else {
                Ok((cusps, angles))
            }
        };
        // An error means that the system is undefined here. Ask for Porphyry explicitly, so the
        // substitution is visible in `used`.
        let (used, (cusps, angles)) = match call(requested) {
            Ok(result) => (requested, result),
            Err(first) => match call(HouseSystem::Porphyry) {
                Ok(result) => (HouseSystem::Porphyry, result),
                Err(_) => return Err(EphemerisError::Houses(first)),
            },
        };
        let mut twelve = [0.0; 12];
        twelve.copy_from_slice(&cusps[1..13]);
        Ok(Houses {
            exist: true,
            requested,
            used,
            cusps: twelve,
            ascendant: angles[0],
            midheaven: angles[1],
        })
    }
}
