import EngineBindings
import SwiftUI

/// One panel of a profile with the charts it is meant for.
struct PanelView: View {
    let model: AppModel
    let tab: OpenChart
    let panel: ProfilePanel

    var body: some View {
        content
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .contextMenu {
                if let screen = panel.leadsTo.map(Int.init), tab.profile.profile.screens.indices.contains(screen) {
                    Button("Перейти к «\(tab.profile.profile.screenTitle(screen))»") {
                        model.showScreen(screen, in: tab)
                    }
                }
            }
    }

    @ViewBuilder private var content: some View {
        switch panel.content {
        case .label(let text, let horizontal, let vertical, let owner):
            LabelPanel(text: owner ? NSFullUserName() : text, horizontal: horizontal, vertical: vertical)
        case .unsupported(let name):
            PanelNote(text: "\(PanelContent.title(ofSotis: name))\nПока не поддерживается", symbol: "hammer")
        case .status: PanelNote(text: "Статусная таблица пока не поддерживается", symbol: "hammer")
        default:
            let charts = model.charts(of: panel, in: tab)
            if charts.isEmpty { missing } else { ChartPanel(model: model, tab: tab, panel: panel, charts: charts) }
        }
    }

    @ViewBuilder private var missing: some View {
        if tab.panelSlots[panel.id]?.isEmpty ?? true {
            PanelNote(text: "Недоступно: неизвестно, какая карта нужна", symbol: "questionmark.circle")
        } else {
            PanelNote(text: "Карта убрана", symbol: "circle.dashed", title: "Выбрать карты…") {
                model.sheet = .profileCharts(.init(tab: tab, profile: tab.profile))
            }
        }
    }
}

/// A panel that shows charts. The first one is the main one.
private struct ChartPanel: View {
    let model: AppModel
    let tab: OpenChart
    let panel: ProfilePanel
    let charts: [PanelChart]

    private var content: PanelContent { panel.content }
    private var isOpenScreen: Bool { tab.profile.profile.usesOpenCharts }

    var body: some View {
        switch content {
        case .title:
            if isOpenScreen, let chart = charts[0].chart {
                ChartNotes(model: model, tab: tab, chart: chart)
            } else {
                ChartTitles(charts: charts)
            }
        case .image: PhotoPanel(model: model, member: charts[0].member)
        case .wheel: 
            ProfileWheel(
                model: model, tab: tab, content: content, charts: charts,
                place: "\(tab.profile.screen)/\(panel.id)")
        default:
            if let chart = charts[0].chart { table(chart) } else { PanelNote(failureOf: charts[0].member) }
        }
    }

    @ViewBuilder private func table(_ chart: Chart) -> some View {
        switch content {
        case .positions: PositionsOfCharts(charts: charts)
        case .aspects(_, let toCusps, _, _):
            if !isOpenScreen {
                ProfileAspects(model: model, content: content, charts: charts)
            } else if tab.isSet {
                PairPanel(model: model, tab: tab, toCusps: toCusps)
            } else {
                AspectPanel(chart: chart, toCusps: toCusps)
            }
        case .dignities: DignitiesPanel(chart: chart)
        case .antiscia: AntisciaPanel(chart: chart)
        case .starsAndPoints: PointsPanel(chart: chart)
        case .higherPlanets: HigherPlanetsPanel(chart: chart)
        case .events: ChartEvents(model: model, tab: tab, member: charts[0].member, chart: chart)
        case .ruler: DegreeRuler(chart: chart)
        case .crosses: CrossesPanel(engine: model.engine, chart: chart)
        case .horary: if isOpenScreen && tab.isSet { SetWheelView(tab: tab) } else { WheelView(chart: chart) }
        // These are drawn above, without a chart that is ready.
        case .title, .image, .wheel, .label, .status, .unsupported: EmptyView()
        }
    }
}

/// Why a panel is empty.
struct PanelNote: View {
    let text: String
    let symbol: String
    var title: String?
    var action: () -> Void = {}

    var body: some View {
        VStack(spacing: 6) {
            Image(systemName: symbol).font(.title3)
            Text(text).font(.callout).multilineTextAlignment(.center).minimumScaleFactor(0.6)
            if let title { Button(title, action: action) }
        }
        .foregroundStyle(.secondary)
        .padding(6)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Palette.paper.opacity(0.6), in: .rect(cornerRadius: 9))
        .overlay {
            RoundedRectangle(cornerRadius: 9)
                .strokeBorder(Palette.line.opacity(0.6), style: StrokeStyle(lineWidth: 1, dash: [5, 4]))
        }
    }
}

extension PanelNote {
    init(failureOf member: SetMember) {
        let reason =
            switch member.state {
            case .failed(let text): text
            case .blocked: "Время карты не подтверждено."
            case .ready: ""
            }
        self.init(text: reason, symbol: "exclamationmark.triangle")
    }
}

struct LabelPanel: View {
    let text: String
    let horizontal: Placement
    let vertical: Placement

    var body: some View {
        GeometryReader { area in
            // A narrow high label is read from the bottom to the top.
            let isUpright = area.size.height > 2 * area.size.width
            let size = isUpright ? CGSize(width: area.size.height, height: area.size.width) : area.size
            Text(text)
                .font(.headline)
                .minimumScaleFactor(0.5)
                .multilineTextAlignment(horizontal.text)
                .frame(width: size.width, height: size.height, alignment: Alignment(horizontal: horizontal.across, vertical: vertical.down))
                .rotationEffect(isUpright ? .degrees(-90) : .zero)
                .frame(width: area.size.width, height: area.size.height)
        }
        .textSelection(.enabled)
    }
}

extension Placement {
    fileprivate var across: HorizontalAlignment {
        switch self {
        case .start: .leading
        case .center: .center
        case .end: .trailing
        }
    }

    fileprivate var down: VerticalAlignment {
        switch self {
        case .start: .top
        case .center: .center
        case .end: .bottom
        }
    }

    fileprivate var text: TextAlignment {
        switch self {
        case .start: .leading
        case .center: .center
        case .end: .trailing
        }
    }
}
