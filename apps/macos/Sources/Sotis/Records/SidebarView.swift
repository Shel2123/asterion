import EngineBindings
import SwiftUI

struct SidebarView: View {
    @Bindable var model: AppModel
    @State private var prompt: NamePrompt?
    @State private var deleting: Client?

    var body: some View {
        List(model.nodes, children: \.children, selection: $model.selection) { node in
            RecordRow(client: node.client)
                .contextMenu { menu(for: node.client) }
        }
        .overlay {
            if model.nodes.isEmpty {
                if model.search.isEmpty {
                    ContentUnavailableView(
                        "Пока пусто", systemImage: "circle.dashed",
                        description: Text("Добавьте карту или импортируйте базу Sotis через меню «Файл»."))
                } else {
                    ContentUnavailableView.search(text: model.search)
                }
            }
        }
        .searchable(text: $model.search, placement: .sidebar, prompt: "Имя, дата, комментарий")
        .safeAreaInset(edge: .top) { CollectionPicker(model: model, prompt: $prompt) }
        .safeAreaInset(edge: .bottom) {
            if model.reviewCount > 0 {
                Button {
                    model.sheet = .review(nil)
                } label: {
                    Label("Проверить время: \(model.reviewCount)", systemImage: "clock.badge.exclamationmark")
                        .frame(maxWidth: .infinity)
                }
                .controlSize(.large)
                .padding()
            }
        }
        .toolbar {
            Button("Новая папка", systemImage: "folder.badge.plus") { prompt = .newFolder }
            Button("Новая карта", systemImage: "plus") { model.sheet = .newRecord }
        }
        .sheet(item: $prompt) { prompt in
            NameSheet(prompt: prompt) { name in apply(prompt, name) }
        }
        .confirmationDialog(
            "Удалить «\(deleting?.name ?? "")»?", isPresented: isDeleting, presenting: deleting
        ) { client in
            Button("Удалить", role: .destructive) { model.delete(client.id) }
        } message: { client in
            Text(client.isFolder ? "Карты из папки останутся и поднимутся на уровень выше." : "Отменить удаление нельзя.")
        }
    }

    private var isDeleting: Binding<Bool> {
        Binding { deleting != nil } set: { if !$0 { deleting = nil } }
    }

    @ViewBuilder
    private func menu(for client: Client) -> some View {
        if !client.isFolder {
            Button("Изменить…") { model.sheet = .edit(client) }
        }
        Button("Переименовать…") { prompt = .rename(client) }
        Menu("Переместить") {
            Button("На верхний уровень") { model.move(client.id, to: nil) }
            Divider()
            ForEach(model.clients.filter { $0.isFolder && $0.id != client.id }, id: \.id) { folder in
                Button(folder.name) { model.move(client.id, to: folder.id) }
            }
        }
        Divider()
        Button("Удалить…", role: .destructive) { deleting = client }
    }

    private func apply(_ prompt: NamePrompt, _ name: String) {
        switch prompt {
        case .newFolder: model.addFolder(named: name)
        case .newCollection: model.addCollection(named: name)
        case .renameCollection: model.renameCollection(to: name)
        case .rename(let client): model.rename(client.id, to: name)
        }
    }
}
