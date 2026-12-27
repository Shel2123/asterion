import EngineBindings
import SwiftUI

/// Astrological signs as text, so they stand in one line with words.
enum Glyph {
    static func text(_ symbol: String, size: Double = 16) -> Text {
        Text(symbol + "\u{FE0E}").font(.custom("Apple Symbols", fixedSize: size))
    }

    static func planet(_ body: EngineBindings.Body, size: Double = 16) -> Text { text(body.glyph, size: size) }

    static func sign(_ longitude: Double, size: Double = 16) -> Text {
        Text(ZodiacDegree(longitude).glyph).font(.custom("Apple Symbols", fixedSize: size))
    }
}
