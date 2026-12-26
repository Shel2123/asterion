import EngineBindings
import SwiftUI

struct PointsPanel: View {
    let chart: Chart

    var body: some View {
        Panel(title: "Звёзды и точки") {
            Text("Точки").font(.system(size: 11)).foregroundStyle(.secondary)
            grid(chart.parts.map { ($0.kind.title, $0.longitude) })
            Text("Звёзды").font(.system(size: 11)).foregroundStyle(.secondary)
            grid(chart.stars.map { ($0.name, $0.longitude) })
        }
    }

    private func grid(_ rows: [(String, Double)]) -> some View {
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
