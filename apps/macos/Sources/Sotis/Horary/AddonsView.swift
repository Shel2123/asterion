import EngineBindings
import SwiftUI

/// "Дополнения": parts from a chosen first cusp, outer planets, stars and dignities.
struct AddonsView: View {
    let engine: Engine
    let chart: Chart
    @State private var firstCusp: UInt8 = 1

    var body: some View {
        ScrollView {
            HStack(alignment: .top, spacing: 12) {
                Panel(title: "Точки и звёзды") {
                    Picker("Первый куспид", selection: $firstCusp) {
                        ForEach(UInt8(1)...12, id: \.self) { Text(roman($0)).tag($0) }
                    }
                    .frame(maxWidth: 190)
                    LongitudeTable(title: "Арабские точки", rows: parts)
                    LongitudeTable(
                        title: "Высшие планеты",
                        rows: chart.positions[7..<10].map { ($0.body.title, $0.longitude) })
                    LongitudeTable(title: "Неподвижные звёзды", rows: chart.stars.map { ($0.name, $0.longitude) })
                }
                .frame(width: 230)
                DignitiesPanel(chart: chart).frame(width: 220)
            }
            .padding(8)
            .frame(maxWidth: .infinity, alignment: .topLeading)
        }
    }

    private var parts: [(String, Double)] {
        engine.partsFromCusp(chart: chart, firstCusp: firstCusp).map { ($0.kind.title, $0.longitude) }
    }
}
