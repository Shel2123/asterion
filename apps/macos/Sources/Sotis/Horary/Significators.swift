import EngineBindings

/// The two planets of the analysis. One planet cannot be both.
struct Significators: Equatable, RawRepresentable {
    private(set) var first: Planet?
    private(set) var second: Planet?

    static let choices: [Planet] = [.sun, .moon, .mercury, .venus, .mars, .jupiter, .saturn]

    init() {}

    /// Two digits, 0 for nothing. Kept between launches, as Sotis opens with the last pair.
    init?(rawValue: String) {
        let numbers = rawValue.compactMap(\.wholeNumberValue)
        guard numbers.count == 2 else { return nil }
        let planet = { (n: Int) in Self.choices.indices.contains(n - 1) ? Self.choices[n - 1] : nil }
        (first, second) = (planet(numbers[0]), planet(numbers[1]))
    }

    var rawValue: String {
        [first, second].map { planet in
            "\(planet.flatMap { Self.choices.firstIndex(of: $0) }.map { $0 + 1 } ?? 0)"
        }.joined()
    }

    var pair: (Planet, Planet)? {
        if let first, let second { (first, second) } else { nil }
    }

    mutating func chooseFirst(_ planet: Planet) {
        first = first == planet ? nil : planet
        if second == planet { second = nil }
    }

    mutating func chooseSecond(_ planet: Planet) {
        second = second == planet ? nil : planet
        if first == planet { first = nil }
    }
}
