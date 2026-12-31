import EngineBindings
import SwiftUI

/// Aspects between any two charts of the tab, or inside one of them.
struct PairPanel: View {
    let model: AppModel
    let tab: OpenChart
    @State private var toCusps: Bool

    init(model: AppModel, tab: OpenChart, toCusps: Bool) {
        self.model = model
        self.tab = tab
        _toCusps = State(initialValue: toCusps)
    }

    var body: some View {
        Panel(title: "Аспекты") {
            Grid(alignment: .leading, verticalSpacing: 4) {
                picker("От", tab.pair.first) { model.showPair($0, tab.pair.second, in: tab) }
                picker("К", tab.pair.second) { model.showPair(tab.pair.first, $0, in: tab) }
            }
            HStack {
                Text("Орбисы карты «от»").foregroundStyle(.secondary)
                    .help("Как в Sotis: набор орбисов берётся у карты, от которой строятся аспекты")
                Spacer()
                Button("Поменять местами", systemImage: "arrow.up.arrow.down") {
                    model.showPair(tab.pair.second, tab.pair.first, in: tab)
                }
                .labelStyle(.iconOnly)
                .help("Поменять местами")
            }
            Picker("Аспекты", selection: $toCusps) {
                Text("Между планетами").tag(false)
                Text("К куспидам").tag(true)
            }
            .pickerStyle(.segmented)
            .labelsHidden()
            if let first = chart(tab.pair.first), let second = chart(tab.pair.second) {
                AspectGrid(
                    aspects: tab.pairAspects.without(tab.hiding.inAspects ?? tab.hiding.objects), columns: first.positions.map { .body($0.body) },
                    rows: toCusps ? AspectGrid.cusps : rows(second))
            } else {
                Text("Одна из карт не рассчитана").foregroundStyle(.secondary)
            }
        }
    }

    private func chart(_ id: UInt32) -> Chart? {
        tab.member(id)?.chart.map { tab.hiding.applied(to: $0, inAspects: true) }
    }

    private func rows(_ second: Chart) -> [PairMember] {
        let bodies = second.positions.map { PairMember.body($0.body) }
        // Inside one chart the first row would be empty.
        return tab.pair.first == tab.pair.second ? Array(bodies.dropFirst()) : bodies
    }

    private func picker(_ title: String, _ value: UInt32, _ choose: @escaping (UInt32) -> Void) -> some View {
        GridRow {
            Text(title)
            Picker(title, selection: Binding(get: { value }, set: choose)) {
                ForEach(tab.members) { Text($0.listTitle).tag($0.id) }
            }
            .labelsHidden()
        }
    }
}
