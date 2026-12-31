import EngineBindings

/// A line in the list of types: a kind with its usual numbers.
struct KindChoice: Hashable {
    let title: String
    let kind: ChartKind

    struct Group: Hashable {
        let title: String
        let choices: [KindChoice]
    }

    static let groups = [
        Group(title: "Основные", choices: [
            KindChoice(title: "Натальная карта, синастрия", kind: .natal),
            KindChoice(title: "Транзит", kind: .transit),
            KindChoice(title: "Обратный транзит", kind: .reverseTransit),
        ]),
        Group(title: "Прогрессии", choices: [
            KindChoice(title: "Прогрессия Радьяра", kind: .rudhyar),
            KindChoice(
                title: "Прогрессия универсальная",
                kind: .progression(amount: 1, unit: .day, lifeAmount: 1, lifeUnit: .tropicalYear)),
            KindChoice(
                title: "По дуге MC, градус за период",
                kind: .arcProgression(degrees: 1, lifeAmount: 1, lifeUnit: .tropicalYear)),
        ] + ProgressionWay.all.map { KindChoice(title: $0.title, kind: .fixedProgression(way: $0)) }),
        Group(title: "Дирекции", choices: [
            KindChoice(title: "Дирекция, градус за период", kind: .direction(degrees: 1, period: .tropicalYear)),
            KindChoice(title: "Дирекция по дуге планеты", kind: .arcDirection(planet: .sun, dayForYear: true)),
            KindChoice(title: "Профекция", kind: .profection(degrees: 30, period: .tropicalYear)),
        ] + DirectionWay.all.map { KindChoice(title: $0.title, kind: .fixedDirection(way: $0)) }),
        Group(title: "Возвращения", choices: [
            KindChoice(title: "Возвращение планеты: соляр, лунар…", kind: .return(planet: .sun, skip: 0)),
            KindChoice(title: "Фазовый лунар", kind: .phaseLunar),
            KindChoice(title: "Минисоляр", kind: .miniSolar),
            KindChoice(title: "Возвращение лунного узла", kind: .nodeReturn(number: 1)),
        ]),
        Group(title: "Особые", choices: [
            KindChoice(title: "Драконическая карта", kind: .draconic),
            KindChoice(title: "Пренатальное зеркало", kind: .prenatalMirror),
            KindChoice(title: "Тематическая карта", kind: .thematic(target: .object(body: .sun), cusp: 1)),
            KindChoice(title: "Затмение", kind: .eclipse),
        ] + BaresmaWay.all.map { KindChoice(title: $0.title, kind: .baresma(way: $0)) }),
        Group(title: "Средние", choices: [
            KindChoice(title: "Композит", kind: .composite),
            KindChoice(title: "Средняя карта", kind: .average),
        ]),
    ]

    /// Only the kinds that this many base charts are enough for and that the style has. The kind of
    /// the chart itself is always there.
    static func groups(bases: Int, in style: Style?, with own: ChartKind) -> [Group] {
        let lines = style?.kindLines
        return groups.compactMap { group in
            let choices = group.choices.filter { choice in
                guard choice.kind != line(of: own) else { return true }
                return choice.kind.leastBases <= bases && lines?.contains(choice.kind) ?? true
            }
            return choices.isEmpty ? nil : Group(title: group.title, choices: choices)
        }
    }

    /// The line of a kind whatever its numbers are.
    static func line(of kind: ChartKind) -> ChartKind {
        switch kind {
        case .return: .return(planet: .sun, skip: 0)
        case .progression: .progression(amount: 1, unit: .day, lifeAmount: 1, lifeUnit: .tropicalYear)
        case .arcProgression: .arcProgression(degrees: 1, lifeAmount: 1, lifeUnit: .tropicalYear)
        case .direction: .direction(degrees: 1, period: .tropicalYear)
        case .arcDirection: .arcDirection(planet: .sun, dayForYear: true)
        case .profection: .profection(degrees: 30, period: .tropicalYear)
        case .nodeReturn: .nodeReturn(number: 1)
        case .thematic: .thematic(target: .object(body: .sun), cusp: 1)
        default: kind
        }
    }
}
