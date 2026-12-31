//! How the kind of a chart is written in the file of a set. The identifiers and the parameters
//! never change, whatever the code and the screens call them; docs/chart-set-format.md lists them.

use astro_core::{
    BaresmaWay, Body, ChartKind, DirectionWay, Period, ProgressionWay, ThematicTarget,
};
use serde_json::{Map, Value, json};

use crate::ChartFault;

const PERIODS: [(Period, &str); 14] = [
    (Period::TropicalYear, "tropical_year"),
    (Period::SiderealYear, "sidereal_year"),
    (Period::AnomalisticYear, "anomalistic_year"),
    (Period::DraconicYear, "draconic_year"),
    (Period::LunarYear, "lunar_year"),
    (Period::TropicalMonth, "tropical_month"),
    (Period::SiderealMonth, "sidereal_month"),
    (Period::AnomalisticMonth, "anomalistic_month"),
    (Period::DraconicMonth, "draconic_month"),
    (Period::SynodicMonth, "synodic_month"),
    (Period::Day, "day"),
    (Period::SiderealDay, "sidereal_day"),
    (Period::Hour, "hour"),
    (Period::TrueDay, "true_day"),
];

/// The nodes stand on cusps of thematic charts only.
const OBJECTS: [(Body, &str); 12] = [
    (Body::Sun, "sun"),
    (Body::Moon, "moon"),
    (Body::Mercury, "mercury"),
    (Body::Venus, "venus"),
    (Body::Mars, "mars"),
    (Body::Jupiter, "jupiter"),
    (Body::Saturn, "saturn"),
    (Body::Uranus, "uranus"),
    (Body::Neptune, "neptune"),
    (Body::Pluto, "pluto"),
    (Body::NorthNode, "north_node"),
    (Body::SouthNode, "south_node"),
];
const PLANETS: usize = 10;

/// Kinds without parameters.
const PLAIN: [(ChartKind, &str); 31] = [
    (ChartKind::Natal, "natal"),
    (ChartKind::Transit, "transit"),
    (ChartKind::ReverseTransit, "transit.reverse"),
    (ChartKind::PhaseLunar, "return.moon_phase"),
    (ChartKind::MiniSolar, "return.sun_in_signs"),
    (ChartKind::Rudhyar, "progression.rudhyar"),
    (
        progression(ProgressionWay::DayForMonth),
        "progression.day_for_month",
    ),
    (
        progression(ProgressionWay::DayForMonthSolarArc),
        "progression.day_for_month.solar_arc",
    ),
    (
        progression(ProgressionWay::DayForWeek),
        "progression.day_for_week",
    ),
    (
        progression(ProgressionWay::DayForWeekSolarArc),
        "progression.day_for_week.solar_arc",
    ),
    (
        progression(ProgressionWay::MonthForYear),
        "progression.month_for_year",
    ),
    (
        progression(ProgressionWay::DayForYearSolarArc),
        "progression.day_for_year.solar_arc",
    ),
    (
        progression(ProgressionWay::MidheavenBySun),
        "progression.midheaven_by_sun",
    ),
    (
        progression(ProgressionWay::SpbaaSlow),
        "progression.spbaa.slow",
    ),
    (
        progression(ProgressionWay::SpbaaFast),
        "progression.spbaa.fast",
    ),
    (progression(ProgressionWay::Karmic), "progression.karmic"),
    (
        progression(ProgressionWay::KarmicNine),
        "progression.karmic.nine",
    ),
    (
        progression(ProgressionWay::Goloushkin),
        "progression.goloushkin",
    ),
    (direction(DirectionWay::Mirror), "direction.mirror"),
    (direction(DirectionWay::Retrograde), "direction.retrograde"),
    (direction(DirectionWay::Karmic), "direction.karmic"),
    (direction(DirectionWay::Antiscia), "antiscia"),
    (direction(DirectionWay::Contrantiscia), "contrantiscia"),
    (ChartKind::PrenatalMirror, "prenatal_mirror"),
    (ChartKind::Draconic, "draconic"),
    (baresma(BaresmaWay::Sign), "baresma.sign"),
    (
        baresma(BaresmaWay::SignFromAries),
        "baresma.sign_from_aries",
    ),
    (baresma(BaresmaWay::Degree), "baresma.degree"),
    (ChartKind::Eclipse, "eclipse"),
    (ChartKind::Composite, "composite"),
    (ChartKind::Average, "average"),
];

const fn progression(way: ProgressionWay) -> ChartKind {
    ChartKind::FixedProgression { way }
}

const fn direction(way: DirectionWay) -> ChartKind {
    ChartKind::FixedDirection { way }
}

const fn baresma(way: BaresmaWay) -> ChartKind {
    ChartKind::Baresma { way }
}

fn name_of<T: PartialEq>(list: &[(T, &'static str)], value: &T) -> &'static str {
    let found = list.iter().find(|(v, _)| v == value);
    found.expect("every value has a name, the tests check it").1
}

pub(crate) fn write(kind: ChartKind) -> Value {
    let period = |p: Period| name_of(&PERIODS, &p);
    // Lilith and the wheel of Fortune have no returns; `check` refuses the empty name.
    let object = |b: Body| OBJECTS.iter().find(|(v, _)| *v == b).map(|(_, n)| *n);
    match kind {
        ChartKind::Return { planet, skip } => {
            json!({"id": "return", "planet": object(planet), "skip": skip})
        }
        ChartKind::NodeReturn { number } => json!({"id": "return.node", "number": number}),
        ChartKind::Progression {
            amount,
            unit,
            life_amount,
            life_unit,
        } => json!({
            "id": "progression.custom",
            "amount": amount,
            "unit": period(unit),
            "life_amount": life_amount,
            "life_unit": period(life_unit),
        }),
        ChartKind::ArcProgression {
            degrees,
            life_amount,
            life_unit,
        } => json!({
            "id": "progression.midheaven",
            "degrees": degrees,
            "life_amount": life_amount,
            "life_unit": period(life_unit),
        }),
        ChartKind::Direction { degrees, period: p } => {
            json!({"id": "direction.custom", "degrees": degrees, "period": period(p)})
        }
        ChartKind::Profection { degrees, period: p } => {
            json!({"id": "direction.profection", "degrees": degrees, "period": period(p)})
        }
        ChartKind::ArcDirection {
            planet,
            day_for_year,
        } => json!({
            "id": "direction.arc",
            "planet": object(planet),
            "day_for_year": day_for_year,
        }),
        ChartKind::Thematic { target, cusp } => match target {
            ThematicTarget::Object { body } => {
                json!({"id": "thematic.object", "object": object(body), "cusp": cusp})
            }
            // People count the signs from one.
            ThematicTarget::Sign { sign } => {
                json!({"id": "thematic.sign", "sign": u32::from(sign) + 1, "cusp": cusp})
            }
        },
        plain => json!({"id": name_of(&PLAIN, &plain)}),
    }
}

/// Reads a kind and refuses everything that is not in the description of the format.
pub(crate) fn read(value: &Value) -> Result<ChartKind, ChartFault> {
    let mut fields = Fields(value.as_object().cloned().ok_or_else(|| bad("kind"))?);
    let id = fields.take("id", |v| v.as_str().map(str::to_owned))?;
    let kind = match id.as_str() {
        "return" => ChartKind::Return {
            planet: fields.object("planet", PLANETS)?,
            skip: fields.take("skip", |v| i32::try_from(v.as_i64()?).ok())?,
        },
        "return.node" => ChartKind::NodeReturn {
            number: fields.whole("number", 0, u8::MAX)?,
        },
        "progression.custom" => ChartKind::Progression {
            amount: fields.positive("amount")?,
            unit: fields.period("unit")?,
            life_amount: fields.positive("life_amount")?,
            life_unit: fields.period("life_unit")?,
        },
        "progression.midheaven" => ChartKind::ArcProgression {
            degrees: fields.positive("degrees")?,
            life_amount: fields.positive("life_amount")?,
            life_unit: fields.period("life_unit")?,
        },
        "direction.custom" => ChartKind::Direction {
            degrees: fields.degrees()?,
            period: fields.long_period()?,
        },
        "direction.profection" => ChartKind::Profection {
            degrees: fields.degrees()?,
            period: fields.long_period()?,
        },
        "direction.arc" => ChartKind::ArcDirection {
            planet: fields.object("planet", PLANETS)?,
            day_for_year: fields.take("day_for_year", Value::as_bool)?,
        },
        "thematic.object" => ChartKind::Thematic {
            target: ThematicTarget::Object {
                body: fields.object("object", OBJECTS.len())?,
            },
            cusp: fields.whole("cusp", 1, 12)?,
        },
        "thematic.sign" => ChartKind::Thematic {
            target: ThematicTarget::Sign {
                sign: fields.whole("sign", 1, 12)? - 1,
            },
            cusp: fields.whole("cusp", 1, 12)?,
        },
        plain => {
            let found = PLAIN.iter().find(|(_, name)| *name == plain);
            found.ok_or(ChartFault::UnknownKind { kind: id })?.0
        }
    };
    match fields.0.keys().next() {
        Some(extra) => Err(bad(extra)),
        None => Ok(kind),
    }
}

/// Whether a file with this kind could be opened again.
pub(crate) fn check(kind: ChartKind) -> Result<(), ChartFault> {
    read(&write(kind)).map(|again| debug_assert_eq!(again, kind))
}

fn bad(name: &str) -> ChartFault {
    ChartFault::BadParameter {
        name: name.to_owned(),
    }
}

/// Every parameter is taken out once, so what is left was not expected.
struct Fields(Map<String, Value>);

impl Fields {
    fn take<T>(&mut self, name: &str, read: impl Fn(&Value) -> Option<T>) -> Result<T, ChartFault> {
        let value = self.0.remove(name);
        value.as_ref().and_then(read).ok_or_else(|| bad(name))
    }

    fn whole(&mut self, name: &str, from: u8, to: u8) -> Result<u8, ChartFault> {
        self.take(name, |v| {
            let n = u8::try_from(v.as_u64()?).ok()?;
            (from..=to).contains(&n).then_some(n)
        })
    }

    fn positive(&mut self, name: &str) -> Result<f64, ChartFault> {
        self.take(name, |v| v.as_f64().filter(|x| *x > 0.0))
    }

    fn degrees(&mut self) -> Result<f64, ChartFault> {
        self.take("degrees", Value::as_f64)
    }

    fn period(&mut self, name: &str) -> Result<Period, ChartFault> {
        self.take(name, |v| by_name(&PERIODS, v))
    }

    /// Directions do not count by hours and true days.
    fn long_period(&mut self) -> Result<Period, ChartFault> {
        self.take("period", |v| {
            by_name(&PERIODS, v).filter(|p| !matches!(p, Period::Hour | Period::TrueDay))
        })
    }

    fn object(&mut self, name: &str, count: usize) -> Result<Body, ChartFault> {
        self.take(name, |v| by_name(&OBJECTS[..count], v))
    }
}

fn by_name<T: Copy>(list: &[(T, &str)], value: &Value) -> Option<T> {
    let name = value.as_str()?;
    list.iter().find(|(_, n)| *n == name).map(|(v, _)| *v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_parameters() -> Vec<ChartKind> {
        let mut kinds = vec![
            ChartKind::NodeReturn { number: 3 },
            ChartKind::Progression {
                amount: 1.0 / 3.0,
                unit: Period::TrueDay,
                life_amount: 2.0,
                life_unit: Period::Hour,
            },
            ChartKind::ArcProgression {
                degrees: 0.985_6,
                life_amount: 1.0,
                life_unit: Period::TropicalYear,
            },
        ];
        for (body, _) in OBJECTS {
            let target = ThematicTarget::Object { body };
            kinds.push(ChartKind::Thematic { target, cusp: 10 });
        }
        for sign in 0..12 {
            let target = ThematicTarget::Sign { sign };
            kinds.push(ChartKind::Thematic { target, cusp: 1 });
        }
        for (planet, _) in &OBJECTS[..PLANETS] {
            let planet = *planet;
            kinds.push(ChartKind::Return { planet, skip: -2 });
            kinds.push(ChartKind::ArcDirection {
                planet,
                day_for_year: true,
            });
        }
        for (period, _) in &PERIODS[..12] {
            let (degrees, period) = (-30.0, *period);
            kinds.push(ChartKind::Direction { degrees, period });
            kinds.push(ChartKind::Profection { degrees, period });
        }
        kinds
    }

    #[test]
    fn every_kind_comes_back() {
        let plain = PLAIN.iter().map(|(kind, _)| *kind);
        for kind in plain.chain(with_parameters()) {
            let written = write(kind);
            assert_eq!(read(&written).unwrap(), kind);

            let mut extra = written.clone();
            extra["more"] = 1.into();
            assert_eq!(read(&extra), Err(bad("more")));
            for name in written.as_object().unwrap().keys() {
                let mut missing = written.clone();
                missing.as_object_mut().unwrap().remove(name);
                assert_eq!(read(&missing), Err(bad(name)));
            }
        }
    }

    #[test]
    fn identifiers_are_not_repeated() {
        let mut ids: Vec<_> = PLAIN.iter().map(|(_, id)| *id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), PLAIN.len());
    }

    #[test]
    fn unusable_parameters_are_refused() {
        for (text, field) in [
            (
                r#"{"id":"return","planet":"north_node","skip":0}"#,
                "planet",
            ),
            (r#"{"id":"return","planet":"sun","skip":0.5}"#, "skip"),
            (r#"{"id":"return.node","number":-1}"#, "number"),
            (
                r#"{"id":"direction.custom","degrees":1,"period":"hour"}"#,
                "period",
            ),
            (
                r#"{"id":"direction.custom","degrees":"1","period":"day"}"#,
                "degrees",
            ),
            (r#"{"id":"thematic.sign","sign":13,"cusp":1}"#, "sign"),
            (r#"{"id":"thematic.sign","sign":1,"cusp":0}"#, "cusp"),
            (r#""natal""#, "kind"),
        ] {
            let value = serde_json::from_str(text).unwrap();
            assert_eq!(read(&value), Err(bad(field)), "{text}");
        }
        let unknown = ChartFault::UnknownKind {
            kind: "progression.new".into(),
        };
        assert_eq!(read(&json!({"id": "progression.new"})), Err(unknown));
        assert_eq!(
            check(ChartKind::Direction {
                degrees: f64::NAN,
                period: Period::Day
            }),
            Err(bad("degrees"))
        );
    }
}
