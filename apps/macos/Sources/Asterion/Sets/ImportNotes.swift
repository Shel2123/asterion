import EngineBindings
import SwiftUI

/// What did not come over from a file of Sotis, chart by chart.
struct ImportNotes: View {
    let notes: [SetNote]

    var body: some View {
        Form {
            section("Не открыты", notes.filter(\.reason.isSkipped))
            section("Открыты, но проверьте", notes.filter { !$0.reason.isSkipped })
            Section {
                Text("Оформление экранов и список показываемых объектов не переносятся. Исходный файл не изменён.")
                    .foregroundStyle(.secondary)
            }
        }
        .formStyle(.grouped)
        .textSelection(.enabled)
    }

    @ViewBuilder private func section(_ title: String, _ notes: [SetNote]) -> some View {
        if !notes.isEmpty {
            Section(title) { ForEach(notes.indices, id: \.self) { Text(notes[$0].text) } }
        }
    }
}

extension SetNote {
    var text: String {
        let chart = name.isEmpty ? "Карта \(number)" : "Карта \(number), «\(name)»"
        return "\(chart): \(reason.text)"
    }
}

extension NoteReason {
    var isSkipped: Bool {
        switch self {
        case .unknownKind, .noBase, .badData: true
        case .noOffset, .wasVirtual, .meanOfOne: false
        }
    }

    var text: String {
        switch self {
        case .unknownKind(let kind): "тип «\(kind)» пока не поддерживается."
        case .noBase: "нет опорной карты, или она сама не открыта."
        case .badData(let field): "не читается поле \(field)."
        case .noOffset: "в файле нет смещения от UTC, поэтому показано время UTC."
        case .wasVirtual: "в Sotis была виртуальной и брала время от другой карты. Здесь она самостоятельная."
        case .meanOfOne: "средняя карта из одной карты открыта как обычная."
        }
    }
}
