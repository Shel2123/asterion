import EngineBindings
import SwiftUI

/// Everything about a chart on one screen, like the horary profile of Sotis.
struct ChartView: View {
    let model: AppModel
    let tab: OpenChart
    let chart: Chart
    let events: [SignEvent]

    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            ScrollView {
                VStack(spacing: 10) {
                    PositionsPanel(chart: chart)
                    AspectPanel(chart: chart)
                }
            }
            .frame(width: 330)

            VStack(spacing: 8) {
                ChartNotes(model: model, tab: tab, chart: chart)
                WheelView(chart: chart).frame(maxWidth: .infinity, maxHeight: .infinity)
                DegreeRuler(chart: chart).frame(height: 92)
            }
            .frame(minWidth: 320, maxWidth: .infinity)

            ScrollView {
                VStack(spacing: 10) {
                    DignitiesPanel(chart: chart)
                    AntisciaPanel(chart: chart)
                    PointsPanel(chart: chart)
                }
            }
            .frame(width: 194)

            EventsPanel(chart: chart, events: events, offset: offset, zone: tab.draft?.time.zone, engine: model.engine)
                .frame(width: 296)
        }
        .padding(10)
        .scrollIndicators(.never)
        .background(Palette.ring)
    }

    private var offset: Int32 { tab.draft?.time.offsetSeconds ?? 0 }
}
