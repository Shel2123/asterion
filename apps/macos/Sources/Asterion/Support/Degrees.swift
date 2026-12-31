import EngineBindings
import Foundation

/// A longitude split for reading, rounded to a second first so that 60″ never appears.
struct ZodiacDegree: Equatable {
    static let glyphs = "♈♉♊♋♌♍♎♏♐♑♒♓".map { "\($0)\u{FE0E}" }
    static let names = [
        "Овен", "Телец", "Близнецы", "Рак", "Лев", "Дева", "Весы", "Скорпион", "Стрелец",
        "Козерог", "Водолей", "Рыбы",
    ]
    static let genitives = [
        "Овна", "Тельца", "Близнецов", "Рака", "Льва", "Девы", "Весов", "Скорпиона", "Стрельца",
        "Козерога", "Водолея", "Рыб",
    ]

    let sign: Int
    let degree: Int
    let minute: Int
    let second: Int

    init(_ longitude: Double) {
        let full = 360 * 3600
        let total = ((Int((longitude * 3600).rounded()) % full) + full) % full
        sign = total / (30 * 3600)
        degree = total / 3600 % 30
        minute = total / 60 % 60
        second = total % 60
    }

    var glyph: String { Self.glyphs[sign] }
    var name: String { Self.names[sign] }
    /// Without seconds, cut off as in Sotis: `26°38′`.
    var short: String { "\(degree)°\(twoDigits(minute))′" }
    /// The number of the degree, as on the Sotis wheel: 3°21′ lies in the fourth degree.
    var ordinal: Int { degree + 1 }
    var text: String { "\(degree)°\(twoDigits(minute))′\(twoDigits(second))″" }
}

func twoDigits(_ value: Int) -> String { value < 10 ? "0\(value)" : "\(value)" }

enum Degrees {
    /// An orb: `1°05′`.
    static func short(_ value: Double) -> String {
        let minutes = Int((abs(value) * 60).rounded())
        return "\(minutes / 60)°\(twoDigits(minutes % 60))′"
    }

    /// Way to an event: `−8°06′`, cut off as in Sotis.
    static func way(_ value: Double) -> String {
        let minutes = Int(abs(value) * 60)
        return "\(value < 0 ? "−" : "")\(minutes / 60)°\(twoDigits(minutes % 60))′"
    }

    /// Signed latitude or speed: `−1°02′10″`.
    static func signed(_ value: Double) -> String {
        let seconds = Int((abs(value) * 3600).rounded())
        let sign = value < 0 && seconds > 0 ? "−" : ""
        return "\(sign)\(seconds / 3600)°\(twoDigits(seconds / 60 % 60))′\(twoDigits(seconds % 60))″"
    }
}

/// Coordinates of a place as people type them: `55.7522`, `55°45′08″ N`, `55n45'08`, `37 36 56 в`.
struct Coordinate {
    enum Axis { case latitude, longitude }

    static func text(_ value: Double, _ axis: Axis) -> String {
        let letters = axis == .latitude ? ("с. ш.", "ю. ш.") : ("в. д.", "з. д.")
        return "\(Degrees.signed(abs(value))) \(value < 0 ? letters.1 : letters.0)"
    }

    static func parse(_ text: String, _ axis: Axis) -> Double? {
        let clean = text.lowercased().replacing(",", with: ".")
        let negative = axis == .latitude ? "sю" : "wз"
        let positive = axis == .latitude ? "nс" : "eв"
        var isNegative = clean.trimmingCharacters(in: .whitespaces).first.map { "-−".contains($0) } ?? false
        if let letter = clean.first(where: \.isLetter) {
            if negative.contains(letter) {
                isNegative.toggle()
            } else if !positive.contains(letter) {
                return nil
            }
        }
        let parts = clean.split { !$0.isNumber && $0 != "." }.filter { $0 != "." }.map { part in
            // `55.7522` keeps its point, `ш.` and `д.` leave only points behind.
            Double(part)
        }
        guard (1...3).contains(parts.count), !parts.contains(nil) else { return nil }
        let numbers = parts.compactMap(\.self)
        guard numbers.dropFirst().allSatisfy({ $0 < 60 }) else { return nil }
        let value = zip(numbers, [1, 60, 3600]).reduce(0) { $0 + $1.0 / $1.1 }
        guard value <= (axis == .latitude ? 90 : 180) else { return nil }
        return isNegative ? -value : value
    }
}
