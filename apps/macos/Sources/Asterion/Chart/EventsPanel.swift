import EngineBindings
import SwiftUI

/// "События в пределах знака".
struct EventsPanel: View {
    let chart: Chart
    let events: [SignEvent]
    let clock: EventClock

    var body: some View {
        Panel(title: "События в пределах знака", isFlexible: true) {
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 5) {
                    section("Предшествующие события", events.filter { $0.jdUt < chart.input.jdUt })
                    section("Последующие события", events.filter { $0.jdUt >= chart.input.jdUt })
                }
            }
        }
    }

    @ViewBuilder
    private func section(_ title: String, _ list: [SignEvent]) -> some View {
        Text(title).font(.system(size: 11)).foregroundStyle(.secondary).padding(.top, 3)
        ForEach(list, id: \.self) { event in
            EventRow(event: event, clock: clock)
            .textSelection(.enabled)
        }
    }
}
