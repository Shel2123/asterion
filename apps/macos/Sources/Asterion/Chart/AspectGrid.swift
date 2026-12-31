import EngineBindings
import SwiftUI

/// Columns and rows are bodies or cusps.
struct AspectGrid: View {
    let aspects: [Aspect]
    let columns: [PairMember]
    let rows: [PairMember]

    static let cusps: [PairMember] = (1...12).map { .cusp($0) }

    private struct Pair: Hashable {
        let first, second: PairMember
    }

    var body: some View {
        let found = Dictionary(
            aspects.map { (Pair(first: $0.first, second: $0.second), $0) }, uniquingKeysWith: { a, _ in a })
        Grid(horizontalSpacing: 1, verticalSpacing: 1) {
            GridRow {
                Color.clear.frame(width: 24, height: 19)
                ForEach(columns, id: \.self) { column in
                    header(column).frame(width: 19, height: 19)
                }
            }
            ForEach(rows, id: \.self) { row in
                GridRow {
                    header(row).frame(width: 24, height: 19, alignment: .trailing)
                    ForEach(columns, id: \.self) { column in
                        cell(found[Pair(first: column, second: row)])
                    }
                }
            }
        }
    }

    @ViewBuilder
    private func header(_ row: PairMember) -> some View {
        switch row {
        case .cusp(let number):
            Text(cuspTitle(number)).font(.system(size: 10, weight: .semibold)).lineLimit(1).minimumScaleFactor(0.6)
        case .body(let body): Glyph.planet(body, size: 15).help(body.title)
        }
    }

    private func cell(_ aspect: Aspect?) -> some View {
        ZStack {
            Rectangle().fill(Palette.ring)
            if let aspect {
                let style = AspectStyle(angle: aspect.angle)
                AspectSymbol(style: style, size: 16)
                    .lineLimit(1)
                    .minimumScaleFactor(0.5)
                    .help(
                        "\(aspect.first.title) — \(aspect.second.title)\n\(style.title), \(Degrees.short(aspect.orb)), "
                            + (aspect.motion == .applying ? "сходится" : "расходится"))
            }
        }
        .frame(width: 19, height: 19)
    }
}

extension AspectGrid {
    /// Aspects inside one chart.
    init(chart: Chart, rows: [PairMember]) {
        self.init(aspects: chart.aspects, columns: chart.positions.map { .body($0.body) }, rows: rows)
    }
}
