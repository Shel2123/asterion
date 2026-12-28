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
                    if tab.isSet { PairPanel(model: model, tab: tab) } else { AspectPanel(chart: chart) }
                }
            }
            .frame(width: 330)

            VStack(spacing: 8) {
                ChartNotes(model: model, tab: tab, chart: chart)
                Group {
                    if tab.isSet { SetWheelView(tab: tab) } else { WheelView(chart: chart) }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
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

            Group {
                if tab.selected.kind.isSky {
                    EventsPanel(chart: chart, events: events, clock: EventClock(model.engine, tab, chart))
                } else {
                    Panel(title: "События в пределах знака") {
                        Text("Это расчётная карта, такого неба не было. Событий у неё нет.")
                            .foregroundStyle(.secondary)
                    }
                }
            }
            .frame(width: 296)
        }
        .padding(10)
        .scrollIndicators(.never)
        .background(Palette.ring)
    }
}
