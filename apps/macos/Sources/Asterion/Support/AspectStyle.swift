import EngineBindings
import SwiftUI

/// Name, sign, colour and line of an aspect by its angle, as in `aspects.ini` of Sotis.
struct AspectStyle {
    let title: String
    let symbol: String
    let color: Color
    let dash: [Double]

    private static let table: [Int: (String, String, Color, [Double])] = [
        0: ("Соединение", "☌", Palette.navy, []),
        20: ("Полунонагон", "20", Palette.purple, []),
        30: ("Полусекстиль", "⚺", Palette.red, [2, 3]),
        36: ("Полуквинтиль", "⊥", Palette.green, []),
        40: ("Нонагон", "N", Palette.purple, []),
        45: ("Полуквадрат", "∠", Palette.navy, [7, 4]),
        51: ("Септиль", "7", Palette.purple, [2, 3]),
        60: ("Секстиль", "⚹", Palette.red, []),
        72: ("Квинтиль", "Q", Palette.green, []),
        80: ("Бинонагон", "BN", Palette.purple, []),
        90: ("Квадрат", "□", Palette.navy, []),
        100: ("Сентагон", "S", Palette.purple, []),
        103: ("Бисептиль", "2/7", Palette.purple, []),
        108: ("Полутораквинтиль", "∓", Palette.green, []),
        120: ("Тригон", "△", Palette.red, []),
        129: ("Трисептиль", "3/7", Palette.purple, [2, 3]),
        135: ("Полутораквадрат", "⚼", Palette.navy, [7, 4]),
        140: ("Квадронагон", "140", Palette.purple, []),
        144: ("Биквинтиль", "±", Palette.green, []),
        150: ("Квиконс", "⚻", Palette.red, [2, 3]),
        160: ("Дополнение полунонагона", "160", Palette.purple, []),
        180: ("Оппозиция", "☍", Palette.navy, []),
    ]

    /// Aspects by whole parts of 90° and 120° of the circle.
    static func isMajor(_ angle: Double) -> Bool { [0, 60, 90, 120, 180].contains(Int(angle.rounded())) }

    init(angle: Double) {
        let key = Int(angle.rounded())
        let text: String
        (title, text, color, dash) = Self.table[key] ?? ("\(key)°", "\(key)", Palette.ink, [])
        symbol = Self.isGlyph(text) ? text + "\u{FE0E}" : text
    }

    private static func isGlyph(_ text: String) -> Bool { "☌⚺∠⚹□△⚼⚻☍".contains(text) }

    func font(size: Double) -> Font {
        symbol.count == 1 && Self.isGlyph(String(symbol.unicodeScalars.prefix(1)))
            ? .custom("Apple Symbols", fixedSize: size)
            : .system(size: size * 0.72, weight: .bold)
    }
}
