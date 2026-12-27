import EngineBindings
import SwiftUI

/// "Анализ хорара" of the active chart.
struct HoraryView: View {
    let model: AppModel

    var body: some View {
        Group {
            if let tab = model.active, case .ready(let chart, let events) = tab.state {
                let clock = EventClock(model.engine, tab, chart)
                TabView {
                    PassageView(engine: model.engine, chart: chart, clock: clock)
                        .tabItem { Text("Аспекты и рецепции") }
                    EventsPanel(chart: chart, events: events, clock: clock)
                        .tabItem { Text("События") }
                    AddonsView(engine: model.engine, chart: chart)
                        .tabItem { Text("Дополнения") }
                }
                .padding()
            } else {
                ContentUnavailableView(
                    "Нет открытой карты", systemImage: "circle.hexagongrid",
                    description: Text("Откройте карту в главном окне."))
            }
        }
        .frame(minWidth: 520, minHeight: 480)
        .navigationTitle("Анализ хорара")
        .navigationSubtitle(model.active?.title ?? "")
    }
}
