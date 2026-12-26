import EngineBindings
import SwiftUI

struct ChartView: View {
    let model: AppModel
    let client: Client
    let chart: Chart
    @State private var table = ChartTable.positions

    var body: some View {
        HStack(spacing: 0) {
            VStack(alignment: .leading) {
                ChartHeader(model: model, client: client, chart: chart)
                WheelView(chart: chart)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            .padding()
            .frame(minWidth: 400, maxWidth: .infinity, maxHeight: .infinity)
            Divider()

            VStack(spacing: 0) {
                Picker("Таблица", selection: $table) {
                    ForEach(ChartTable.allCases) { Text($0.title).tag($0) }
                }
                .pickerStyle(.segmented)
                .labelsHidden()
                .padding()
                switch table {
                case .positions: PositionsTable(chart: chart)
                case .aspects: AspectsTable(chart: chart)
                case .dignities: DignitiesTable(chart: chart)
                case .points: PointsTable(chart: chart)
                case .place: PlaceTab(client: client, chart: chart)
                }
            }
            // Five tab titles need this much.
            .frame(width: 510)
        }
        .navigationTitle(client.name)
        .toolbar {
            Button("Изменить", systemImage: "pencil") { model.sheet = .edit(client) }
                .help("Изменить данные и настройки карты")
        }
    }
}

enum ChartTable: CaseIterable, Identifiable {
    case positions, aspects, dignities, points, place

    var id: Self { self }

    var title: String {
        switch self {
        case .positions: "Планеты"
        case .aspects: "Аспекты"
        case .dignities: "Достоинства"
        case .points: "Точки"
        case .place: "Место"
        }
    }
}
