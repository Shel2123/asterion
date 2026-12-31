//! Raw declarations for the vendored Swiss Ephemeris 2.10.04.
//!
//! The C library keeps global state. Call it only through `astro-core`, which holds one lock
//! from configuration to the end of a calculation.

use std::ffi::{c_char, c_double, c_int};

pub const SE_SUN: c_int = 0;
pub const SE_MOON: c_int = 1;
pub const SE_MERCURY: c_int = 2;
pub const SE_VENUS: c_int = 3;
pub const SE_MARS: c_int = 4;
pub const SE_JUPITER: c_int = 5;
pub const SE_SATURN: c_int = 6;
pub const SE_URANUS: c_int = 7;
pub const SE_NEPTUNE: c_int = 8;
pub const SE_PLUTO: c_int = 9;
pub const SE_MEAN_NODE: c_int = 10;
pub const SE_TRUE_NODE: c_int = 11;
pub const SE_MEAN_APOG: c_int = 12;
pub const SE_OSCU_APOG: c_int = 13;

pub const SEFLG_SWIEPH: c_int = 2;
pub const SEFLG_MOSEPH: c_int = 4;
pub const SEFLG_TRUEPOS: c_int = 16;
pub const SEFLG_SPEED: c_int = 256;
pub const SEFLG_EQUATORIAL: c_int = 2048;
pub const SEFLG_TOPOCTR: c_int = 32768;
pub const SEFLG_SIDEREAL: c_int = 65536;

pub const SE_ECL_TOTAL: c_int = 4;
pub const SE_ECL_ANNULAR: c_int = 8;
pub const SE_ECL_PARTIAL: c_int = 16;
pub const SE_ECL_ANNULAR_TOTAL: c_int = 32;
pub const SE_ECL_PENUMBRAL: c_int = 64;

unsafe extern "C" {
    pub fn swe_set_ephe_path(path: *const c_char);
    pub fn swe_version(buf: *mut c_char) -> *mut c_char;
    pub fn swe_set_topo(lon: c_double, lat: c_double, alt: c_double);
    pub fn swe_set_sid_mode(mode: c_int, t0: c_double, ayan_t0: c_double);
    pub fn swe_calc_ut(
        jd_ut: c_double,
        body: c_int,
        flags: c_int,
        xx: *mut c_double,
        serr: *mut c_char,
    ) -> c_int;
    pub fn swe_houses_ex2(
        jd_ut: c_double,
        flags: c_int,
        lat: c_double,
        lon: c_double,
        hsys: c_int,
        cusps: *mut c_double,
        ascmc: *mut c_double,
        cusp_speed: *mut c_double,
        ascmc_speed: *mut c_double,
        serr: *mut c_char,
    ) -> c_int;
    pub fn swe_fixstar2_ut(
        star: *mut c_char,
        jd_ut: c_double,
        flags: c_int,
        xx: *mut c_double,
        serr: *mut c_char,
    ) -> c_int;
    pub fn swe_get_ayanamsa_ex_ut(
        jd_ut: c_double,
        flags: c_int,
        daya: *mut c_double,
        serr: *mut c_char,
    ) -> c_int;
    /// `tret` has room for ten doubles, the first is the moment of the greatest eclipse.
    pub fn swe_sol_eclipse_when_glob(
        jd_start: c_double,
        flags: c_int,
        kinds: c_int,
        tret: *mut c_double,
        backward: c_int,
        serr: *mut c_char,
    ) -> c_int;
    /// `tret` has room for ten doubles, the first is the moment of the greatest eclipse.
    pub fn swe_lun_eclipse_when(
        jd_start: c_double,
        flags: c_int,
        kinds: c_int,
        tret: *mut c_double,
        backward: c_int,
        serr: *mut c_char,
    ) -> c_int;
    /// `geopos` and `attr` have room for ten and twenty doubles.
    pub fn swe_sol_eclipse_where(
        jd_ut: c_double,
        flags: c_int,
        geopos: *mut c_double,
        attr: *mut c_double,
        serr: *mut c_char,
    ) -> c_int;
    /// `geopos` holds three doubles, `attr` has room for twenty.
    pub fn swe_lun_eclipse_how(
        jd_ut: c_double,
        flags: c_int,
        geopos: *mut c_double,
        attr: *mut c_double,
        serr: *mut c_char,
    ) -> c_int;
    pub fn swe_deltat_ex(jd_ut: c_double, flags: c_int, serr: *mut c_char) -> c_double;
    pub fn swe_close();
}
