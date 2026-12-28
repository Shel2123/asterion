import EngineBindings
import SwiftUI

/// The name of the chart and the warnings above the wheel. The height does not depend on the text,
/// so the wheel keeps its place and size from chart to chart.
struct ChartNotes: View {
    /// Room for the name, two lines of details and two lines of warnings.
    private static let height: CGFloat = 112

    let model: AppModel
    let tab: OpenChart
    let chart: Chart

    var body: some View {
        VStack(spacing: 4) {
            Text(tab.title).font(.title3.bold()).lineLimit(1)
            Text(details).lineLimit(2).font(.callout).foregroundStyle(.secondary).multilineTextAlignment(.center)
            if case .return = tab.selected.kind {
                ReturnChooser(model: model, tab: tab)
            } else if let moment = tab.selected.moment, !tab.selected.kind.isMean {
                Text("Момент карты: \(moment)").monospacedDigit()
            }
            if let client = tab.client, tab.selected.kind == .natal {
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
        .fixedSize(horizontal: false, vertical: true)
        .frame(height: Self.height, alignment: .top)
    }

    /// Keeps "в. д." and "с. ш." on one line.
    private var details: String {
        tab.details.replacing(/\ ([сюзв])\. ([шд])\./) { "\u{a0}\($0.1).\u{a0}\($0.2)." }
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
