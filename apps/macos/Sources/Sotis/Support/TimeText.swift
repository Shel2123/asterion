import EngineBindings
import Foundation

/// Dates and times never go through `Date`: the time zone of the Mac must not touch them.
enum TimeText {
    static func date(_ c: Civil) -> String {
        "\(twoDigits(Int(c.day))).\(twoDigits(Int(c.month))).\(c.year)"
    }

    static func time(_ c: Civil) -> String {
        "\(twoDigits(Int(c.hour))):\(twoDigits(Int(c.minute))):\(twoDigits(Int(c.second)))"
    }

    static func full(_ c: Civil) -> String { "\(date(c)), \(time(c))" }

    static func offset(_ seconds: Int32) -> String {
        let value = abs(Int(seconds))
        let rest = value % 60 == 0 ? "" : ":\(twoDigits(value % 60))"
        return "\(seconds < 0 ? "−" : "+")\(twoDigits(value / 3600)):\(twoDigits(value / 60 % 60))\(rest)"
    }

    /// `25.12.2026` and `6:54` or `06:54:28`.
    static func civil(date: String, time: String) -> Civil? {
        let d = numbers(date, separators: "./- ")
        let t = numbers(time, separators: ":. ")
        guard let d, let t, d.count == 3, (2...3).contains(t.count),
            let year = Int16(exactly: d[2]), let month = Int8(exactly: d[1]),
            let day = Int8(exactly: d[0]), let hour = Int8(exactly: t[0]),
            let minute = Int8(exactly: t[1]), let second = Int8(exactly: t.count == 3 ? t[2] : 0)
        else { return nil }
        return Civil(year: year, month: month, day: day, hour: hour, minute: minute, second: second)
    }

    /// `+3`, `-04:30`, `+02:30:17`.
    static func parseOffset(_ text: String) -> Int32? {
        var clean = text.trimmingCharacters(in: .whitespaces)
        let isNegative = clean.first.map { "-−".contains($0) } ?? false
        if let first = clean.first, "+-−".contains(first) { clean.removeFirst() }
        guard let parts = numbers(clean, separators: ":"), (1...3).contains(parts.count),
            parts[0] <= 18, parts.dropFirst().allSatisfy({ $0 < 60 })
        else { return nil }
        let seconds = zip(parts, [3600, 60, 1]).reduce(0) { $0 + $1.0 * $1.1 }
        return Int32(isNegative ? -seconds : seconds)
    }

    private static func numbers(_ text: String, separators: String) -> [Int]? {
        let parts = text.trimmingCharacters(in: .whitespaces)
            .split(omittingEmptySubsequences: false) { separators.contains($0) }
        let values = parts.map { $0.allSatisfy(\.isNumber) ? Int($0) : nil }
        return values.contains(nil) ? nil : values.compactMap(\.self)
    }
}
