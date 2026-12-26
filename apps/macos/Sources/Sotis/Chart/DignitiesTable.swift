import EngineBindings
import SwiftUI

struct DignitiesTable: View {
    let chart: Chart

    var body: some View {
        List {
            UncheckedNote()
            Section("Достоинства, \(chart.isDay ? "дневная" : "ночная") карта") {
                Grid(alignment: .leading, verticalSpacing: 8) {
                    ForEach(chart.dignities, id: \.body) { row in
                        GridRow {
                            BodyLabel(planet: row.body)
                            HStack {
                                if row.held.isEmpty { Text("нет").foregroundStyle(.secondary) }
                                ForEach(row.held, id: \.self) { dignity in
                                    Text(dignity.title)
                                        .padding(.horizontal, 7).padding(.vertical, 2)
                                        .background(
                                            (dignity.isDebility ? Palette.hard : Palette.soft).opacity(0.18),
                                            in: .capsule)
                                }
                            }
                        }
                    }
                }
            }
        }
        .textSelection(.enabled)
    }
}
