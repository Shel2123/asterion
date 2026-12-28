import AppKit
import SwiftUI

/// Every colour that is not a system one, each with a light and a dark value.
enum Palette {
    // The signs and the aspects keep the colours people know from Sotis.
    static let fire = adaptive(0xEC6A63, 0xC9524C)
    static let earth = adaptive(0xCDBB3F, 0xA3942B)
    static let air = adaptive(0x9A9CF2, 0x6E70CC)
    static let water = adaptive(0x4CCB8B, 0x2F9A65)

    static let navy = adaptive(0x1F2A8C, 0x93A5FF)
    static let red = adaptive(0xD6281F, 0xFF7D73)
    static let green = adaptive(0x15803D, 0x6FD08C)
    static let purple = adaptive(0x86209B, 0xDA93EA)
    static let ascendant = red
    static let midheaven = adaptive(0x1673D1, 0x6CB2FF)

    static let hard = adaptive(0xBF3B3B, 0xF07F7A)

    static let paper = adaptive(0xFCFBF8, 0x171A21)
    static let ring = adaptive(0xF1EEE7, 0x20242E)
    static let line = adaptive(0xC9C4B8, 0x424957)
    static let ink = adaptive(0x24262B, 0xE9E7E1)
    static let faint = adaptive(0x74777E, 0x9AA0AC)

    /// Colours of the charts on one wheel, from the inner ring. More charts repeat them.
    static func chart(_ ring: Int) -> Color {
        [ink, midheaven, green, purple, adaptive(0xB4560B, 0xF0A35C), red][ring % 6]
    }

    static func element(ofSign sign: Int) -> Color { [fire, earth, air, water][sign % 4] }

    private static func adaptive(_ light: UInt32, _ dark: UInt32) -> Color {
        Color(
            nsColor: NSColor(name: nil) { appearance in
                let isDark = appearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua
                let value = isDark ? dark : light
                return NSColor(
                    srgbRed: Double(value >> 16 & 0xFF) / 255,
                    green: Double(value >> 8 & 0xFF) / 255,
                    blue: Double(value & 0xFF) / 255,
                    alpha: 1)
            })
    }
}
