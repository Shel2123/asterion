import EngineBindings
import SwiftUI

struct PointsPanel: View {
    let chart: Chart

    var body: some View {
        Panel(title: "Звёзды и точки") {
            if !chart.parts.isEmpty {
                LongitudeTable(title: "Точки", rows: chart.parts.map { ($0.kind.title, $0.longitude) })
            }
            LongitudeTable(title: "Звёзды", rows: chart.stars.map { ($0.name, $0.longitude) })
        }
    }
}

struct LongitudeTable: View {
    let title: String
    let rows: [(String, Double)]

    var body: some View {
        Text(title).font(.system(size: 11)).foregroundStyle(.secondary)
        Grid(alignment: .leading, horizontalSpacing: 6, verticalSpacing: 1) {
            ForEach(rows, id: \.0) { name, longitude in
                GridRow {
                    Text(name).frame(maxWidth: .infinity, alignment: .leading)
                    Text(ZodiacDegree(longitude).short).monospacedDigit().gridColumnAlignment(.trailing)
                    Glyph.sign(longitude, size: 15)
                }
                .frame(height: 18)
            }
        }
        .textSelection(.enabled)
    }
}
