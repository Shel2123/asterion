import EngineBindings
import SwiftUI

/// A page of A4 in points.
enum PaperSize {
    static let width = 595.0
    static let height = 842.0
    static let margin = 30.0
    static let contentWidth = width - 2 * margin
    /// The bottom line takes the rest.
    static let contentHeight = height - 2 * margin - 20
}

/// The printed chart: the same values and the same blocks as on the screen.
struct ReportPages {
    let engine: Engine
    let tab: OpenChart
    let chart: Chart
    let events: [SignEvent]
    let equalHouses: Bool

    /// Two columns of rows on a page.
    static let eventsInColumn = 23
    static let aspectsInColumn = 34

    /// What is on each page, without its margins and bottom line.
    @MainActor
    var contents: [AnyView] { tab.isSet ? setContents : chartContents }

    /// The wheel with every chart, their tables, then the aspects of the chosen pair.
    @MainActor
    private var setContents: [AnyView] {
        var pages = [AnyView(SetFirstPage(tab: tab, equalHouses: equalHouses))]
        for member in tab.members {
            guard let chart = member.chart else { continue }
            pages.append(AnyView(TablesPage(
                title: "\(member.kind.shortTitle): \(member.titleBesideKind)", chart: tab.hiding.applied(to: chart))))
        }
        guard let first = tab.member(tab.pair.first), let second = tab.member(tab.pair.second) else { return pages }
        let title = "Аспекты: \(first.title) → \(second.title)"
        return pages + aspectPages(tab.pairAspects.without(tab.hiding.inAspects ?? tab.hiding.objects), "\(title), планеты", "\(title), куспиды")
    }

    @MainActor
    private func aspectPages(_ aspects: [Aspect], _ toBodies: String, _ toCusps: String) -> [AnyView] {
        let lists = [(toBodies, aspects.filter { !$0.hasCusp }), (toCusps, aspects.filter(\.hasCusp))]
        return lists.flatMap { title, list in
            list.pages(of: 2 * Self.aspectsInColumn).map { AnyView(AspectsPage(title: title, aspects: $0)) }
        }
    }

    @MainActor
    private var chartContents: [AnyView] {
        let clock = EventClock(engine, tab.selected, chart)
        let (shown, inAspects) = (tab.hiding.applied(to: chart), tab.hiding.applied(to: chart, inAspects: true))
        var pages = [AnyView(FirstPage(engine: engine, tab: tab, chart: shown, equalHouses: equalHouses))]
        pages.append(AnyView(TablesPage(chart: shown)))
        pages.append(AnyView(GridsPage(chart: inAspects)))
        pages += aspectPages(inAspects.aspects, "Аспекты между планетами", "Аспекты к куспидам")
        for part in events.pages(of: 2 * Self.eventsInColumn) {
            pages.append(AnyView(EventsPage(events: part, clock: clock)))
        }
        return pages
    }

    @MainActor
    var pages: [AnyView] {
        let contents = contents
        return contents.enumerated().map { index, content in
            AnyView(ReportPage(title: tab.tabTitle, number: index + 1, count: contents.count) { content })
        }
    }
}

extension Array {
    /// Parts of at most `size` elements in the same order.
    func pages(of size: Int) -> [[Element]] {
        stride(from: 0, to: count, by: size).map { Array(self[$0..<Swift.min($0 + size, count)]) }
    }
}

/// The margins and the bottom line that every page has.
struct ReportPage<Content: View>: View {
    let title: String
    let number: Int
    let count: Int
    @ViewBuilder let content: Content

    var body: some View {
        VStack(spacing: 8) {
            content.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            HStack {
                Text(title).lineLimit(1)
                Spacer()
                Text("\(number) из \(count)")
            }
            .font(.system(size: 8))
            .foregroundStyle(Palette.faint)
        }
        .padding(PaperSize.margin)
        .frame(width: PaperSize.width, height: PaperSize.height)
        .background(.white)
        .environment(\.colorScheme, .light)
    }
}

/// Who, when, where and how it was calculated, then the wheel.
struct FirstPage: View {
    let engine: Engine
    let tab: OpenChart
    let chart: Chart
    let equalHouses: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(tab.title).font(.system(size: 17, weight: .bold)).lineLimit(2)
            Grid(alignment: .topLeading, horizontalSpacing: 10, verticalSpacing: 2) {
                ForEach(ReportHeader(engine: engine, tab: tab, chart: chart).rows, id: \.0) { title, value in
                    GridRow {
                        Text(title).foregroundStyle(Palette.faint)
                        Text(value).fixedSize(horizontal: false, vertical: true)
                    }
                }
            }
            .font(.system(size: 9))
            if let note = chart.houses.fallbackNote {
                Text(note).font(.system(size: 10, weight: .semibold)).foregroundStyle(Palette.hard)
            }
            Canvas { context, size in
                WheelPainter(chart: chart, size: size, equalHouses: equalHouses).draw(in: &context)
            }
            .aspectRatio(1, contentMode: .fit)
            .frame(maxWidth: .infinity)
        }
    }
}

/// The lines that must be on paper, so the chart can be calculated again from it.
@MainActor
struct ReportHeader {
    let engine: Engine
    let tab: OpenChart
    let chart: Chart

    var rows: [(String, String)] {
        var rows: [(String, String)] = []
        if let draft = tab.draft {
            let zone = draft.time.zone.map { ", \($0)" } ?? ""
            rows.append(("Местное время", "\(TimeText.full(draft.time.local)) [\(TimeText.offset(draft.time.offsetSeconds))\(zone)]"))
            let utc = try? engine.civil(moment: Moment(jdUt: chart.input.jdUt, offsetSeconds: 0))
            rows.append(("UTC", utc.map(TimeText.full) ?? ""))
            rows.append(("Место", draft.place.name))
            rows.append((
                "Координаты",
                Coordinate.text(draft.place.latitude, .latitude) + ", "
                    + Coordinate.text(draft.place.longitude, .longitude)
            ))
        }
        let status: String =
            if tab.isUnsaved { "Время введено, карта не записана в базу" } else {
                tab.client?.timeStatus.title ?? ""
            }
        rows.append(("Время карты", status))
        rows.append(("Дома", chart.houses.title))
        rows.append(("Расчёт", chart.settings.summary))
        rows.append((
            "Версии",
            "Swiss Ephemeris \(chart.ephemerisVersion), программа \(AppResources.version), "
                + "ΔT \(chart.deltaTSeconds.formatted(.number.precision(.fractionLength(1)))) с"
        ))
        let comment = tab.draft?.comment ?? ""
        if !comment.isEmpty { rows.append(("Комментарий", String(comment.prefix(600)))) }
        return rows
    }
}

struct TablesPage: View {
    /// Only when the pages hold several charts.
    var title: String?
    let chart: Chart

    var body: some View {
        VStack(spacing: 10) {
            if let title {
                Text(title).font(.system(size: 13, weight: .semibold)).frame(maxWidth: .infinity, alignment: .leading)
            }
            PositionsPanel(chart: chart)
            HStack(alignment: .top, spacing: 10) {
                VStack(spacing: 10) {
                    DignitiesPanel(chart: chart)
                    AntisciaPanel(chart: chart)
                }
                PointsPanel(chart: chart)
            }
        }
    }
}

struct GridsPage: View {
    let chart: Chart

    var body: some View {
        VStack(spacing: 10) {
            if chart.houses.exist {
                Panel(title: "Аспекты к куспидам") {
                    AspectGrid(chart: chart, rows: (1...12).map { .cusp($0) }).frame(maxWidth: .infinity)
                }
            }
            Panel(title: "Аспекты между планетами") {
                AspectGrid(chart: chart, rows: chart.positions.dropFirst().map { .body($0.body) })
                    .frame(maxWidth: .infinity)
            }
        }
    }
}

struct AspectsPage: View {
    let title: String
    let aspects: [Aspect]

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(title).font(.system(size: 13, weight: .semibold))
            HStack(alignment: .top, spacing: 12) {
                ForEach(aspects.pages(of: ReportPages.aspectsInColumn), id: \.self) { column in
                    AspectList(aspects: column).font(.system(size: 8.5)).fixedSize()
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

struct EventsPage: View {
    let events: [SignEvent]
    let clock: EventClock

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("События в пределах знака").font(.system(size: 13, weight: .semibold))
            HStack(alignment: .top, spacing: 24) {
                ForEach(events.pages(of: ReportPages.eventsInColumn), id: \.self) { column in
                    VStack(alignment: .leading, spacing: 0) {
                        ForEach(column, id: \.self) { event in
                            EventRow(event: event, clock: clock).frame(height: 30)
                            Divider()
                        }
                    }
                    .font(.system(size: 11))
                    .frame(maxWidth: 255)
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
