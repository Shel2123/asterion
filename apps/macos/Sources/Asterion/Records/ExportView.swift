import EngineBindings
import SwiftUI
import UniformTypeIdentifiers

/// "Экспорт базы данных": which databases go into the file.
struct ExportView: View {
    let model: AppModel
    @State private var chosen: Set<Int64>
    @Environment(\.dismiss) private var dismiss

    init(model: AppModel) {
        self.model = model
        _chosen = State(initialValue: [model.collectionID])
    }

    var body: some View {
        Form {
            Section("Базы") {
                Toggle("Все базы", isOn: all)
                ForEach(model.collections, id: \.id) { item in
                    Toggle(isOn: isChosen(item.id)) {
                        LabeledContent(item.name, value: "\(item.count)")
                    }
                }
            }
            Section {
                Text("Открытие в старом Sotis не проверено. В файл попадают имя, пол, время, смещение, место и комментарий; настройки расчёта и отметки о проверке времени остаются здесь.")
                Text("Если записи пришли из Sotis, номера у них прежние: при импорте туда они заменят свои старые версии.")
            }
            .foregroundStyle(.secondary)
        }
        .formStyle(.grouped)
        .toggleStyle(.checkbox)
        .frame(width: 440, height: 460)
        .toolbar {
            ToolbarItem(placement: .cancellationAction) { Button("Отмена") { dismiss() } }
            ToolbarItem(placement: .confirmationAction) {
                Button("Сохранить…", action: save).disabled(chosen.isEmpty)
            }
        }
    }

    private var all: Binding<Bool> {
        Binding {
            chosen.count == model.collections.count
        } set: {
            chosen = $0 ? Set(model.collections.map(\.id)) : []
        }
    }

    private func isChosen(_ id: Int64) -> Binding<Bool> {
        Binding { chosen.contains(id) } set: { if $0 { chosen.insert(id) } else { chosen.remove(id) } }
    }

    private func save() {
        let list = model.collections.filter { chosen.contains($0.id) }
        // Named like the files Sotis suggests, with our own name.
        let day = Date.now.formatted(.iso8601.year().month().day())
        guard let file = FilePanel.save(list.count == 1 ? list[0].name : "Asterion_\(day)", as: .sdb) else { return }
        dismiss()
        Task { await model.exportDatabases(list.map(\.id), to: file) }
    }
}
