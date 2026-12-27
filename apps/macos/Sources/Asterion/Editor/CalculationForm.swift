import EngineBindings
import SwiftUI

/// Settings of one chart or the defaults for new ones.
struct CalculationForm: View {
    @Binding var settings: ChartSettings

    var body: some View {
        Form {
            Section("Положения") {
                Picker("Центр координат", selection: $settings.topocentric) {
                    Text("Топоцентр").tag(true)
                    Text("Геоцентр").tag(false)
                }
                Picker("Положения планет", selection: $settings.truePositions) {
                    Text("Истинные").tag(true)
                    Text("Видимые").tag(false)
                }
                Picker("Зодиак", selection: $settings.zodiac) {
                    ForEach(Zodiac.all, id: \.self) { Text($0.title) }
                }
                Picker("Лунные узлы", selection: $settings.node) {
                    Text("Истинные").tag(NodeKind.true)
                    Text("Средние").tag(NodeKind.mean)
                }
                Picker("Лилит", selection: $settings.lilith) {
                    Text("Средняя").tag(LilithKind.mean)
                    Text("Оскулирующая").tag(LilithKind.osculating)
                }
            }
            Section("Дома") {
                Picker("Система домов", selection: $settings.houseSystem) {
                    ForEach(HouseSystem.all, id: \.self) { Text($0.title) }
                }
            }
            Section("Аспекты") {
                Picker("Орбис пары", selection: $settings.orbs.rule) {
                    ForEach(OrbRule.all, id: \.self) { Text($0.title) }
                }
                Toggle("Мажорные только в своих знаках", isOn: $settings.majorAspectsWithinSigns)
                OrbEditor(scheme: $settings.orbs)
            }
        }
        .formStyle(.grouped)
    }
}
