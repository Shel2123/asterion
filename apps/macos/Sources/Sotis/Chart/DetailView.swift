import EngineBindings
import SwiftUI

struct DetailView: View {
    let model: AppModel

    var body: some View {
        if let client = model.selected {
            switch model.chart {
            case .ready(let chart):
                ChartView(model: model, client: client, chart: chart)
            case .blocked:
                ContentUnavailableView {
                    Label(client.timeStatus.title, systemImage: "clock.badge.exclamationmark")
                } description: {
                    Text(client.timeStatus.explanation)
                } actions: {
                    if client.timeStatus == .missing {
                        Button("Ввести данные") { model.sheet = .edit(client) }
                    } else {
                        Button("Проверить время") { model.sheet = .review(client.id) }
                            .buttonStyle(.borderedProminent)
                        Button("Ввести вручную") { model.sheet = .edit(client) }
                    }
                }
                .navigationTitle(client.name)
            case .failed(let text):
                ContentUnavailableView(
                    "Карта не рассчитана", systemImage: "exclamationmark.triangle", description: Text(text))
            case .none:
                ContentUnavailableView(client.name, systemImage: "folder")
            }
        } else {
            ContentUnavailableView(
                "Выберите карту", systemImage: "circle.hexagongrid",
                description: Text("Или создайте новую: ⌘N"))
        }
    }
}

extension TimeStatus {
    var explanation: String {
        switch self {
        case .offsetLost: "Sotis сохранила верное время UTC, но потеряла смещение. Проверьте местное время, и карта откроется."
        case .needsReview: "Sotis потеряла смещение, а подтверждения времени в копиях нет. Карта откроется после вашей проверки."
        case .conflict: "В базе и её копиях записано разное время. Выберите верное."
        case .missing: "Для карты нужны дата, время и место."
        case .unverified: "Смещение подходит к месту, но других подтверждений времени нет."
        case .verified, .confirmed: ""
        }
    }
}
