//! Descriptions of the engine types for UniFFI. They repeat the definitions of other crates, and
//! the compiler checks that both agree. The other crates stay free of UniFFI.

use astro_core::*;
use geo_time::*;
use storage::*;

type Cusps = [f64; 12];
uniffi::custom_type!(Cusps, Vec<f64>, {
    remote,
    lower: |v| v.to_vec(),
    try_lift: |v| v.try_into().map_err(|_| uniffi::deps::anyhow::anyhow!("12 cusps expected")),
});

type OrbRow = [f64; ORB_SLOTS];
uniffi::custom_type!(OrbRow, Vec<f64>, {
    remote,
    lower: |v| v.to_vec(),
    try_lift: |v| v.try_into().map_err(|_| uniffi::deps::anyhow::anyhow!("16 orbs expected")),
});

#[uniffi::remote(Enum)]
pub enum Body {
    Sun,
    Moon,
    Mercury,
    Venus,
    Mars,
    Jupiter,
    Saturn,
    Uranus,
    Neptune,
    Pluto,
    NorthNode,
    SouthNode,
    Lilith,
    Fortune,
    Selena,
}

#[uniffi::remote(Enum)]
pub enum HouseSystem {
    Placidus,
    Koch,
    Porphyry,
    Regiomontanus,
    Campanus,
    Equal,
    EqualMidheaven,
    WholeSign,
    Alcabitius,
    Topocentric,
    Morinus,
    Meridian,
    Horizontal,
}

#[uniffi::remote(Enum)]
pub enum NodeKind {
    True,
    Mean,
}

#[uniffi::remote(Enum)]
pub enum LilithKind {
    Mean,
    Osculating,
}

#[uniffi::remote(Enum)]
pub enum Zodiac {
    Tropical,
    Sidereal(i32),
}

#[uniffi::remote(Enum)]
pub enum OrbRule {
    HalfSum,
    Larger,
    Smaller,
}

#[uniffi::remote(Record)]
pub struct AspectOrbs {
    pub angle: f64,
    pub applying: OrbRow,
    pub separating: OrbRow,
}

#[uniffi::remote(Record)]
pub struct OrbScheme {
    pub name: String,
    pub rule: OrbRule,
    pub aspects: Vec<AspectOrbs>,
}

#[uniffi::remote(Record)]
pub struct Settings {
    pub topocentric: bool,
    pub true_positions: bool,
    pub house_system: HouseSystem,
    pub node: NodeKind,
    pub lilith: LilithKind,
    pub zodiac: Zodiac,
    pub orbs: OrbScheme,
    pub major_aspects_within_signs: bool,
}

#[uniffi::remote(Record)]
pub struct ChartInput {
    pub jd_ut: f64,
    pub latitude: f64,
    pub longitude: f64,
}

#[uniffi::remote(Record)]
pub struct Position {
    pub body: Body,
    pub longitude: f64,
    pub latitude: f64,
    pub speed: f64,
    pub house: u8,
    pub antiscion: f64,
    pub stationary: bool,
}

#[uniffi::remote(Record)]
pub struct Houses {
    pub exist: bool,
    pub requested: HouseSystem,
    pub used: HouseSystem,
    pub cusps: Cusps,
    pub ascendant: f64,
    pub midheaven: f64,
}

#[uniffi::remote(Enum)]
pub enum Motion {
    Applying,
    Separating,
}

#[uniffi::remote(Enum)]
pub enum PairMember {
    Body(Body),
    Cusp(u8),
}

#[uniffi::remote(Record)]
pub struct Aspect {
    pub first: PairMember,
    pub second: PairMember,
    pub angle: f64,
    pub orb: f64,
    pub motion: Motion,
    pub exact: bool,
}

#[uniffi::remote(Enum)]
pub enum Dignity {
    Domicile,
    Exaltation,
    Triplicity,
    Term,
    Face,
    Detriment,
    Fall,
}

#[uniffi::remote(Record)]
pub struct Dignities {
    pub body: Body,
    pub held: Vec<Dignity>,
}

#[uniffi::remote(Enum)]
pub enum PartKind {
    Fortune,
    Marriage,
    Divorce,
    Dismissal,
    Surgery,
    Vocation,
    Fame,
}

#[uniffi::remote(Record)]
pub struct Part {
    pub kind: PartKind,
    pub longitude: f64,
}

#[uniffi::remote(Record)]
pub struct FixedStar {
    pub name: String,
    pub longitude: f64,
}

#[uniffi::remote(Record)]
pub struct Chart {
    pub input: ChartInput,
    pub settings: Settings,
    pub positions: Vec<Position>,
    pub extra: Vec<Position>,
    pub houses: Houses,
    pub is_day: bool,
    pub aspects: Vec<Aspect>,
    pub dignities: Vec<Dignities>,
    pub parts: Vec<Part>,
    pub stars: Vec<FixedStar>,
    pub delta_t_seconds: f64,
    pub ephemeris_version: String,
}

#[uniffi::remote(Enum)]
pub enum EventKind {
    Enters,
    Leaves,
    TurnsRetrograde,
    TurnsDirect,
    Aspect {
        other: Body,
        other_retrograde: bool,
        other_speed: f64,
        angle: f64,
    },
}

#[uniffi::remote(Record)]
pub struct SignEvent {
    pub jd_ut: f64,
    pub body: Body,
    pub retrograde: bool,
    pub speed: f64,
    pub kind: EventKind,
    pub longitude: f64,
    pub distance: Option<f64>,
}

#[uniffi::remote(Enum)]
pub enum HoraryLine {
    Event(SignEvent),
    Translation {
        planet: Body,
        possible_prohibition: Vec<Body>,
    },
    Collection {
        planet: Body,
        possible_prohibition: Vec<Body>,
    },
    Prohibition(Body),
    Turn(Body),
    Combustion(Body),
}

#[uniffi::remote(Record)]
pub struct HoraryAnalysis {
    pub lines: Vec<HoraryLine>,
    pub long_term: bool,
    pub first_in_second: Vec<Dignity>,
    pub second_in_first: Vec<Dignity>,
}

#[uniffi::remote(Enum)]
pub enum Condition {
    InSign {
        object: PairMember,
        signs: Vec<u8>,
        absent: bool,
    },
    InHouse {
        object: PairMember,
        houses: Vec<u8>,
        absent: bool,
    },
    InDegree {
        object: PairMember,
        degree: u16,
    },
    Motion {
        object: PairMember,
        retrograde: bool,
    },
    Aspect {
        first: PairMember,
        second: PairMember,
        angles: Vec<f64>,
        orb: f64,
        absent: bool,
    },
}

#[uniffi::remote(Record)]
pub struct Civil {
    pub year: i16,
    pub month: i8,
    pub day: i8,
    pub hour: i8,
    pub minute: i8,
    pub second: i8,
}

#[uniffi::remote(Enum)]
pub enum TimeUnit {
    Second,
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Year,
}

#[uniffi::remote(Record)]
pub struct Moment {
    pub jd_ut: f64,
    pub offset_seconds: i32,
}

#[uniffi::remote(Enum)]
pub enum LocalResolution {
    Unique(Moment),
    Repeated {
        first: Moment,
        second: Moment,
    },
    Skipped {
        offset_before: i32,
        offset_after: i32,
    },
}

#[uniffi::remote(Record)]
pub struct City {
    pub id: i64,
    pub name: String,
    pub latin: String,
    pub region: String,
    pub country: String,
    pub latitude: f64,
    pub longitude: f64,
    pub population: i64,
}

#[uniffi::remote(Enum)]
pub enum Sex {
    Male,
    Female,
    Unspecified,
}

#[uniffi::remote(Enum)]
pub enum TimeStatus {
    Verified,
    Confirmed,
    Unverified,
    OffsetLost,
    NeedsReview,
    Conflict,
    Missing,
}

#[uniffi::remote(Enum)]
pub enum VersionState {
    Accepted,
    Pending,
    Rejected,
}

#[uniffi::remote(Record)]
pub struct Collection {
    pub id: i64,
    pub name: String,
    pub count: u32,
    pub sorts_by_date: bool,
}

#[uniffi::remote(Record)]
pub struct Place {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
}

#[uniffi::remote(Record)]
pub struct TimeChoice {
    pub local: Civil,
    pub zone: Option<String>,
    pub offset_seconds: i32,
}

#[uniffi::remote(Record)]
pub struct Client {
    pub id: i64,
    pub collection_id: i64,
    pub parent_id: Option<i64>,
    pub is_folder: bool,
    pub name: String,
    pub sex: Sex,
    pub comment: String,
    pub local: Option<Civil>,
    pub zone: Option<String>,
    pub offset_seconds: Option<i32>,
    pub jd_ut: Option<f64>,
    pub time_status: TimeStatus,
    pub place: Option<Place>,
    pub settings: Settings,
    pub tzdb_version: String,
    pub engine_version: String,
    pub ephemeris_version: String,
    pub from_sotis: bool,
    pub sorts_by_date: bool,
    pub pending: u32,
}

#[uniffi::remote(Record)]
pub struct ClientDraft {
    pub name: String,
    pub sex: Sex,
    pub comment: String,
    pub time: TimeChoice,
    pub place: Place,
    pub settings: Settings,
}

#[uniffi::remote(Record)]
pub struct RecordFilter {
    pub collections: Vec<i64>,
    pub sexes: Vec<Sex>,
    pub comment: String,
}

#[uniffi::remote(Record)]
pub struct SourceTime {
    pub jd_ut: f64,
    pub source_offset_seconds: i32,
    pub source_local: Civil,
    pub zone: Option<String>,
    pub proposed_offset_seconds: i32,
    pub proposed_local: Civil,
}

#[uniffi::remote(Record)]
pub struct SourceVersion {
    pub id: i64,
    pub file: String,
    pub state: VersionState,
    pub name: String,
    pub comment: String,
    pub place: Option<Place>,
    pub time: Option<SourceTime>,
}

#[uniffi::remote(Record)]
pub struct ImportReport {
    pub added: u32,
    pub unchanged: u32,
    pub changed: u32,
    pub deleted_here: u32,
}

#[uniffi::remote(Enum)]
pub enum Period {
    TropicalYear,
    SiderealYear,
    AnomalisticYear,
    DraconicYear,
    LunarYear,
    TropicalMonth,
    SiderealMonth,
    AnomalisticMonth,
    DraconicMonth,
    SynodicMonth,
    Day,
    SiderealDay,
    Hour,
    TrueDay,
}

#[uniffi::remote(Enum)]
pub enum ProgressionWay {
    DayForMonth,
    DayForMonthSolarArc,
    DayForWeek,
    DayForWeekSolarArc,
    MonthForYear,
    DayForYearSolarArc,
    MidheavenBySun,
    SpbaaSlow,
    SpbaaFast,
    Karmic,
    KarmicNine,
    Goloushkin,
}

#[uniffi::remote(Enum)]
pub enum DirectionWay {
    Mirror,
    Retrograde,
    Karmic,
    Antiscia,
    Contrantiscia,
}

#[uniffi::remote(Enum)]
pub enum BaresmaWay {
    Sign,
    SignFromAries,
    Degree,
}

#[uniffi::remote(Enum)]
pub enum ThematicTarget {
    Object { body: Body },
    Sign { sign: u8 },
}

#[uniffi::remote(Enum)]
pub enum EclipseKind {
    Total,
    Partial,
    Annular,
    Hybrid,
    Penumbral,
}

#[uniffi::remote(Record)]
pub struct Eclipse {
    pub jd_ut: f64,
    pub is_solar: bool,
    pub kind: EclipseKind,
    pub saros: Option<i32>,
}

#[uniffi::remote(Enum)]
pub enum ChartKind {
    Natal,
    Transit,
    ReverseTransit,
    Return {
        planet: Body,
        skip: i32,
    },
    Rudhyar,
    Progression {
        amount: f64,
        unit: Period,
        life_amount: f64,
        life_unit: Period,
    },
    FixedProgression {
        way: ProgressionWay,
    },
    ArcProgression {
        degrees: f64,
        life_amount: f64,
        life_unit: Period,
    },
    Direction {
        degrees: f64,
        period: Period,
    },
    ArcDirection {
        planet: Body,
        day_for_year: bool,
    },
    FixedDirection {
        way: DirectionWay,
    },
    Profection {
        degrees: f64,
        period: Period,
    },
    PhaseLunar,
    MiniSolar,
    NodeReturn {
        number: u8,
    },
    PrenatalMirror,
    Draconic,
    Baresma {
        way: BaresmaWay,
    },
    Thematic {
        target: ThematicTarget,
        cusp: u8,
    },
    Eclipse,
    Composite,
    Average,
}

#[uniffi::remote(Record)]
pub struct ChartDraft {
    pub id: u32,
    pub kind: ChartKind,
    pub bases: Vec<u32>,
    pub source: Option<u32>,
    pub converse: bool,
    pub draft: ClientDraft,
    pub jd_ut: Option<f64>,
    pub cross_orbs: OrbScheme,
}

#[uniffi::remote(Record)]
pub struct ChartSet {
    pub charts: Vec<ChartDraft>,
}

#[uniffi::remote(Record)]
pub struct ImportedSet {
    pub set: ChartSet,
    pub notes: Vec<SetNote>,
}

#[uniffi::remote(Record)]
pub struct SetNote {
    pub number: u32,
    pub name: String,
    pub reason: NoteReason,
}

#[uniffi::remote(Enum)]
pub enum NoteReason {
    UnknownKind { kind: String },
    NoBase,
    BadData { field: String },
    NoOffset,
    WasVirtual,
    MeanOfOne,
}

#[uniffi::remote(Enum)]
pub enum ChartProblem {
    Base { id: u32 },
    Missing { id: u32 },
    Cycle { ids: Vec<u32> },
    NoReturn { planet: Body, next: Option<f64> },
    NoMoment,
    BadNumbers,
    Calculation { detail: String },
}

#[uniffi::remote(Enum)]
pub enum ChartOutcome {
    Ready { chart: Chart },
    Failed { problem: ChartProblem },
}

#[uniffi::remote(Record)]
pub struct ReturnMoment {
    pub jd_ut: f64,
    pub number: u32,
    pub skip: i32,
}

#[uniffi::remote(Record)]
pub struct Side {
    pub kind: ChartKind,
    pub chart: Chart,
    pub cross_orbs: OrbScheme,
}

// Screen profiles

#[uniffi::remote(Enum)]
pub enum ChartGroup {
    Natal,
    Transit,
    Progression,
    Direction,
    Return,
    Mean,
}

#[uniffi::remote(Record)]
pub struct Profile {
    pub name: String,
    pub description: String,
    pub uses_open_charts: bool,
    pub slots: Vec<ProfileSlot>,
    pub screens: Vec<ProfileScreen>,
}

#[uniffi::remote(Record)]
pub struct ProfileSlot {
    pub group: ChartGroup,
    pub kind: Option<ChartKind>,
    pub made_from: Option<MadeFrom>,
    pub objects: ObjectRules,
}

#[uniffi::remote(Enum)]
pub enum MadeFrom {
    Source { base: u32, source: u32, skip: i32 },
    Members { slots: Vec<u32> },
}

#[uniffi::remote(Record)]
pub struct ObjectRules {
    pub only: Vec<PairMember>,
    pub hidden: Vec<PairMember>,
    pub no_aspects_from: Vec<PairMember>,
    pub no_aspects_to: Vec<PairMember>,
    pub house_system: Option<HouseSystem>,
}

#[uniffi::remote(Record)]
pub struct ProfileScreen {
    pub title: String,
    pub width: f64,
    pub height: f64,
    pub panels: Vec<ProfilePanel>,
}

#[uniffi::remote(Record)]
pub struct ProfilePanel {
    pub id: u32,
    pub content: PanelContent,
    pub charts: PanelCharts,
    pub frame: PanelFrame,
    pub leads_to: Option<u32>,
}

#[uniffi::remote(Record)]
pub struct PanelFrame {
    pub side: PanelSide,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[uniffi::remote(Enum)]
pub enum PanelSide {
    Free,
    Top,
    Bottom,
    Left,
    Right,
    Whole,
}

#[uniffi::remote(Enum)]
pub enum PanelCharts {
    Own { slots: Vec<u32> },
    Of { panel: u32 },
    All,
}

#[uniffi::remote(Enum)]
pub enum WheelStart {
    Aries,
    Ascendant,
    ActiveAscendant,
    Taurus,
    Midheaven,
}

#[uniffi::remote(Enum)]
pub enum Placement {
    Start,
    Center,
    End,
}

#[uniffi::remote(Enum)]
pub enum PanelContent {
    Wheel {
        start: WheelStart,
        equal_houses: bool,
        shown: Vec<bool>,
        active: u32,
        has_switches: bool,
        harmonic: Option<f64>,
        hidden: Vec<PairMember>,
        without_aspects: Vec<PairMember>,
    },
    Positions,
    Aspects {
        from_cusps: bool,
        to_cusps: bool,
        from: Vec<PairMember>,
        to: Vec<PairMember>,
    },
    Dignities,
    Antiscia,
    StarsAndPoints,
    HigherPlanets,
    Events,
    Ruler,
    Title,
    Label {
        text: String,
        horizontal: Placement,
        vertical: Placement,
        owner: bool,
    },
    Image,
    Crosses,
    Status {
        table: u32,
    },
    Horary,
    Unsupported {
        name: String,
    },
}

#[uniffi::remote(Enum)]
pub enum ProfileEdit {
    AddSlot {
        slot: ProfileSlot,
    },
    RemoveSlot {
        slot: u32,
    },
    AddPanel {
        screen: u32,
        content: PanelContent,
    },
    RemovePanel {
        screen: u32,
        panel: u32,
    },
    PlacePanel {
        screen: u32,
        panel: u32,
        frame: PanelFrame,
    },
    FitScreen {
        screen: u32,
    },
    AddScreen {
        title: String,
    },
    RemoveScreen {
        screen: u32,
    },
    SwapScreens {
        first: u32,
        second: u32,
    },
}

#[uniffi::remote(Enum)]
pub enum ProfileNote {
    UnknownSetting { section: String, key: String },
    BadValue { section: String, key: String },
    UnsupportedPanel { screen: u32, name: String },
    UnknownKind { slot: u32, title: String },
    UnknownObject { code: String },
    NoChart { screen: u32, panel: u32 },
}

#[uniffi::remote(Enum)]
pub enum ProfileOrigin {
    Own,
    Sotis,
}

#[uniffi::remote(Record)]
pub struct SavedProfile {
    pub origin: ProfileOrigin,
    pub profile: Profile,
}

#[uniffi::remote(Record)]
pub struct ProfileList {
    pub profiles: Vec<SavedProfile>,
    pub damaged: Vec<String>,
}

#[uniffi::remote(Record)]
pub struct TakenProfile {
    pub name: String,
    pub notes: Vec<ProfileNote>,
    pub is_damaged: bool,
    pub is_empty: bool,
}

#[uniffi::remote(Enum)]
pub enum SettingField {
    Center,
    Positions,
    Node,
    HouseSystem,
    Zodiac,
    MajorAspects,
    Orbs,
    CrossOrbs,
}

#[uniffi::remote(Record)]
pub struct StyleKind {
    pub title: String,
    pub kind: Option<ChartKind>,
    pub orbs: Option<OrbScheme>,
}

#[uniffi::remote(Record)]
pub struct Style {
    pub name: String,
    pub topocentric: bool,
    pub true_positions: bool,
    pub node: NodeKind,
    pub house_system: Option<HouseSystem>,
    pub zodiac: Zodiac,
    pub major_aspects_within_signs: bool,
    pub natal_orbs_in_returns: bool,
    pub orbs: Vec<OrbScheme>,
    pub objects: Vec<PairMember>,
    pub kinds: Vec<StyleKind>,
    pub profiles: Vec<String>,
}

#[uniffi::remote(Enum)]
pub enum StyleNote {
    UnknownKind { title: String },
    UnknownObject { code: String },
    UnknownHouseSystem,
    NoOrbs { file: String },
    BadValue { key: String },
}

#[uniffi::remote(Record)]
pub struct StyleList {
    pub styles: Vec<Style>,
    pub damaged: Vec<String>,
}

#[uniffi::remote(Record)]
pub struct TakenStyle {
    pub name: String,
    pub notes: Vec<StyleNote>,
    pub is_damaged: bool,
}

#[uniffi::remote(Record)]
pub struct StyledChart {
    pub chart: ChartDraft,
    pub is_in_style: bool,
}

#[uniffi::remote(Record)]
pub struct EditedChart {
    pub chart: ChartDraft,
    pub own: Vec<SettingField>,
}

#[uniffi::remote(Record)]
pub struct SignCount {
    pub all: u32,
    pub classical: u32,
    pub lights: u32,
}

#[uniffi::remote(Record)]
pub struct Crosses {
    pub signs: Vec<SignCount>,
    pub leading: Vec<u32>,
}
