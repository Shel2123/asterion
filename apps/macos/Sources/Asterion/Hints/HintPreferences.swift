import EngineBindings
import SwiftUI

struct HintPreferences: View {
    @AppStorage(WheelHints.key) private var stored = Data()

    var body: some View {
        Form {
            ForEach(WheelHints.Element.allCases, id: \.self) { element in
                Section("\(element.title): при наведении") {
                    ForEach(WheelHints.Key.allCases, id: \.self) { key in
                        Picker(key.title, selection: text(element, key)) {
                            ForEach(WheelHints.Text.choices(for: element), id: \.self) { Text($0.title) }
                        }
                    }
                }
            }
            Section("Планета: по щелчку") {
                ForEach(WheelHints.Key.allCases, id: \.self) { key in
                    Picker(key.title, selection: click(key)) {
                        ForEach(WheelHints.Click.allCases, id: \.self) { Text($0.title) }
                    }
                }
            }
            Button("Вернуть обычные") { stored = Data() }
        }
        .formStyle(.grouped)
        .frame(width: 560, height: 600)
    }

    private func text(_ element: WheelHints.Element, _ key: WheelHints.Key) -> Binding<WheelHints.Text> {
        Binding(get: { WheelHints(stored: stored).text(element, key) }) { new in
            var hints = WheelHints(stored: stored)
            hints.texts[element, default: [:]][key] = new
            stored = hints.stored
        }
    }

    private func click(_ key: WheelHints.Key) -> Binding<WheelHints.Click> {
        Binding(get: { WheelHints(stored: stored).click(key) }) { new in
            var hints = WheelHints(stored: stored)
            hints.clicks[key] = new
            stored = hints.stored
        }
    }
}
