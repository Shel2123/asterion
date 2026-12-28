import EngineBindings

extension Planet {
    /// The planets that have returns and arcs of their own.
    static let moving = Array(all.prefix(10))

    /// "Соляр" is the usual name; the rest are called by the planet.
    var returnTitle: String {
        switch self {
        case .sun: "Соляр"
        case .moon: "Лунар"
        default: "Возвращение, \(title)"
        }
    }
}

extension ChartKind {
    var title: String {
        switch self {
        case .natal: "Натальная карта"
        case .transit: "Транзит"
        case .reverseTransit: "Обратный транзит"
        case .return(let planet, _): planet.returnTitle
        case .rudhyar: "Прогрессия Радьяра"
        case .progression: "Прогрессия универсальная"
        case .direction(let degrees, let period): "Дирекция \(degrees.formatted())° за \(period.accusative)"
        case .arcDirection(let planet, _): "Дирекция по дуге, \(planet.title)"
        case .composite: "Композит"
        case .average: "Средняя карта"
        }
    }

    /// Short enough for a chip and a row of a table.
    var shortTitle: String {
        switch self {
        case .natal: "Натал"
        case .rudhyar, .progression: "Прогрессия"
        case .direction, .arcDirection: "Дирекция"
        case .return(let planet, _): planet == .sun || planet == .moon ? planet.returnTitle : "Возвращение"
        default: title
        }
    }

    /// Made of several base charts, without a time of its own.
    var isMean: Bool { self == .composite || self == .average }

    /// The Sky really looked so at the moment of the chart, so events and horary rules have a meaning.
    var isSky: Bool {
        switch self {
        case .direction, .arcDirection, .composite, .rudhyar: false
        default: true
        }
    }

    var hasConverse: Bool {
        switch self {
        case .rudhyar, .progression, .direction, .arcDirection: true
        default: false
        }
    }
}

extension Period {
    static let all: [Period] = [
        .tropicalYear, .siderealYear, .anomalisticYear, .draconicYear, .lunarYear, .tropicalMonth, .siderealMonth,
        .anomalisticMonth, .draconicMonth, .synodicMonth, .day, .siderealDay, .hour, .trueDay,
    ]
    static let forDirections = all.filter { $0 != .hour && $0 != .trueDay }

    var title: String {
        switch self {
        case .tropicalYear: "Тропический год"
        case .siderealYear: "Звёздный год"
        case .anomalisticYear: "Аномалистический год"
        case .draconicYear: "Драконический год"
        case .lunarYear: "Лунный год"
        case .tropicalMonth: "Тропический месяц"
        case .siderealMonth: "Звёздный месяц"
        case .anomalisticMonth: "Аномалистический месяц"
        case .draconicMonth: "Драконический месяц"
        case .synodicMonth: "Синодический месяц"
        case .day: "Сутки"
        case .siderealDay: "Звёздные сутки"
        case .hour: "Час"
        case .trueDay: "Истинные солнечные сутки"
        }
    }

    /// After "за". Years, months and days look the same as in the title.
    var accusative: String { self == .tropicalYear ? "год" : title.lowercased() }
}
