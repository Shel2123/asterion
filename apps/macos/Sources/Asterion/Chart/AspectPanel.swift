import EngineBindings
import SwiftUI

/// The aspect table of Sotis, to cusps or between bodies.
struct AspectPanel: View {
    let chart: Chart
    @State private var toCusps: Bool

    init(chart: Chart, toCusps: Bool) {
        self.chart = chart
        _toCusps = State(initialValue: toCusps)
    }

    var body: some View {
        Panel(title: "Аспекты") {
            Picker("Аспекты", selection: $toCusps) {
                Text("К куспидам").tag(true)
                Text("Между планетами").tag(false)
            }
            .pickerStyle(.segmented)
            .labelsHidden()
            AspectGrid(chart: chart, rows: toCusps ? cusps : bodies)
        }
    }

    private var cusps: [PairMember] { (1...12).map { .cusp($0) } }
    private var bodies: [PairMember] { chart.positions.dropFirst().map { .body($0.body) } }
}
