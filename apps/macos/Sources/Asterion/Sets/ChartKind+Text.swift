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
        case .fixedProgression(let way): way.title
        case .arcProgression(let degrees, let amount, let unit):
            "Прогрессия по дуге MC, \(degrees.formatted())° за \(amount == 1 ? "" : "\(amount.formatted()) × ")\(unit.accusative)"
        case .fixedDirection(let way): way.title
        case .profection(let degrees, let period): "Профекция \(degrees.formatted())° за \(period.accusative)"
        case .phaseLunar: "Фазовый лунар"
        case .miniSolar: "Минисоляр"
        case .nodeReturn(let number): "Возвращение лунного узла № \(number)"
        case .prenatalMirror: "Пренатальное зеркало"
        case .draconic: "Драконическая карта"
        case .baresma(let way): way.title
        case .thematic(let target, let cusp): "Тематическая карта: \(target.title), \(cuspTitle(cusp))"
        case .eclipse: "Затмение"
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
        case .rudhyar, .progression, .fixedProgression, .arcProgression: "Прогрессия"
        case .fixedDirection(.antiscia): "Антисы"
        case .fixedDirection(.contrantiscia): "Контрантисы"
        case .direction, .arcDirection, .fixedDirection: "Дирекция"
        case .profection: "Профекция"
        case .nodeReturn: "Возвращение"
        case .prenatalMirror: "Зеркало"
        case .draconic: "Драконическая"
        case .baresma: "Баресма"
        case .thematic: "Тематическая"
        case .return(let planet, _): planet == .sun || planet == .moon ? planet.returnTitle : "Возвращение"
        default: title
        }
    }

    /// Made of several base charts, without a time of its own.
    var isMean: Bool { self == .composite || self == .average }

    /// The Sky really looked so at the moment of the chart, so events and horary rules have a meaning.
    var isSky: Bool {
        switch self {
        case .direction, .arcDirection, .fixedDirection, .profection, .composite, .rudhyar, .draconic, .baresma: false
        // Only these two take the whole chart of one moment.
        case .fixedProgression(let way): way == .midheavenBySun || way == .goloushkin
        default: true
        }
    }

    var hasConverse: Bool {
        switch self {
        case .rudhyar, .progression, .direction, .arcDirection, .arcProgression: true
        case .fixedProgression(let way): way.hasConverse
        case .fixedDirection(let way): way == .mirror || way == .retrograde
        default: false
        }
    }

    /// How many base charts the kind cannot do without.
    var leastBases: Int {
        switch self {
        case .natal, .draconic, .baresma, .thematic, .eclipse: 0
        case .composite, .average: 2
        default: 1
        }
    }

    /// The moment of the chart is found by a rule, so it differs from the entered one.
    var hasOwnMoment: Bool {
        switch self {
        case .natal, .transit, .direction, .arcDirection, .fixedDirection, .profection, .draconic, .baresma: false
        default: true
        }
    }

    /// The place comes from the base chart, and the entered date changes nothing.
    var isOfBasePlace: Bool {
        switch self {
        case .nodeReturn, .prenatalMirror: true
        default: false
        }
    }
}

extension ProgressionWay {
    static let all: [ProgressionWay] = [
        .dayForMonth, .dayForMonthSolarArc, .dayForWeek, .dayForWeekSolarArc, .monthForYear, .dayForYearSolarArc,
        .midheavenBySun, .spbaaSlow, .spbaaFast, .karmic, .karmicNine, .goloushkin,
    ]

    var title: String {
        switch self {
        case .dayForMonth: "Сутки = месяц"
        case .dayForMonthSolarArc: "Сутки = месяц, MC по дуге Солнца"
        case .dayForWeek: "Сутки = неделя"
        case .dayForWeekSolarArc: "Сутки = неделя, MC по дуге Солнца"
        case .monthForYear: "Лунный месяц = год"
        case .dayForYearSolarArc: "Сутки = год, MC по дуге Солнца"
        case .midheavenBySun: "Карта момента, когда MC прошёл дугу Солнца"
        case .spbaaSlow: "СПбАА, медленная"
        case .spbaaFast: "СПбАА, быстрая"
        case .karmic: "Кармическая прогрессия, 18,6"
        case .karmicNine: "Кармическая прогрессия, 9"
        case .goloushkin: "Прогрессия Голоушкина"
        }
    }

    /// Sotis ignores the switch for the rest.
    var hasConverse: Bool {
        switch self {
        case .midheavenBySun, .spbaaSlow, .spbaaFast, .karmic, .karmicNine: false
        default: true
        }
    }
}

extension DirectionWay {
    static let all: [DirectionWay] = [.mirror, .retrograde, .karmic, .antiscia, .contrantiscia]

    var title: String {
        switch self {
        case .mirror: "Зеркальная дирекция"
        case .retrograde: "Ретроградная дирекция"
        case .karmic: "Кармическая дирекция"
        case .antiscia: "Карта антисов"
        case .contrantiscia: "Карта контрантисов"
        }
    }
}

extension BaresmaWay {
    static let all: [BaresmaWay] = [.sign, .signFromAries, .degree]

    var title: String {
        switch self {
        case .sign: "Баресма: знак = круг, от своего знака"
        case .signFromAries: "Баресма: знак = круг, от Овна"
        case .degree: "Баресма: градус = круг"
        }
    }
}

extension ThematicTarget {
    static let all: [ThematicTarget] =
        (Planet.moving + [.northNode, .southNode]).map { .object(body: $0) } + (0..<12).map { .sign(sign: $0) }

    var title: String {
        switch self {
        case .object(let body): body.title
        case .sign(let sign): "0° \(ZodiacDegree.genitives[Int(sign)])"
        }
    }
}

extension EclipseKind {
    static let all: [EclipseKind] = [.total, .partial, .annular, .hybrid, .penumbral]

    var title: String {
        switch self {
        case .total: "Полное"
        case .partial: "Частное"
        case .annular: "Кольцевое"
        case .hybrid: "Гибридное"
        case .penumbral: "Полутеневое"
        }
    }

    /// As the lists of eclipses mark them.
    var letter: String {
        switch self {
        case .total: "T"
        case .partial: "P"
        case .annular: "A"
        case .hybrid: "H"
        case .penumbral: "N"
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
