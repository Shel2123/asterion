import SwiftUI

/// Shows what the entered time means, and asks when the clock gives two answers or none.
struct ResolutionRow: View {
    @Bindable var form: RecordForm

    var body: some View {
        switch form.resolution {
        case .incomplete(let hint):
            Label(hint, systemImage: "info.circle").foregroundStyle(.secondary)
        case .unique(let offset):
            LabeledContent(form.zone ?? "Смещение", value: TimeText.offset(offset))
        case .repeated(let first, let second):
            Label("Часы переводили назад, и это время было дважды.", systemImage: "clock.arrow.2.circlepath")
                .foregroundStyle(Palette.hard)
            Picker("Какое из двух", selection: $form.offset) {
                Text("Первое, \(TimeText.offset(first))").tag(Int32?.some(first))
                Text("Второе, \(TimeText.offset(second))").tag(Int32?.some(second))
            }
            .pickerStyle(.radioGroup)
        case .skipped:
            Label(
                "Такого времени не было: часы перевели вперёд. Исправьте время.",
                systemImage: "exclamationmark.triangle"
            )
            .foregroundStyle(Palette.hard)
        }
        if let utc = form.utc {
            LabeledContent("UTC", value: TimeText.full(utc))
        }
    }
}
