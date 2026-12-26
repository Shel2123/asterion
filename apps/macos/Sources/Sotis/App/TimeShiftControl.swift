import EngineBindings
import SwiftUI

/// "Динамика времени": moves the open chart by a chosen step.
struct TimeShiftControl: View {
    @Bindable var model: AppModel

    var body: some View {
        HStack(spacing: 4) {
            Button("Назад", systemImage: "chevron.left") { model.shift(-1) }
                .help("Сдвинуть время назад, ⌥⌘←")
            TextField("Шаг", value: $model.shiftAmount, format: .number.grouping(.never))
                .frame(width: 36)
                .multilineTextAlignment(.trailing)
                .textFieldStyle(.roundedBorder)
            Picker("Единица", selection: $model.shiftUnit) {
                ForEach(TimeUnit.all, id: \.self) { Text($0.title) }
            }
            .labelsHidden()
            .fixedSize()
            Button("Вперёд", systemImage: "chevron.right") { model.shift(1) }
                .help("Сдвинуть время вперёд, ⌥⌘→")
        }
        .labelStyle(.iconOnly)
        .padding(.horizontal, 6)
    }
}

extension TimeUnit {
    static let all: [TimeUnit] = [.second, .minute, .hour, .day, .week, .month, .year]

    var title: String {
        switch self {
        case .second: "сек"
        case .minute: "мин"
        case .hour: "час"
        case .day: "день"
        case .week: "неделя"
        case .month: "месяц"
        case .year: "год"
        }
    }
}
