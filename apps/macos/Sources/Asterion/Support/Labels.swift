import EngineBindings

/// SwiftUI has its own `Settings`.
typealias ChartSettings = EngineBindings.Settings
/// Inside a view `Body` means the type of its body.
typealias Planet = EngineBindings.Body

extension Body {
    /// The usual objects. Selena comes only with a profile that names it.
    static let all: [Body] = [
        .sun, .moon, .mercury, .venus, .mars, .jupiter, .saturn, .uranus, .neptune, .pluto,
        .northNode, .southNode, .lilith, .fortune,
    ]

    var title: String {
        switch self {
        case .sun: "Солнце"
        case .moon: "Луна"
        case .mercury: "Меркурий"
        case .venus: "Венера"
        case .mars: "Марс"
        case .jupiter: "Юпитер"
        case .saturn: "Сатурн"
        case .uranus: "Уран"
        case .neptune: "Нептун"
        case .pluto: "Плутон"
        case .northNode: "Северный узел"
        case .southNode: "Южный узел"
        case .lilith: "Лилит"
        case .fortune: "Колесо Фортуны"
        case .selena: "Селена"
        }
    }

    var glyph: String {
        switch self {
        case .sun: "☉"
        case .moon: "☽"
        case .mercury: "☿"
        case .venus: "♀"
        case .mars: "♂"
        case .jupiter: "♃"
        case .saturn: "♄"
        case .uranus: "♅"
        case .neptune: "♆"
        case .pluto: "♇"
        case .northNode: "☊"
        case .southNode: "☋"
        case .lilith: "⚸"
        case .fortune: "⊗"
        case .selena: "⚪︎"
        }
    }

    /// The wheel of Fortune follows the ascendant and has no motion of its own.
    var showsRetrograde: Bool { self != .fortune }
}

extension PairMember {
    var title: String {
        switch self {
        case .body(let body): body.title
        case .cusp(let number): "Куспид \(roman(number))"
        }
    }
}

/// Angular cusps have names of their own.
func cuspTitle(_ house: UInt8) -> String {
    [1: "As", 4: "IC", 7: "Ds", 10: "MC"][house] ?? roman(house)
}

func roman(_ house: UInt8) -> String {
    let names = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII"]
    return names.indices.contains(Int(house) - 1) ? names[Int(house) - 1] : "?"
}

extension HouseSystem {
    static let all: [HouseSystem] = [
        .placidus, .koch, .porphyry, .regiomontanus, .campanus, .equal, .equalMidheaven, .wholeSign, .alcabitius,
        .topocentric, .morinus, .meridian, .horizontal,
    ]

    var title: String {
        switch self {
        case .placidus: "Плацидус"
        case .koch: "Кох"
        case .porphyry: "Порфирий"
        case .regiomontanus: "Региомонтан"
        case .campanus: "Кампанус"
        case .equal: "Равнодомная"
        case .equalMidheaven: "Равнодомная от MC"
        case .wholeSign: "Целознаковая"
        case .alcabitius: "Алькабитиус"
        case .topocentric: "Топоцентрическая"
        case .morinus: "Морин"
        case .meridian: "Меридианная"
        case .horizontal: "Горизонтальная"
        }
    }
}

extension Houses {
    var title: String { exist ? used.title : "у этой карты домов нет" }

    /// Shown wherever the houses are shown when the requested system does not exist there.
    var fallbackNote: String? {
        requested == used || !exist
            ? nil : "\(requested.title): здесь система не определена, показаны дома Порфирия"
    }
}

extension OrbRule {
    static let all: [OrbRule] = [.larger, .halfSum, .smaller]

    var title: String {
        switch self {
        case .halfSum: "Полусумма"
        case .larger: "Больший из двух"
        case .smaller: "Меньший из двух"
        }
    }
}

extension Zodiac {
    /// Swiss Ephemeris numbers.
    static let all: [Zodiac] = [.tropical] + [0, 1, 2, 3, 4, 5, 6, 7, 8].map { .sidereal($0) }

    var title: String {
        switch self {
        case .tropical: "Тропический"
        case .sidereal(0): "Сидерический, Фаган — Брэдли"
        case .sidereal(1): "Сидерический, Лахири"
        case .sidereal(2): "Сидерический, Де Люс"
        case .sidereal(3): "Сидерический, Раман"
        case .sidereal(4): "Сидерический, Уша — Шаши"
        case .sidereal(5): "Сидерический, Кришнамурти"
        case .sidereal(6): "Сидерический, Джвал Кхул"
        case .sidereal(7): "Сидерический, Юктешвар"
        case .sidereal(8): "Сидерический, Бхасин"
        case .sidereal(let number): "Сидерический, № \(number)"
        }
    }
}

extension ChartSettings {
    /// One line for the chart header and the printed page.
    var summary: String {
        [
            topocentric ? "топоцентр" : "геоцентр",
            truePositions ? "истинные позиции" : "видимые позиции",
            zodiac == .tropical ? "тропический зодиак" : zodiac.title.lowercased(),
            node == .true ? "истинные узлы" : "средние узлы",
            lilith == .mean ? "средняя Лилит" : "оскулирующая Лилит",
            "орбис: \(orbs.rule.title.lowercased())",
        ].joined(separator: ", ")
    }
}

extension Dignity {
    static let all: [Dignity] = [
        .domicile, .exaltation, .triplicity, .term, .face, .detriment, .fall,
    ]

    var title: String {
        switch self {
        case .domicile: "Обитель"
        case .exaltation: "Экзальтация"
        case .triplicity: "Триплицитет"
        case .term: "Терм"
        case .face: "Фас"
        case .detriment: "Изгнание"
        case .fall: "Падение"
        }
    }

    var isDebility: Bool { self == .detriment || self == .fall }
}

extension PartKind {
    var title: String {
        switch self {
        case .fortune: "Фортуны"
        case .marriage: "Женитьбы"
        case .divorce: "Развода"
        case .dismissal: "Увольнения"
        case .surgery: "Операции"
        case .vocation: "Призвания"
        case .fame: "Славы"
        }
    }
}

extension Sex {
    static let all: [Sex] = [.unspecified, .female, .male]

    var title: String {
        switch self {
        case .male: "Мужской"
        case .female: "Женский"
        case .unspecified: "Не указан"
        }
    }
}

extension TimeStatus {
    var title: String {
        switch self {
        case .verified: "Время подтверждено копиями Sotis"
        case .confirmed: "Время подтверждено вами"
        case .unverified: "Время не сверено"
        case .offsetLost: "Потеряно смещение"
        case .needsReview: "Время нужно проверить"
        case .conflict: "В копиях разное время"
        case .missing: "Нет времени или места"
        }
    }

    var allowsChart: Bool { self == .verified || self == .confirmed || self == .unverified }
}
