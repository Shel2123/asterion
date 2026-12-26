import EngineBindings
import SwiftUI

/// The triangular table of aspects between planets.
struct AspectGrid: View {
    let chart: Chart

    var body: some View {
        let bodies = chart.positions.map(\.body)
        Grid(horizontalSpacing: 1, verticalSpacing: 1) {
            ForEach(Array(bodies.enumerated()), id: \.element) { row, second in
                GridRow {
                    ForEach(bodies.prefix(row), id: \.self) { first in
                        cell(first, second)
                    }
                    Text(second.glyph + "\u{FE0E}")
                        .font(.custom("Apple Symbols", size: 17, relativeTo: .body))
                        .frame(width: 25, height: 25)
                        .help(second.title)
                        .accessibilityLabel(second.title)
                }
            }
        }
    }

    @ViewBuilder
    private func cell(_ first: Planet, _ second: Planet) -> some View {
        let aspect = chart.aspects.first { $0.first == .body(first) && $0.second == .body(second) }
        ZStack {
            Rectangle().fill(Palette.ring)
            if let aspect {
                let style = AspectStyle(angle: aspect.angle)
                AspectSymbol(style: style)
                    .help("\(first.title) — \(second.title): \(style.title), \(Degrees.short(aspect.orb))")
            }
        }
        .frame(width: 25, height: 25)
    }
}
