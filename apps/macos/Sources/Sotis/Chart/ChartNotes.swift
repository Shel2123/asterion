import EngineBindings
import SwiftUI

/// Warnings above the wheel. The name, the time and the place are in the title of the window.
struct ChartNotes: View {
    let model: AppModel
    let tab: OpenChart
    let chart: Chart

    var body: some View {
        VStack(spacing: 4) {
            Text(tab.title).font(.title3.bold())
            Text(tab.details).font(.callout).foregroundStyle(.secondary).multilineTextAlignment(.center)
            if let client = tab.client {
                if tab.isUnsaved {
                    note("Изменено, в базе прежние данные", "pencil.circle", "Вернуть") { model.revert(tab) }
                } else if client.timeStatus == .unverified {
                    note("Время не сверено", "clock.badge.questionmark", "Проверить…") {
                        model.sheet = .review(client.id)
                    }
                }
                if client.pending > 0 {
                    note("В источнике есть другая версия", "arrow.triangle.branch", "Сравнить…") {
                        model.sheet = .review(client.id)
                    }
                }
            }
            if let text = chart.houses.fallbackNote {
                Label(text, systemImage: "exclamationmark.triangle").foregroundStyle(Palette.hard)
            }
        }
        .font(.callout)
        .textSelection(.enabled)
        .padding(.top, 4)
    }

    private func note(
        _ text: String, _ image: String, _ title: String, action: @escaping () -> Void
    ) -> some View {
        HStack {
            Label(text, systemImage: image).foregroundStyle(Palette.hard)
            Button(title, action: action).buttonStyle(.link)
        }
    }
}
