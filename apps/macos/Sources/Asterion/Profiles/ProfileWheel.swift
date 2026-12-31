import EngineBindings
import SwiftUI

/// The wheel of a profile. The lines go from the outer visible chart to the inner one.
struct ProfileWheel: View {
    let model: AppModel
    let tab: OpenChart
    let content: PanelContent
    let charts: [PanelChart]
    @State private var hidden: Set<UInt32>
    @AppStorage(WheelView.equalHousesKey) private var equalHouses = true

    init(model: AppModel, tab: OpenChart, content: PanelContent, charts: [PanelChart]) {
        (self.model, self.tab, self.content, self.charts) = (model, tab, content, charts)
        var hidden = Set<UInt32>()
        if case .wheel(_, _, let shown, _, _, _, _, _) = content {
            hidden = Set(zip(charts, shown).filter { !$0.1 }.map(\.0.id))
        }
        _hidden = State(initialValue: hidden)
    }

    var body: some View {
        if case .wheel(let start, let equal, _, let active, let hasSwitches, _, let without, let noAspects) = content {
            VStack(spacing: 4) {
                if hasSwitches && charts.count > 1 { switches }
                let rings = rings(without: without)
                if rings.isEmpty {
                    PanelNote(text: "Все карты скрыты или не рассчитаны", symbol: "eye.slash")
                } else {
                    let wheel = WheelPicture(
                        rings: rings, aspects: aspects(rings, without: without + noAspects), pair: pair(rings),
                        active: activeID(active, rings), start: start,
                        equalHouses: tab.profile.profile.usesOpenCharts ? equalHouses : equal)
                    wheel
                }
            }
        }
    }

    private var switches: some View {
        HStack(spacing: 6) {
            ForEach(charts) { item in
                let isShown = !hidden.contains(item.id)
                Button {
                    if isShown { hidden.insert(item.id) } else { hidden.remove(item.id) }
                } label: {
                    HStack(spacing: 5) {
                        Circle().fill(Palette.chart(item.ring)).frame(width: 8, height: 8)
                        Text(item.member.kind.shortTitle).lineLimit(1)
                    }
                    .padding(.horizontal, 7)
                    .padding(.vertical, 3)
                    .opacity(isShown ? 1 : 0.4)
                }
                .buttonStyle(.plain)
                .background(Palette.paper, in: .capsule)
                .help((isShown ? "Скрыть карту " : "Показать карту ") + item.member.listTitle)
                .accessibilityAddTraits(isShown ? .isSelected : [])
            }
        }
        .font(.system(size: 11))
    }

    private func rings(without: [PairMember]) -> [SetWheelPainter.Ring] {
        charts.compactMap { item in
            guard !hidden.contains(item.id), var chart = item.chart else { return nil }
            chart.positions.removeAll { without.contains(.body($0.body)) }
            return SetWheelPainter.Ring(id: item.id, chart: chart, index: item.ring)
        }
    }

    private func pair(_ rings: [SetWheelPainter.Ring]) -> OpenChart.Pair {
        // The user chooses the pair on a screen for open charts.
        if tab.profile.profile.usesOpenCharts { return tab.pair }
        return OpenChart.Pair(first: rings[rings.count - 1].id, second: rings[0].id)
    }

    private func aspects(_ rings: [SetWheelPainter.Ring], without: [PairMember]) -> [Aspect] {
        let pair = pair(rings)
        let ends = [pair.first, pair.second].compactMap { id in charts.first { $0.id == id && !hidden.contains(id) } }
        guard ends.count == 2 else { return [] }
        return model.aspects(from: ends[0], to: ends[1])
            .filter { !without.contains($0.first) && !without.contains($0.second) }
    }

    private func activeID(_ active: UInt32, _ rings: [SetWheelPainter.Ring]) -> UInt32 {
        let chosen = charts.indices.contains(Int(active)) ? charts[Int(active)].id : rings[0].id
        return rings.contains { $0.id == chosen } ? chosen : rings[0].id
    }
}

private struct WheelPicture: View {
    let rings: [SetWheelPainter.Ring]
    let aspects: [Aspect]
    let pair: OpenChart.Pair
    let active: UInt32
    let start: WheelStart
    let equalHouses: Bool

    var body: some View {
        Canvas { context, size in
            if rings.count == 1 {
                WheelPainter(chart: only, size: size, equalHouses: equalHouses, start: left).draw(in: &context)
            } else {
                SetWheelPainter(
                    rings: rings, pair: pair, aspects: aspects, size: size, equalHouses: equalHouses,
                    active: active, start: left)?.draw(in: &context)
            }
        }
        .aspectRatio(1, contentMode: .fit)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .accessibilityLabel("Круг, карт: \(rings.count)")
        .accessibilityHint("Те же данные есть в таблицах")
    }

    private var only: Chart {
        var chart = rings[0].chart
        chart.aspects = aspects
        return chart
    }

    /// The longitude on the left of the wheel.
    private var left: Double {
        let houses = rings[0].chart.houses
        return switch start {
        case .aries: 0
        case .ascendant: houses.cusps[0]
        case .activeAscendant: (rings.first { $0.id == active } ?? rings[0]).chart.houses.cusps[0]
        case .taurus: 30
        case .midheaven: (houses.midheaven + 90).truncatingRemainder(dividingBy: 360)
        }
    }
}
