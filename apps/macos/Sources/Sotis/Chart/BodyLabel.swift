import EngineBindings
import SwiftUI

struct BodyLabel: View {
    let planet: Planet
    var isRetrograde = false

    var body: some View {
        HStack(spacing: 6) {
            Text(planet.glyph + "\u{FE0E}")
                .font(.custom("Apple Symbols", size: 18, relativeTo: .body))
                .frame(width: 20)
                .accessibilityHidden(true)
            Text(planet.title)
            if isRetrograde {
                Text("R").font(.caption.bold()).foregroundStyle(Palette.hard)
                    .help("Ретроградное движение").accessibilityLabel("ретроградно")
            }
        }
    }
}
