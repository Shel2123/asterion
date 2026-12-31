import EngineBindings
import SwiftUI

struct DetailView: View {
    let model: AppModel
    let tab: OpenChart

    var body: some View {
        // A profile with charts of its own shows the rest even when one of them is not calculated.
        let hasOthers = !tab.profile.profile.usesOpenCharts && tab.members.contains { $0.chart != nil }
        switch tab.state {
        case .ready: ProfileScreenView(model: model, tab: tab)
        case _ where hasOthers: ProfileScreenView(model: model, tab: tab)
        case .blocked:
            let status = tab.client?.timeStatus ?? .missing
            ContentUnavailableView {
                Label(status.title, systemImage: "clock.badge.exclamationmark")
            } description: {
                Text(status.explanation)
            } actions: {
                if status == .missing {
                    Button("Ввести данные") { model.sheet = .edit(tab) }
                } else {
                    Button("Проверить время") { model.sheet = .review(tab.client?.id) }
                        .buttonStyle(.borderedProminent)
                    Button("Ввести вручную") { model.sheet = .edit(tab) }
                }
            }
        case .failed(let text):
            ContentUnavailableView(
                "Карта не рассчитана", systemImage: "exclamationmark.triangle", description: Text(text))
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
