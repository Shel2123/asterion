import EngineBindings
import SwiftUI

/// Columns are bodies, rows are cusps or bodies.
struct AspectGrid: View {
    let chart: Chart
    let rows: [PairMember]

    private struct Pair: Hashable {
        let first, second: PairMember
    }

    var body: some View {
        let found = Dictionary(
            chart.aspects.map { (Pair(first: $0.first, second: $0.second), $0) }, uniquingKeysWith: { a, _ in a })
        Grid(horizontalSpacing: 1, verticalSpacing: 1) {
            GridRow {
                Color.clear.frame(width: 24, height: 19)
                ForEach(chart.positions, id: \.body) { p in
                    Glyph.planet(p.body, size: 15).frame(width: 19, height: 19).help(p.body.title)
                }
            }
            ForEach(rows, id: \.self) { row in
                GridRow {
                    header(row).frame(width: 24, height: 19, alignment: .trailing)
                    ForEach(chart.positions, id: \.body) { p in
                        cell(found[Pair(first: .body(p.body), second: row)])
                    }
                }
            }
        }
    }

    @ViewBuilder
    private func header(_ row: PairMember) -> some View {
        switch row {
        case .cusp(let number): Text(cuspTitle(number)).font(.system(size: 10, weight: .semibold))
        case .body(let body): Glyph.planet(body, size: 15).help(body.title)
        }
    }

    private func cell(_ aspect: Aspect?) -> some View {
        ZStack {
            Rectangle().fill(Palette.ring)
            if let aspect {
                let style = AspectStyle(angle: aspect.angle)
                AspectSymbol(style: style, size: 16)
                    .help(
                        "\(aspect.first.title) — \(aspect.second.title)\n\(style.title), \(Degrees.short(aspect.orb)), "
                            + (aspect.motion == .applying ? "сходится" : "расходится"))
            }
        }
        .frame(width: 19, height: 19)
    }
}
