import EngineBindings
import SwiftUI

/// Every chart of a set with what it was calculated from, then the wheel.
struct SetFirstPage: View {
    let tab: OpenChart
    let equalHouses: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(tab.tabTitle).font(.system(size: 17, weight: .bold)).lineLimit(2)
            Grid(alignment: .topLeading, horizontalSpacing: 8, verticalSpacing: 4) {
                ForEach(tab.members.enumerated().map { ($0.offset, $0.element) }, id: \.1.id) { ring, member in
                    GridRow {
                        Circle().fill(Palette.chart(ring)).frame(width: 7, height: 7).padding(.top, 2)
                        VStack(alignment: .leading, spacing: 1) {
                            Text(heading(member)).font(.system(size: 9.5, weight: .semibold))
                            ForEach(lines(member), id: \.self) {
                                Text($0).fixedSize(horizontal: false, vertical: true)
                            }
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
            }
            .font(.system(size: 8.5))
            let rings = SetWheelPainter.Ring.all(of: tab)
            let (pair, aspects) = (tab.pair, tab.pairAspects.without(tab.hiding.objects))
            Canvas { context, size in
                SetWheelPainter(rings: rings, pair: pair, aspects: aspects, size: size, equalHouses: equalHouses)?
                    .draw(in: &context)
            }
            .aspectRatio(1, contentMode: .fit)
            .frame(maxWidth: .infinity)
            if let first = tab.member(pair.first), let second = tab.member(pair.second) {
                Text("Линии: \(first.listTitle) → \(second.listTitle)").font(.system(size: 9)).foregroundStyle(Palette.faint)
            }
        }
    }

    private func heading(_ member: SetMember) -> String {
        member.title == member.kind.title ? member.title : "\(member.title), \(member.kind.title)"
    }

    private func lines(_ member: SetMember) -> [String] {
        var lines = [member.details]
        let bases = member.bases.compactMap { tab.member($0)?.title }
        var link = bases.isEmpty ? "" : "Опорные карты: \(bases.joined(separator: ", "))"
        if bases.count == 1 { link = "Опорная карта: \(bases[0])" }
        if member.converse && member.kind.hasConverse { link += ", обратная карта" }
        if !link.isEmpty { lines.append(link) }
        if let moment = member.moment, !member.kind.isMean { lines.append("Момент карты: \(moment)") }
        switch member.state {
        case .ready(let chart, _): lines.append("Дома: \(chart.houses.title), \(chart.settings.summary)")
        case .failed(let text): lines.append(text)
        case .blocked: lines.append("Время не подтверждено")
        }
        return lines.filter { !$0.isEmpty }
    }
}
