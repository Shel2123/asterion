import EngineBindings
import SwiftUI

struct PositionsTable: View {
    let chart: Chart

    var body: some View {
        List {
            Section("Планеты и точки") {
                Grid(alignment: .leading, verticalSpacing: 7) {
                    GridRow {
                        Text("Объект")
                        Text("Долгота")
                        Text("Дом")
                        Text("Скорость").gridColumnAlignment(.trailing)
                    }
                    .font(.caption).foregroundStyle(.secondary)
                    ForEach(chart.positions, id: \.body) { position in
                        GridRow {
                            BodyLabel(planet: position.body, isRetrograde: position.isRetrograde)
                            DegreeText(longitude: position.longitude)
                            Text(roman(position.house))
                            if position.body == .fortune {
                                Text("—").foregroundStyle(.tertiary)
                            } else {
                                Text(Degrees.signed(position.speed)).monospacedDigit().foregroundStyle(.secondary)
                            }
                        }
                    }
                }
            }
            Section("Куспиды, \(chart.houses.used.title)") {
                if let note = chart.houses.fallbackNote {
                    Text(note).foregroundStyle(Palette.hard)
                }
                Grid(alignment: .leading, horizontalSpacing: 28, verticalSpacing: 7) {
                    ForEach(0..<6, id: \.self) { index in
                        GridRow {
                            CuspCell(number: index + 1, longitude: chart.houses.cusps[index])
                            CuspCell(number: index + 7, longitude: chart.houses.cusps[index + 6])
                        }
                    }
                }
            }
        }
        .textSelection(.enabled)
    }
}

struct CuspCell: View {
    let number: Int
    let longitude: Double

    var body: some View {
        HStack {
            Text(roman(UInt8(number))).bold(number % 3 == 1).frame(width: 32, alignment: .leading)
            DegreeText(longitude: longitude)
        }
    }
}
