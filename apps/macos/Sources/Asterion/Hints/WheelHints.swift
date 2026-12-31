import AppKit
import EngineBindings
import Foundation

/// What the mouse does over the wheel. As in Sotis, every kind of thing has its own answers, plain
/// and with each of three keys.
struct WheelHints: Codable, Equatable {
    enum Element: String, Codable, CaseIterable {
        case planet, cusp, aspect, sign

        var title: String {
            switch self {
            case .planet: "Планета"
            case .cusp: "Куспид дома"
            case .aspect: "Аспект"
            case .sign: "Знак зодиака"
            }
        }
    }

    enum Key: String, Codable, CaseIterable {
        case none, command, option, shift

        var title: String {
            switch self {
            case .none: "Просто"
            case .command: "С ⌘"
            case .option: "С ⌥"
            case .shift: "С ⇧"
            }
        }

        init(_ flags: NSEvent.ModifierFlags) {
            self = flags.contains(.command) ? .command
                : flags.contains(.option) ? .option : flags.contains(.shift) ? .shift : .none
        }
    }

    enum Text: String, Codable, CaseIterable {
        case nothing, name, features, degree, absolute, aspects

        var title: String {
            switch self {
            case .nothing: "Ничего"
            case .name: "Название"
            case .features: "Характеристика"
            case .degree: "Только градус"
            case .absolute: "Абсолютный градус"
            case .aspects: "Список аспектов"
            }
        }

        /// What can be told about a kind of thing.
        static func choices(for element: Element) -> [Text] {
            switch element {
            case .planet: allCases
            case .cusp: [.nothing, .name, .features, .degree, .absolute]
            case .aspect: [.nothing, .name, .features]
            case .sign: [.nothing, .name]
            }
        }
    }

    enum Click: String, Codable, CaseIterable {
        case nothing, highlight, aspects

        var title: String {
            switch self {
            case .nothing: "Ничего"
            case .highlight: "Выделить планету"
            case .aspects: "Список аспектов"
            }
        }
    }

    var texts: [Element: [Key: Text]]
    /// Only planets answer to a click.
    var clicks: [Key: Click]

    static let usual = WheelHints(
        texts: [
            .planet: [.none: .features, .command: .name, .option: .absolute, .shift: .aspects],
            .cusp: [.none: .features, .command: .name, .option: .absolute, .shift: .degree],
            .aspect: [.none: .features, .command: .name],
            .sign: [.none: .name],
        ],
        clicks: [.none: .highlight, .command: .aspects])

    func text(_ element: Element, _ key: Key) -> Text { texts[element]?[key] ?? .nothing }
    func click(_ key: Key) -> Click { clicks[key] ?? .nothing }

    // MARK: Keeping

    static let key = "wheelHints"

    /// Anything unreadable is the same as never chosen.
    init(stored: Data) { self = (try? JSONDecoder().decode(Self.self, from: stored)) ?? .usual }

    var stored: Data { (try? JSONEncoder().encode(self)) ?? Data() }

    private init(texts: [Element: [Key: Text]], clicks: [Key: Click]) {
        (self.texts, self.clicks) = (texts, clicks)
    }
}

extension WheelTarget.Thing {
    var element: WheelHints.Element {
        switch self {
        case .body: .planet
        case .cusp: .cusp
        case .aspect: .aspect
        case .sign: .sign
        }
    }

    /// Nil when there is nothing to say.
    func hint(_ text: WheelHints.Text, aspects: [Aspect]) -> String? {
        switch self {
        case .sign(let sign): text == .name ? ZodiacDegree.names[sign] : nil
        case .aspect(let aspect):
            switch text {
            case .name: AspectStyle(angle: aspect.angle).title
            case .features: aspect.hint
            default: nil
            }
        case .cusp(let number, let longitude):
            Self.describe("Куспид \(cuspTitle(number))", longitude, text)
        case .body(let position, _):
            switch text {
            case .features:
                [
                    "\(position.body.title), \(Self.place(position.longitude))",
                    position.house > 0 ? "Дом \(roman(position.house))" : nil,
                    "Скорость \(Degrees.signed(position.speed)) в сутки"
                        + (position.isRetrograde ? ", ретроградная" : ""),
                ].compactMap(\.self).joined(separator: "\n")
            case .aspects:
                Self.list(aspects)
            default: Self.describe(position.body.title, position.longitude, text)
            }
        }
    }

    private static func list(_ aspects: [Aspect]) -> String {
        aspects.isEmpty ? "Аспектов нет" : aspects.map(\.hint).joined(separator: "\n")
    }

    private static func place(_ longitude: Double) -> String {
        let degree = ZodiacDegree(longitude)
        return "\(degree.text) \(ZodiacDegree.genitives[degree.sign])"
    }

    private static func describe(_ name: String, _ longitude: Double, _ text: WheelHints.Text) -> String? {
        switch text {
        case .name: name
        case .features: "\(name), \(place(longitude))"
        case .degree: ZodiacDegree(longitude).text
        case .absolute: Degrees.signed(longitude)
        case .nothing, .aspects: nil
        }
    }
}

extension Aspect {
    var hint: String {
        "\(first.title) — \(second.title): \(AspectStyle(angle: angle).title.lowercased()), \(Degrees.short(orb)), "
            + (motion == .applying ? "сходится" : "расходится")
    }
}
