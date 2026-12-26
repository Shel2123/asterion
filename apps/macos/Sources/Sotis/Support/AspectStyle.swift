import EngineBindings
import SwiftUI

/// Name, sign and colour of an aspect by its angle.
struct AspectStyle {
    enum Nature { case conjunction, soft, hard, minor }

    let title: String
    let symbol: String
    let nature: Nature

    init(angle: Double) {
        (title, symbol, nature) =
            switch Int(angle.rounded()) {
            case 0: ("Соединение", "☌", .conjunction)
            case 30: ("Полусекстиль", "⚺", .minor)
            case 36: ("Дециль", "36", .minor)
            case 40: ("Новиль", "40", .minor)
            case 45: ("Полуквадрат", "∠", .minor)
            case 60: ("Секстиль", "⚹", .soft)
            case 72: ("Квинтиль", "72", .minor)
            case 80: ("Биновиль", "80", .minor)
            case 90: ("Квадрат", "□", .hard)
            case 100: ("Сентагон", "100", .minor)
            case 108: ("Тридециль", "108", .minor)
            case 120: ("Трин", "△", .soft)
            case 135: ("Полутораквадрат", "⚼", .minor)
            case 144: ("Биквинтиль", "144", .minor)
            case 150: ("Квинконс", "⚻", .minor)
            case 180: ("Оппозиция", "☍", .hard)
            default: ("\(Int(angle.rounded()))°", "\(Int(angle.rounded()))", .minor)
            }
    }

    var color: Color {
        switch nature {
        case .conjunction: Palette.conjunction
        case .soft: Palette.soft
        case .hard: Palette.hard
        case .minor: Palette.minor
        }
    }
}
