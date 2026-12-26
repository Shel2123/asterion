import EngineBindings
import SwiftUI

struct PreferencesView: View {
    let engine: Engine
    @State private var settings: ChartSettings?
    @State private var errorText: String?

    var body: some View {
        VStack(alignment: .leading) {
            if settings != nil {
                CalculationForm(settings: Binding($settings) ?? .constant(engine.factorySettings()))
            }
            HStack {
                Text(errorText ?? "Применяется к новым картам. Сохранённые карты не меняются.")
                    .foregroundStyle(errorText == nil ? .secondary : Palette.hard)
                Spacer()
                Button("Как в Sotis") { settings = engine.factorySettings() }
            }
            .padding()
        }
        .frame(width: 560, height: 600)
        .onAppear(perform: load)
        .onChange(of: settings) { old, new in
            if old != nil, let new { save(new) }
        }
    }

    private func load() {
        do { settings = try engine.defaultSettings() } catch { errorText = message(for: error) }
    }

    private func save(_ new: ChartSettings) {
        do {
            try engine.setDefaultSettings(settings: new)
            errorText = nil
        } catch {
            errorText = message(for: error)
        }
    }
}
