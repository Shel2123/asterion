import AppKit
import SwiftUI

/// Every colour that is not a system one, each with a light and a dark value.
enum Palette {
    static let fire = adaptive(0xB8432F, 0xF08A6E)
    static let earth = adaptive(0x5F7135, 0xA9BE78)
    static let air = adaptive(0x9A6A12, 0xE3B95B)
    static let water = adaptive(0x2F6690, 0x7DB4DC)

    static let conjunction = adaptive(0x7A5195, 0xC09ADB)
    static let soft = adaptive(0x2D7D8C, 0x68BFCD)
    static let hard = adaptive(0xBF3B3B, 0xF07F7A)
    static let minor = adaptive(0x8A8F98, 0x7F8793)

    static let paper = adaptive(0xFCFBF8, 0x171A21)
    static let ring = adaptive(0xF1EEE7, 0x20242E)
    static let line = adaptive(0xC9C4B8, 0x424957)
    static let ink = adaptive(0x24262B, 0xE9E7E1)
    static let faint = adaptive(0x74777E, 0x9AA0AC)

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
