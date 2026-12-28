import EngineBindings
import SwiftUI

/// Which return the chart is of, with its neighbours.
struct ReturnChooser: View {
    let model: AppModel
    let tab: OpenChart

    var body: some View {
        if case .return(_, let skip) = tab.selected.kind, let time = tab.draft?.time {
            HStack(spacing: 10) {
                step(skip - 1, "chevron.left", "Предыдущее", time)
                Text(current(skip, time)).monospacedDigit()
                step(skip + 1, "chevron.right", "Следующее", time)
            }
        }
    }

    private func moment(_ skip: Int32) -> ReturnMoment? { tab.selected.returns.first { $0.skip == skip } }

    private func current(_ skip: Int32, _ time: TimeChoice) -> String {
        let number = moment(skip).map { "Возвращение № \($0.number): " } ?? "Возвращение: "
        return number + (tab.selected.moment ?? "")
    }

    @ViewBuilder
    private func step(_ skip: Int32, _ image: String, _ title: String, _ time: TimeChoice) -> some View {
        let target = moment(skip)
        let text = target.map { "№ \($0.number), \(model.clockText($0.jdUt, time) ?? "")" }
        Button(title, systemImage: image) { target.map { model.choose($0, in: tab) } }
            .labelStyle(.iconOnly)
            .buttonStyle(.borderless)
            .disabled(target == nil)
            .help(text.map { "\(title): \($0)" } ?? "Рядом нет")
    }
}
