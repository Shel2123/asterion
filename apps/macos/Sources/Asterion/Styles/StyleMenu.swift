import EngineBindings
import SwiftUI

/// The lines of the menu of styles, in the toolbar and in the menu bar.
struct StyleChoice: View {
    let model: AppModel

    var body: some View {
        Picker("Стиль", selection: Binding(get: { model.style?.name }, set: model.choose(style:))) {
            Text("Без стиля, свои настройки").tag(String?.none)
            ForEach(model.styles, id: \.name) { Text($0.name).tag(String?.some($0.name)) }
        }
        .pickerStyle(.inline)
        .labelsHidden()
        if !model.damagedStyles.isEmpty {
            Section("Не читаются") { ForEach(model.damagedStyles, id: \.self) { Text($0) } }
        }
        Button("Взять профили и стили из папки Sotis…") { model.takeProfiles() }
    }
}

struct StyleMenu: View {
    let model: AppModel

    var body: some View {
        Menu(model.style?.name ?? "Стиль", systemImage: "text.book.closed") { StyleChoice(model: model) }
            .labelStyle(.titleAndIcon)
            .fixedSize()
            .help("Стиль школы: система домов, орбисы, планеты. Сами карты не меняются")
    }
}

extension TakenStyle {
    var reasons: String {
        if isDamaged { return "файл не читается" }
        let objects = notes.compactMap { if case .unknownObject(let code) = $0 { code } else { nil } }
        let missing = objects.isEmpty ? [] : ["нет объектов: \(objects.joined(separator: ", "))"]
        return (notes.compactMap(\.text) + missing).joined(separator: "; ")
    }
}

private extension StyleNote {
    /// Nil for objects, which go into one line.
    var text: String? {
        switch self {
        case .unknownKind(let title): "нет типа карты «\(title)»"
        case .unknownObject: nil
        case .unknownHouseSystem: "неизвестная система домов, останется ваша"
        case .noOrbs(let file): file.isEmpty ? "орбисы не указаны, взяты обычные" : "нет файла орбисов \(file), взяты обычные"
        case .badValue(let key): "непонятное значение \(key)"
        }
    }
}

extension Style {
    /// The kinds of charts the school works with, whatever their numbers are. Mean charts are always there.
    var kindLines: Set<ChartKind> {
        Set(kinds.compactMap(\.kind).map(KindChoice.line) + [.composite, .average])
    }
}
