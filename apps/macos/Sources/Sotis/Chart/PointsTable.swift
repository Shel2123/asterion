import EngineBindings
import SwiftUI

struct PointsTable: View {
    let chart: Chart

    var body: some View {
        List {
            Section("Точки") {
                // The night variant is checked against a Sotis screen, the day one is not.
                if chart.isDay { UncheckedNote() }
                grid(chart.parts.map { ($0.kind.title, $0.longitude) })
            }
            Section("Антисы") {
                UncheckedNote()
                grid(chart.positions.map { ($0.body.title, $0.antiscion) })
            }
            Section("Звёзды") {
                UncheckedNote()
                grid(chart.stars.map { ($0.name, $0.longitude) })
            }
        }
        .textSelection(.enabled)
    }

    private func grid(_ rows: [(String, Double)]) -> some View {
        Grid(alignment: .leading, horizontalSpacing: 24, verticalSpacing: 6) {
            ForEach(rows, id: \.0) { name, longitude in
                GridRow {
                    Text(name)
                    DegreeText(longitude: longitude)
                }
            }
        }
    }
}
