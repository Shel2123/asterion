//! The single entry to the engine for any interface. Only conversions and wiring live here.

mod types;

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use astro_core::{
    Aspect, Body, Chart, ChartInput, ChartKind, ChartOutcome, Condition, Crosses, Eclipse,
    Ephemeris, EphemerisError, HoraryAnalysis, HouseSystem, LinkError, OrbScheme, PairMember, Part,
    ReturnMoment, SetError, Settings, Side, SignEvent,
};
use geo_time::{
    Cities, City, CityError, Civil, LocalResolution, Moment, TimeError, TimeUnit, Zones,
};
use storage::{
    ChartDraft, ChartFault, ChartGroup, ChartSet, Client, ClientDraft, Collection, EditedChart,
    ImportReport, ImportedSet, ObjectRules, PanelContent, Place, Profile, ProfileEdit,
    ProfileFolder, ProfileList, RecordFilter, SettingField, SourceVersion, Store, StoreError,
    Style, StyleFolder, StyleList, StyledChart, TakenProfile, TakenStyle, TimeChoice,
};

uniffi::setup_scaffolding!();

/// Errors by what the user can do about them. `detail` is for the log, the texts for people
/// belong to the interface.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum EngineError {
    #[error("calculation: {detail}")]
    Calculation { detail: String },
    #[error("bundled data: {detail}")]
    Data { detail: String },
    #[error("the date or time does not exist")]
    BadTime,
    #[error("dates before 1583 are not supported")]
    TooEarly,
    #[error("the UTC offset is out of range")]
    BadOffset,
    #[error("the place is out of range")]
    BadPlace,
    #[error("the time must be confirmed first")]
    TimeNotConfirmed,
    #[error("record not found")]
    NotFound,
    #[error("the record cannot be moved into itself")]
    BadParent,
    #[error("this is not a Sotis database")]
    NotSotis,
    #[error("Sotis record {record}: unexpected value in the column {column}")]
    BadSource { record: String, column: String },
    #[error("the database {name} in the file is damaged")]
    DamagedExport { name: String },
    #[error("only a folder with records can become a database")]
    EmptyFolder,
    #[error("the last database cannot be deleted")]
    LastCollection,
    #[error("the written data differs from the original, nothing was changed")]
    WrittenWrong,
    #[error("this is not a backup of this program, or the file is damaged")]
    BadBackup,
    #[error("this is not a set of charts, or the file is damaged")]
    BadSet,
    #[error("the chart {chart} of the file has the unknown kind {kind}")]
    UnknownKind { chart: String, kind: String },
    #[error("the chart {chart} of the file has a bad parameter {parameter}")]
    BadParameter { chart: String, parameter: String },
    #[error("this is not a screen profile, or the file is damaged")]
    BadProfile,
    #[error("there are no profiles of Sotis in the folder")]
    NoProfiles,
    #[error("this is not a style, or the file is damaged")]
    BadStyle,
    #[error("there are no styles of Sotis in the folder")]
    NoStyles,
    #[error("this is not a file of Sotis charts, or it is damaged")]
    NotSmh,
    #[error("no chart of the file can be opened")]
    NoCharts,
    #[error("links between charts: {detail}")]
    BadLinks { detail: String },
    #[error("the file was made by a newer version of the program")]
    TooNew,
    #[error("storage: {detail}")]
    Storage { detail: String },
}

impl From<EphemerisError> for EngineError {
    fn from(e: EphemerisError) -> Self {
        match e {
            EphemerisError::MissingFile(_) | EphemerisError::BadPath(_) => Self::Data {
                detail: e.to_string(),
            },
            _ => Self::Calculation {
                detail: e.to_string(),
            },
        }
    }
}

impl From<CityError> for EngineError {
    fn from(e: CityError) -> Self {
        Self::Data {
            detail: e.to_string(),
        }
    }
}

impl From<TimeError> for EngineError {
    fn from(e: TimeError) -> Self {
        match e {
            TimeError::BadDate => Self::BadTime,
            TimeError::TooEarly => Self::TooEarly,
            TimeError::BadOffset => Self::BadOffset,
            TimeError::UnknownZone(_) => Self::Data {
                detail: e.to_string(),
            },
        }
    }
}

impl From<StoreError> for EngineError {
    fn from(e: StoreError) -> Self {
        match e {
            StoreError::Time(e) => e.into(),
            StoreError::NotFound => Self::NotFound,
            StoreError::BadSource { record, column, .. } => Self::BadSource {
                record,
                column: column.to_owned(),
            },
            StoreError::NotSotis => Self::NotSotis,
            StoreError::BadSignature(name) => Self::DamagedExport { name },
            StoreError::EmptyFolder => Self::EmptyFolder,
            StoreError::LastCollection => Self::LastCollection,
            StoreError::WrittenWrong => Self::WrittenWrong,
            StoreError::BadBackup => Self::BadBackup,
            StoreError::TooNew => Self::TooNew,
            StoreError::BadSet => Self::BadSet,
            StoreError::BadChart { name: chart, fault } => match fault {
                ChartFault::UnknownKind { kind } => Self::UnknownKind { chart, kind },
                ChartFault::BadParameter { name } => Self::BadParameter {
                    chart,
                    parameter: name,
                },
            },
            StoreError::BadProfile => Self::BadProfile,
            StoreError::NoProfiles => Self::NoProfiles,
            StoreError::BadStyle => Self::BadStyle,
            StoreError::NoStyles => Self::NoStyles,
            StoreError::NotSmh => Self::NotSmh,
            StoreError::NoCharts => Self::NoCharts,
            StoreError::Links(e) => e.into(),
            StoreError::BadPlace => Self::BadPlace,
            StoreError::BadParent => Self::BadParent,
            StoreError::Database(_) | StoreError::Settings(_) | StoreError::Io(_) => {
                Self::Storage {
                    detail: e.to_string(),
                }
            }
        }
    }
}

impl From<LinkError> for EngineError {
    fn from(e: LinkError) -> Self {
        Self::BadLinks {
            detail: e.to_string(),
        }
    }
}

impl From<SetError> for EngineError {
    fn from(e: SetError) -> Self {
        match e {
            SetError::Links(e) => e.into(),
            SetError::Ephemeris(e) => e.into(),
        }
    }
}

type Result<T> = std::result::Result<T, EngineError>;

#[derive(uniffi::Object)]
pub struct Engine {
    ephemeris: Ephemeris,
    cities: Cities,
    zones: Zones,
    store: Mutex<Store>,
    profiles: ProfileFolder,
    styles: StyleFolder,
    /// The chosen style. The store keeps its name between launches.
    style: Mutex<Option<Style>>,
}

impl Engine {
    fn store(&self) -> MutexGuard<'_, Store> {
        // Every write is a transaction, so a panic cannot leave the store half-changed.
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn style(&self) -> MutexGuard<'_, Option<Style>> {
        // The value is replaced whole, so a panic cannot leave it half-changed.
        self.style.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A style whose file is gone is no style.
    fn read_style(&self) -> Result<()> {
        let name = self.store().chosen_style()?;
        let style = match name {
            Some(name) => self
                .styles
                .list()?
                .styles
                .into_iter()
                .find(|s| s.name == name),
            None => None,
        };
        *self.style() = style;
        Ok(())
    }

    /// Nothing for a record whose time is not confirmed.
    fn chart_of(&self, client: &Client) -> Result<Option<Chart>> {
        let (Some(jd_ut), Some(place), true) = (
            client.jd_ut,
            &client.place,
            client.time_status.allows_chart(),
        ) else {
            return Ok(None);
        };
        let input = ChartInput {
            jd_ut,
            latitude: place.latitude,
            longitude: place.longitude,
        };
        let chart = astro_core::calculate(&self.ephemeris, input, &client.settings)?;
        Ok(Some(chart))
    }
}

#[uniffi::export]
impl Engine {
    /// `data_dir` holds the read-only data of the program, `database` is the user's file.
    #[uniffi::constructor]
    pub fn new(data_dir: String, database: String) -> Result<Arc<Self>> {
        let data = Path::new(&data_dir);
        let database = Path::new(&database);
        let engine = Self {
            ephemeris: Ephemeris::open(&data.join("ephe"))?,
            cities: Cities::open(&data.join("cities.sqlite"))?,
            zones: Zones::default(),
            store: Mutex::new(Store::open(database)?),
            profiles: ProfileFolder::new(database.with_file_name("Profiles")),
            styles: StyleFolder::new(database.with_file_name("Styles")),
            style: Mutex::new(None),
        };
        engine.read_style()?;
        Ok(Arc::new(engine))
    }

    // Styles

    pub fn styles(&self) -> Result<StyleList> {
        Ok(self.styles.list()?)
    }

    /// Takes the styles from the folder of Sotis, which is only read. A chosen style may change.
    pub fn take_styles(&self, folder: String) -> Result<Vec<TakenStyle>> {
        let taken = self.styles.take_from_sotis(Path::new(&folder))?;
        self.read_style()?;
        Ok(taken)
    }

    pub fn chosen_style(&self) -> Option<Style> {
        self.style().clone()
    }

    /// Nothing takes the style off, and every chart is again what it was before.
    pub fn choose_style(&self, name: Option<String>) -> Result<()> {
        self.store().choose_style(name.as_deref())?;
        self.read_style()
    }

    /// The chart as it is calculated: the style and the house system of the profile lie over the
    /// saved settings, except the user's `own`. Nothing as `own` means that it was never noted.
    pub fn styled(
        &self,
        chart: ChartDraft,
        own: Option<Vec<SettingField>>,
        houses_of_profile: Option<HouseSystem>,
    ) -> Result<StyledChart> {
        let general = self.default_settings()?;
        let style = self.style();
        Ok(StyledChart::new(
            chart,
            own,
            &general,
            style.as_ref(),
            houses_of_profile,
        ))
    }

    /// What an edit leaves in the chart. The user saw it as `shown` and made `result` of it.
    pub fn edited(
        &self,
        saved: ChartDraft,
        own: Option<Vec<SettingField>>,
        shown: ChartDraft,
        result: ChartDraft,
    ) -> Result<EditedChart> {
        let general = self.default_settings()?;
        Ok(EditedChart::new(&saved, own, &general, &shown, result))
    }

    // Screen profiles

    /// The usual one comes first.
    pub fn built_in_profiles(&self) -> Vec<Profile> {
        storage::built_in_profiles()
    }

    pub fn profiles(&self) -> Result<ProfileList> {
        Ok(self.profiles.list()?)
    }

    /// Takes the profiles from the folder of Sotis, which is only read.
    pub fn take_profiles(&self, folder: String) -> Result<Vec<TakenProfile>> {
        Ok(self.profiles.take_from_sotis(Path::new(&folder))?)
    }

    pub fn save_profile(&self, profile: Profile) -> Result<()> {
        Ok(self.profiles.save_own(&profile)?)
    }

    /// The changed profile. The given one stays when the change is impossible.
    pub fn edited_profile(&self, profile: Profile, edit: ProfileEdit) -> Result<Profile> {
        Ok(edit.apply(&profile)?)
    }

    /// The most charts a panel with such content can show.
    pub fn chart_limit(&self, content: PanelContent) -> u32 {
        u32::try_from(content.chart_limit()).unwrap_or(u32::MAX)
    }

    pub fn delete_profile(&self, name: String) -> Result<()> {
        Ok(self.profiles.delete_own(&name)?)
    }

    /// The charts a panel shows, as places in the list of slots, the main one first.
    pub fn panel_charts(&self, profile: Profile, screen: u32, panel: u32) -> Vec<u32> {
        profile.charts_of(screen as usize, panel)
    }

    /// The charts a profile makes from the chosen ones, numbered from `first_id`.
    pub fn made_charts(
        &self,
        profile: Profile,
        chosen: Vec<ChartDraft>,
        first_id: u32,
    ) -> Result<Vec<ChartDraft>> {
        let settings = self.default_settings()?;
        Ok(profile.made_charts(&chosen, first_id, &settings)?)
    }

    pub fn chart_group(&self, kind: ChartKind) -> ChartGroup {
        ChartGroup::of(kind)
    }

    pub fn usual_kind(&self, group: ChartGroup) -> ChartKind {
        group.usual_kind()
    }

    /// The chart without what the profile hides. Where the profile does not say which planets it
    /// shows, the style does.
    pub fn with_rules(
        &self,
        mut chart: Chart,
        mut rules: ObjectRules,
        named: Vec<PairMember>,
    ) -> Chart {
        if rules.only.is_empty()
            && let Some(style) = self.style().as_ref()
        {
            rules.only.clone_from(&style.objects);
        }
        rules.apply(&mut chart, &named);
        chart
    }

    /// Planets by elements and crosses.
    pub fn crosses(&self, chart: Chart, with_angles: bool) -> Crosses {
        astro_core::crosses(&chart, with_angles)
    }

    // Charts

    /// The chart of a saved record. Uses only the saved moment, place and settings.
    pub fn chart(&self, client_id: i64) -> Result<Chart> {
        let client = self.store().client(client_id)?;
        let chart = self
            .chart_of(&client)?
            .ok_or(EngineError::TimeNotConfirmed)?;
        if client.ephemeris_version != chart.ephemeris_version {
            self.store()
                .record_ephemeris(client_id, &chart.ephemeris_version)?;
        }
        Ok(chart)
    }

    /// A chart that is not in the database.
    pub fn draft_chart(&self, draft: ClientDraft) -> Result<Chart> {
        let moment = geo_time::jd_of(draft.time.local, draft.time.offset_seconds)?;
        let input = ChartInput {
            jd_ut: moment.jd_ut,
            latitude: draft.place.latitude,
            longitude: draft.place.longitude,
        };
        Ok(astro_core::calculate(
            &self.ephemeris,
            input,
            &draft.settings,
        )?)
    }

    /// Every chart of a set, in the order given. One that fails takes only its dependents with it.
    pub fn calculate_set(&self, mut charts: Vec<ChartDraft>) -> Result<Vec<ChartOutcome>> {
        storage::follow_sources(&mut charts, &self.zones)?;
        let specs = storage::specs(&charts)?;
        Ok(astro_core::calculate_set(&self.ephemeris, &specs)?)
    }

    /// The same charts, where those with a source have its clock time.
    pub fn follow_sources(&self, mut charts: Vec<ChartDraft>) -> Result<Vec<ChartDraft>> {
        storage::follow_sources(&mut charts, &self.zones)?;
        Ok(charts)
    }

    /// Charts that depend on this one, also through others.
    pub fn dependents(&self, charts: Vec<ChartDraft>, id: u32) -> Result<Vec<u32>> {
        Ok(astro_core::dependents(&storage::specs(&charts)?, id))
    }

    /// Charts that this one may be based on without a cycle.
    pub fn possible_bases(&self, charts: Vec<ChartDraft>, id: u32) -> Result<Vec<u32>> {
        Ok(astro_core::possible_bases(&storage::specs(&charts)?, id))
    }

    /// Returns around the event of a chart, up to `count` on each side.
    pub fn returns_of(
        &self,
        charts: Vec<ChartDraft>,
        id: u32,
        count: u32,
    ) -> Result<Vec<ReturnMoment>> {
        let specs = storage::specs(&charts)?;
        Ok(astro_core::returns_of(&self.ephemeris, &specs, id, count)?)
    }

    /// Aspects of the first chart to the second one, by the orbs of the first.
    pub fn aspects_between(&self, first: Side, second: Side) -> Vec<Aspect> {
        astro_core::aspects_between(&first, &second)
    }

    /// Aspects of the cusps of the first chart to the second one.
    pub fn cusp_aspects_between(&self, first: Side, second: Side) -> Vec<Aspect> {
        astro_core::cusp_aspects_between(&first, &second)
    }

    /// Orbs inside a chart of this kind as installed.
    pub fn inner_orbs(&self, kind: ChartKind) -> OrbScheme {
        kind.inner_orbs()
    }

    /// Orbs of a chart of this kind towards other charts as installed.
    pub fn cross_orbs(&self, kind: ChartKind) -> OrbScheme {
        kind.cross_orbs()
    }

    pub fn save_set(&self, set: ChartSet, file: String) -> Result<()> {
        Ok(set.write(Path::new(&file))?)
    }

    pub fn open_set(&self, file: String) -> Result<ChartSet> {
        Ok(ChartSet::read(Path::new(&file))?)
    }

    /// Whether the file is of an older version, which older builds stop opening once it is saved.
    pub fn is_old_set(&self, file: String) -> bool {
        storage::is_old_set(Path::new(&file))
    }

    /// Eclipses anywhere on the Earth between two moments, in the order of time.
    pub fn eclipses(&self, from: f64, to: f64) -> Result<Vec<Eclipse>> {
        Ok(astro_core::eclipses(&self.ephemeris, from, to)?)
    }

    /// Charts saved by Sotis. The file is only read.
    pub fn import_smh(&self, file: String) -> Result<ImportedSet> {
        let settings = self.store().default_settings()?;
        Ok(ChartSet::read_smh(
            Path::new(&file),
            &self.zones,
            &settings,
        )?)
    }

    /// Ingresses, turns and exact aspects of the seven planets while they stay in their signs.
    pub fn sign_events(&self, input: ChartInput, settings: Settings) -> Result<Vec<SignEvent>> {
        Ok(astro_core::sign_events(&self.ephemeris, input, &settings)?)
    }

    /// How light passes between two of the seven planets, and their receptions.
    pub fn horary_analysis(
        &self,
        chart: Chart,
        first: Body,
        second: Body,
    ) -> Result<HoraryAnalysis> {
        Ok(astro_core::horary_analysis(
            &self.ephemeris,
            &chart,
            first,
            second,
        )?)
    }

    /// Parts counted from another cusp, 1..=12, instead of the ascendant.
    pub fn parts_from_cusp(&self, chart: Chart, first_cusp: u8) -> Vec<Part> {
        astro_core::parts_from_cusp(&chart, first_cusp)
    }

    // Search

    /// Records to check with `matches`, one by one, so the interface can show progress and stop.
    pub fn search_records(&self, filter: RecordFilter) -> Result<Vec<Client>> {
        Ok(self.store().filter(&filter)?)
    }

    /// Whether every condition holds. Nothing when the time of the record is not confirmed.
    pub fn matches(&self, client: Client, conditions: Vec<Condition>) -> Result<Option<bool>> {
        let chart = self.chart_of(&client)?;
        Ok(chart.map(|chart| conditions.iter().all(|c| c.holds(&chart))))
    }

    // Settings

    pub fn default_settings(&self) -> Result<Settings> {
        Ok(self.store().default_settings()?)
    }

    pub fn set_default_settings(&self, settings: Settings) -> Result<()> {
        Ok(self.store().set_default_settings(&settings)?)
    }

    /// Settings of the program as installed.
    pub fn factory_settings(&self) -> Settings {
        Settings::default()
    }

    // Places and time

    pub fn search_cities(&self, query: String, limit: u32) -> Result<Vec<City>> {
        Ok(self.cities.search(&query, limit)?)
    }

    /// Places of the records edited last, without repeats.
    pub fn recent_places(&self, limit: u32) -> Result<Vec<Place>> {
        Ok(self.store().recent_places(limit)?)
    }

    pub fn zone_at(&self, latitude: f64, longitude: f64) -> Option<String> {
        self.zones.at(latitude, longitude)
    }

    pub fn zone_names(&self) -> Vec<String> {
        self.zones.names()
    }

    pub fn resolve_local(&self, zone: String, local: Civil) -> Result<LocalResolution> {
        Ok(self.zones.resolve(&zone, local)?)
    }

    /// The clock of a place at an instant, for a chart of the present moment.
    pub fn time_at(&self, jd_ut: f64, zone: String) -> Result<TimeChoice> {
        let (local, offset_seconds) = self.zones.clock_at(jd_ut, Some(&zone), 0)?;
        Ok(TimeChoice {
            local,
            zone: Some(zone),
            offset_seconds,
        })
    }

    pub fn shift_time(&self, time: TimeChoice, unit: TimeUnit, amount: i32) -> Result<TimeChoice> {
        let (local, offset_seconds) = self.zones.shift(
            time.local,
            time.offset_seconds,
            time.zone.as_deref(),
            unit,
            amount,
        )?;
        Ok(TimeChoice {
            local,
            offset_seconds,
            ..time
        })
    }

    pub fn moment(&self, local: Civil, offset_seconds: i32) -> Result<Moment> {
        Ok(geo_time::jd_of(local, offset_seconds)?)
    }

    /// The clock reading at an instant; a zero offset gives UTC.
    pub fn civil(&self, moment: Moment) -> Result<Civil> {
        Ok(geo_time::civil_at(moment)?)
    }

    // Records

    pub fn collections(&self) -> Result<Vec<Collection>> {
        Ok(self.store().collections()?)
    }

    pub fn add_collection(&self, name: String) -> Result<i64> {
        Ok(self.store().add_collection(&name)?)
    }

    pub fn rename_collection(&self, id: i64, name: String) -> Result<()> {
        Ok(self.store().rename_collection(id, &name)?)
    }

    pub fn clients(&self, collection_id: i64) -> Result<Vec<Client>> {
        Ok(self.store().clients(collection_id)?)
    }

    pub fn client(&self, id: i64) -> Result<Client> {
        Ok(self.store().client(id)?)
    }

    pub fn add_client(
        &self,
        collection_id: i64,
        parent_id: Option<i64>,
        draft: ClientDraft,
    ) -> Result<i64> {
        Ok(self.store().add_client(collection_id, parent_id, &draft)?)
    }

    pub fn add_folder(
        &self,
        collection_id: i64,
        parent_id: Option<i64>,
        name: String,
    ) -> Result<i64> {
        Ok(self.store().add_folder(collection_id, parent_id, &name)?)
    }

    pub fn update_client(&self, id: i64, draft: ClientDraft) -> Result<()> {
        Ok(self.store().update_client(id, &draft)?)
    }

    pub fn rename(&self, id: i64, name: String) -> Result<()> {
        Ok(self.store().rename(id, &name)?)
    }

    /// Moves a record with everything inside it, also to another database.
    pub fn move_client(&self, id: i64, collection_id: i64, parent_id: Option<i64>) -> Result<()> {
        Ok(self.store().move_client(id, collection_id, parent_id)?)
    }

    pub fn copy_client(&self, id: i64, collection_id: i64, parent_id: Option<i64>) -> Result<i64> {
        Ok(self.store().copy_client(id, collection_id, parent_id)?)
    }

    /// Turns a folder into a database.
    pub fn folder_to_collection(&self, id: i64) -> Result<i64> {
        Ok(self.store().folder_to_collection(id)?)
    }

    pub fn sort_level(
        &self,
        collection_id: i64,
        parent_id: Option<i64>,
        by_date: bool,
    ) -> Result<()> {
        Ok(self.store().sort_level(collection_id, parent_id, by_date)?)
    }

    pub fn delete_collection(&self, id: i64) -> Result<()> {
        Ok(self.store().delete_collection(id)?)
    }

    pub fn delete_client(&self, id: i64) -> Result<()> {
        Ok(self.store().delete_client(id)?)
    }

    // Import and review

    pub fn import_sotis(&self, file: String) -> Result<ImportReport> {
        Ok(self.store().import_sotis(Path::new(&file), &self.zones)?)
    }

    /// Writes databases as `.sdb`. Returns the number of records.
    pub fn export_collections(&self, ids: Vec<i64>, file: String) -> Result<u32> {
        Ok(self.store().export_collections(&ids, Path::new(&file))?)
    }

    /// Writes a folder as a database of its own.
    pub fn export_folder(&self, id: i64, file: String) -> Result<u32> {
        Ok(self.store().export_folder(id, Path::new(&file))?)
    }

    pub fn source_versions(&self, client_id: i64) -> Result<Vec<SourceVersion>> {
        Ok(self.store().source_versions(client_id, &self.zones)?)
    }

    pub fn resolve_version(&self, version_id: i64, accept: bool) -> Result<()> {
        Ok(self
            .store()
            .resolve_version(version_id, accept, &self.zones)?)
    }

    pub fn confirm_time(&self, client_id: i64, version_id: Option<i64>) -> Result<()> {
        Ok(self
            .store()
            .confirm_time(client_id, version_id, &self.zones)?)
    }

    pub fn confirm_shown_time(&self, client_id: i64) -> Result<()> {
        Ok(self.store().confirm_shown_time(client_id)?)
    }

    pub fn confirm_lost_offsets(&self, client_ids: Vec<i64>) -> Result<()> {
        Ok(self
            .store()
            .confirm_lost_offsets(&client_ids, &self.zones)?)
    }

    // Backups

    pub fn backup(&self, file: String) -> Result<()> {
        Ok(self.store().backup_to(Path::new(&file))?)
    }

    pub fn restore(&self, file: String, safety_copy: String) -> Result<()> {
        self.store()
            .restore_from(Path::new(&file), Path::new(&safety_copy))?;
        // The copy has a style of its own.
        self.read_style()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use storage::Sex;

    #[test]
    fn a_record_is_saved_reopened_and_drawn() {
        let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data");
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("app.sqlite").to_string_lossy().into_owned();
        let engine = Engine::new(data.into(), file.clone()).unwrap();

        let city = engine.search_cities("москва".into(), 1).unwrap().remove(0);
        let zone = engine.zone_at(city.latitude, city.longitude).unwrap();
        let local = Civil {
            year: 2026,
            month: 12,
            day: 25,
            hour: 6,
            minute: 54,
            second: 28,
        };
        let LocalResolution::Unique(moment) = engine.resolve_local(zone.clone(), local).unwrap()
        else {
            panic!("Moscow has no clock changes in 2026");
        };
        let place = Place {
            name: city.name,
            latitude: city.latitude,
            longitude: city.longitude,
        };
        let draft = ClientDraft {
            name: "Тест".into(),
            sex: Sex::Unspecified,
            comment: String::new(),
            time: TimeChoice {
                local,
                zone: Some(zone),
                offset_seconds: moment.offset_seconds,
            },
            place: place.clone(),
            settings: engine.default_settings().unwrap(),
        };
        let id = engine.add_client(1, None, draft).unwrap();
        let chart = engine.chart(id).unwrap();
        let saved = engine.client(id).unwrap();
        assert_eq!(saved.ephemeris_version, chart.ephemeris_version);
        assert_eq!(engine.recent_places(5).unwrap(), [place]);
        drop(engine);

        let engine = Engine::new(data.into(), file).unwrap();
        assert_eq!(engine.client(id).unwrap(), saved);
        assert_eq!(engine.chart(id).unwrap(), chart);
        let folder = engine.add_folder(1, None, "Папка".into()).unwrap();
        assert!(matches!(
            engine.chart(folder),
            Err(EngineError::TimeNotConfirmed)
        ));
    }
}
