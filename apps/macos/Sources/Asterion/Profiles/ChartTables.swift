import EngineBindings
import SwiftUI

/// The names and data of the charts of a panel.
struct ChartTitles: View {
    let charts: [PanelChart]

    var body: some View {
        GeometryReader { area in
            // As many lines as there is room for; the rest stand side by side.
            let isLow = area.size.height < Double(charts.count) * 17
            let layout = isLow
                ? AnyLayout(HStackLayout(spacing: 16)) : AnyLayout(VStackLayout(alignment: .leading, spacing: 2))
            layout {
                ForEach(charts) { item in
                    let member = item.member
                    let kind = member.kind == .natal || member.title == member.kind.title ? "" : "\(member.kind.shortTitle): "
                    Text("\(Text("● ").foregroundStyle(Palette.chart(item.ring)))\(Text(kind + member.title).bold())  \(member.details)")
                        .lineLimit(1)
                        .minimumScaleFactor(0.5)
                        .help(member.details)
                }
            }
            .frame(width: area.size.width, height: area.size.height)
        }
        .font(.callout)
        .textSelection(.enabled)
    }
}

/// Positions of up to five charts next to each other.
struct PositionsOfCharts: View {
    let charts: [PanelChart]
    @State private var isTall = false

    var body: some View {
        Panel(title: "Координаты") {
            HStack(alignment: .top, spacing: 16) {
                ForEach(charts) { item in
                    VStack(alignment: .leading, spacing: 4) {
                        if charts.count > 1 { ChartHeader(item: item) }
                        if let chart = item.chart {
                            PositionColumns(chart: chart, isTall: isTall)
                        } else {
                            Text("Не рассчитана").foregroundStyle(.secondary)
                        }
                    }
                }
            }
        }
        .onGeometryChange(for: Bool.self) { $0.size.height > 1.6 * $0.size.width / Double(charts.count) } action: {
            isTall = $0
        }
    }
}

struct ChartHeader: View {
    let item: PanelChart

    var body: some View {
        HStack(spacing: 5) {
            Circle().fill(Palette.chart(item.ring)).frame(width: 8, height: 8)
            Text(item.member.listTitle).font(.system(size: 11, weight: .medium)).lineLimit(1)
                .frame(maxWidth: 130, alignment: .leading)
        }
        .help(item.member.listTitle)
    }
}

/// Uranus, Neptune and Pluto, which take no part in the rest of a horary.
struct HigherPlanetsPanel: View {
    let chart: Chart

    var body: some View {
        Panel(title: "Высшие планеты") {
            Grid(alignment: .trailing, horizontalSpacing: 6, verticalSpacing: 2) {
                ForEach(chart.positions.filter { [.uranus, .neptune, .pluto].contains($0.body) }, id: \.body) { p in
                    GridRow {
                        Glyph.planet(p.body, size: 18).help(p.body.title)
                        Text(p.motionMark).font(.system(size: 10, weight: .bold)).foregroundStyle(Palette.hard)
                        Text(ZodiacDegree(p.longitude).text).monospacedDigit()
                        Glyph.sign(p.longitude, size: 17)
                    }
                }
            }
            .textSelection(.enabled)
        }
    }
}

/// Events of any chart of the tab. Those of the selected one are known already.
struct ChartEvents: View {
    let model: AppModel
    let tab: OpenChart
    let member: SetMember
    let chart: Chart
    @State private var found: [SignEvent] = []

    var body: some View {
        Group {
            if member.kind.isSky {
                EventsPanel(chart: chart, events: events, clock: EventClock(model.engine, member, chart))
            } else {
                Panel(title: "События в пределах знака", isFlexible: true) {
                    Text("Это расчётная карта, такого неба не было. Событий у неё нет.")
                        .foregroundStyle(.secondary)
                }
            }
        }
        .onChange(of: chart.input, initial: true) {
            guard member.kind.isSky, member.id != tab.selectedID else { return }
            model.perform { found = try model.engine.signEvents(input: chart.input, settings: chart.settings) }
        }
    }

    private var events: [SignEvent] {
        if case .ready(_, let events) = member.state, member.id == tab.selectedID { events } else { found }
    }
}

/// The aspect table of a profile: which chart, objects or cusps on every side.
struct ProfileAspects: View {
    let model: AppModel
    let content: PanelContent
    let charts: [PanelChart]

    var body: some View {
        let (first, second) = (charts[0], charts.count > 1 ? charts[1] : charts[0])
        Panel(title: "Аспекты") {
            if first.id != second.id {
                HStack(spacing: 6) {
                    ChartHeader(item: first)
                    Image(systemName: "arrow.right").accessibilityLabel("к")
                    ChartHeader(item: second)
                }
            }
            if case .aspects(let fromCusps, let toCusps, let from, let to) = content,
                let a = first.chart, let b = second.chart
            {
                let isInner = first.id == second.id
                // Inside one chart every pair is found once, whichever way the table is turned.
                let aspects = model.aspects(from: first, to: second, cusps: fromCusps)
                let columns = side(a, fromCusps, from)
                let rows = side(b, toCusps, to)
                let isHalf = isInner && columns == rows
                AspectGrid(
                    aspects: isInner && !isHalf ? aspects + aspects.map(\.turned) : aspects,
                    columns: columns, rows: isHalf ? Array(rows.dropFirst()) : rows)
            } else {
                Text("Одна из карт не рассчитана").foregroundStyle(.secondary)
            }
        }
    }

    private func side(_ chart: Chart, _ cusps: Bool, _ only: [PairMember]) -> [PairMember] {
        if cusps { return chart.houses.exist ? AspectGrid.cusps : [] }
        let bodies = chart.positions.map { PairMember.body($0.body) }
        return only.isEmpty ? bodies : bodies.filter(only.contains)
    }
}

extension Aspect {
    var turned: Aspect {
        Aspect(first: second, second: first, angle: angle, orb: orb, motion: motion, exact: exact)
    }
}
