import EngineBindings

extension PanelContent {
    /// Panels of Sotis that are not here yet, by the names of its files.
    static func title(ofSotis name: String) -> String {
        [
            "ACG": "АстроКартоГрафия", "JYOTISH": "Джйотиш", "STAT_TABL": "Статусная таблица",
            "SPBAA": "Карта СПбАА", "TRADCHART": "Традиционная карта", "AUR_PRACRIT": "Аюрведа",
            "MATRIX": "Матрица", "BIORITM": "Биоритмы", "CHIN_STIH": "Фэншуй: стихии",
            "CHIN_SUDBA": "Фэншуй: судьба", "CHIN_GUA": "Фэншуй: гуа", "CHIN_UDACH": "Фэншуй: удача",
        ][name] ?? name
    }
}

extension PanelContent {
    private static let newLabel = "Надпись"

    /// What the user can put on a screen, in the order of the menu.
    static let choices: [PanelContent] = [
        .wheel(
            start: .ascendant, equalHouses: false, shown: [], active: 0, hasSwitches: true, harmonic: nil,
            hidden: [], withoutAspects: []),
        .horary, .positions, .aspects(fromCusps: false, toCusps: false, from: [], to: []), .dignities, .antiscia,
        .starsAndPoints, .higherPlanets, .crosses, .events, .ruler, .title, .image,
        .label(text: Self.newLabel, horizontal: .center, vertical: .center, owner: false),
    ]

    var title: String {
        switch self {
        case .wheel: "Круг"
        case .horary: "Круг хорара"
        case .positions: "Координаты"
        case .aspects: "Таблица аспектов"
        case .dignities: "Достоинства"
        case .antiscia: "Антисы"
        case .starsAndPoints: "Звёзды и точки"
        case .higherPlanets: "Высшие планеты"
        case .crosses: "Кресты и стихии"
        case .events: "События"
        case .ruler: "30 градусов"
        case .title: "Данные карт"
        case .image: "Фотография"
        case .label(_, _, _, owner: true): "Имя владельца"
        case .label(Self.newLabel, _, _, _): Self.newLabel
        case .label(let text, _, _, _): "Надпись «\(text)»"
        case .status: "Статусная таблица"
        case .unsupported(let name): Self.title(ofSotis: name)
        }
    }

    var symbol: String {
        switch self {
        case .wheel, .horary: "circle.hexagongrid"
        case .aspects, .dignities, .status: "tablecells"
        case .label, .title: "textformat"
        case .image: "photo"
        case .ruler: "ruler"
        case .unsupported: "hammer"
        default: "list.bullet.rectangle"
        }
    }
}
