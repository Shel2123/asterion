import EngineBindings
import SwiftUI

struct AspectsTable: View {
    let chart: Chart
    @State private var showsMinor = true

    var body: some View {
        List {
            UncheckedNote()
            Section("Сетка") { AspectGrid(chart: chart) }
            Section {
                AspectList(aspects: visible.filter { !$0.hasCusp })
            } header: {
                HStack {
                    Text("Между планетами")
                    Spacer()
                    Toggle("Минорные", isOn: $showsMinor).toggleStyle(.checkbox)
                }
            }
            Section("К куспидам") { AspectList(aspects: visible.filter(\.hasCusp)) }
        }
        .textSelection(.enabled)
    }

    private var visible: [Aspect] {
        chart.aspects.filter { showsMinor || AspectStyle(angle: $0.angle).nature != .minor }
    }
}

extension Aspect {
    var hasCusp: Bool {
        if case .cusp = second { true } else { false }
    }
}

struct AspectList: View {
    let aspects: [Aspect]

    var body: some View {
        if aspects.isEmpty { Text("Нет").foregroundStyle(.secondary) }
        Grid(alignment: .leading, verticalSpacing: 6) {
            ForEach(aspects, id: \.self) { aspect in
                let style = AspectStyle(angle: aspect.angle)
                GridRow {
                    Text(aspect.first.title)
                    AspectSymbol(style: style)
                    Text(aspect.second.title)
                    Text(Degrees.short(aspect.orb)).monospacedDigit().bold(aspect.exact)
                    Text(aspect.motion == .applying ? "сходится" : "расходится")
                        .foregroundStyle(.secondary)
                }
            }
        }
    }
}

struct AspectSymbol: View {
    let style: AspectStyle

    var body: some View {
        Text(style.symbol + (style.symbol.count == 1 ? "\u{FE0E}" : ""))
            .font(style.symbol.count == 1 ? .custom("Apple Symbols", size: 17, relativeTo: .body) : .caption)
            .foregroundStyle(style.color)
            .help(style.title)
            .accessibilityLabel(style.title)
    }
}
