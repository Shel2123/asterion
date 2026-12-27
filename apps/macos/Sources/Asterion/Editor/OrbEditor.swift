import EngineBindings
import SwiftUI

/// Orbs of the main objects for one aspect at a time.
struct OrbEditor: View {
    @Binding var scheme: OrbScheme
    @State private var index = 0

    /// Slots of the engine that share a row. The first one is shown, all of them are written.
    private static let rows: [(String, [Int])] = [
        ("Солнце", [0]), ("Луна", [1]), ("Меркурий", [2]), ("Венера", [3]), ("Марс", [4]),
        ("Юпитер", [5]), ("Сатурн", [6]), ("Уран", [7]), ("Нептун", [8]), ("Плутон", [9]),
        ("Узлы", [10]), ("Лилит", [12]), ("Колесо Фортуны", [15]), ("Угловые куспиды", [13]),
        ("Остальные куспиды", [14]),
    ]

    var body: some View {
        DisclosureGroup("Орбисы, схема \(scheme.name)") {
            Picker("Аспект", selection: $index) {
                ForEach(scheme.aspects.indices, id: \.self) { i in
                    let angle = scheme.aspects[i].angle
                    Text("\(AspectStyle(angle: angle).title), \(Int(angle))°")
                }
            }
            if scheme.aspects.indices.contains(index) {
                Grid(alignment: .leading) {
                    GridRow {
                        Text("Объект")
                        Text("Сходится")
                        Text("Расходится")
                    }
                    .font(.caption).foregroundStyle(.secondary)
                    ForEach(Self.rows, id: \.0) { title, slots in
                        GridRow {
                            Text(title)
                            field("\(title), сходится", \.applying, slots)
                            field("\(title), расходится", \.separating, slots)
                        }
                    }
                }
            }
        }
    }

    private func field(
        _ label: String, _ side: WritableKeyPath<AspectOrbs, [Double]>, _ slots: [Int]
    ) -> some View {
        TextField(
            label, value: $scheme.aspects[index][dynamicMember: side][slots[0]],
            format: .number.precision(.fractionLength(0...2))
        )
        .labelsHidden()
        .frame(width: 70)
    }
}
