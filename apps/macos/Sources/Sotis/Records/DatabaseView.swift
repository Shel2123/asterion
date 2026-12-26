import EngineBindings
import SwiftUI

/// "База данных": the list of databases, the table of records and the comment below it.
struct DatabaseView: View {
    @Bindable var model: AppModel
    @State private var prompt: NamePrompt?
    @State private var deleting: Client?
    @State private var editor: Editing?
    @Environment(\.openWindow) private var openWindow

    private enum Editing: Identifiable {
        case new
        case edit(Client)
        case review(Int64?)
        var id: String {
            switch self {
            case .new: "new"
            case .edit(let client): "\(client.id)"
            case .review: "review"
            }
        }
    }

    var body: some View {
        NavigationSplitView {
            List(selection: collection) {
                Section("Базы") {
                    ForEach(model.collections, id: \.id) { item in
                        Label(item.name, systemImage: "cylinder.split.1x2").badge(Int(item.count))
                    }
                }
            }
            .navigationSplitViewColumnWidth(min: 170, ideal: 200, max: 300)
            .safeAreaInset(edge: .bottom) { databaseButtons }
        } detail: {
            VStack(spacing: 0) {
                table
                Divider()
                CommentField(model: model, client: model.selected).id(model.selected?.id)
            }
        }
        .frame(minWidth: 900, minHeight: 480)
        .searchable(text: $model.search, prompt: "Имя, дата, комментарий")
        .toolbar { toolbar }
        .sheet(item: $prompt) { prompt in
            NameSheet(prompt: prompt) { name in apply(prompt, name) }
        }
        .sheet(item: $editor) { editor in
            switch editor {
            case .new: EditorView(model: model, target: .newRecord)
            case .edit(let client): EditorView(model: model, target: .record(client))
            case .review(let id): ReviewView(model: model, first: id)
            }
        }
        .confirmationDialog(
            "Удалить «\(deleting?.name ?? "")»?", isPresented: $deleting.isPresent, presenting: deleting
        ) { client in
            Button("Удалить", role: .destructive) { model.delete(client.id) }
        } message: { client in
            Text(client.isFolder ? "Карты из папки останутся и поднимутся на уровень выше." : "Отменить удаление нельзя.")
        }
    }

    /// The list needs an optional selection, the model always has one database.
    private var collection: Binding<Int64?> {
        Binding { model.collectionID } set: { if let id = $0 { model.collectionID = id } }
    }

    private var databaseButtons: some View {
        VStack(spacing: 8) {
            if model.reviewCount > 0 {
                Button("Проверить время: \(model.reviewCount)", systemImage: "clock.badge.exclamationmark") {
                    editor = .review(nil)
                }
            }
            HStack {
                Button("Новая база", systemImage: "plus") { prompt = .newCollection }
                Button("Переименовать базу", systemImage: "pencil") {
                    prompt = .renameCollection(model.collections.first { $0.id == model.collectionID }?.name ?? "")
                }
                Spacer()
            }
            .labelStyle(.iconOnly)
            .buttonStyle(.borderless)
        }
        .padding(10)
    }

    private var table: some View {
        Table(model.nodes, children: \.children, selection: $model.selection) {
            TableColumn("Имя / Событие") { (node: RecordNode) in NameCell(client: node.client) }
                .width(min: 180, ideal: 260)
            TableColumn("Дата и время") { node in
                Text(node.client.local.map(TimeText.full) ?? "").monospacedDigit()
            }
            .width(min: 140, ideal: 150)
            TableColumn("GMT") { node in
                Text(node.client.offsetSeconds.map(TimeText.offset) ?? "").monospacedDigit()
            }
            .width(min: 50, ideal: 56)
            TableColumn("Место") { node in Text(node.client.place?.name ?? "") }
                .width(min: 90, ideal: 130)
            TableColumn("Шир.") { node in
                Text(node.client.place.map { Degrees.way($0.latitude) } ?? "").monospacedDigit()
            }
            .width(min: 50, ideal: 60)
            TableColumn("Долг.") { node in
                Text(node.client.place.map { Degrees.way($0.longitude) } ?? "").monospacedDigit()
            }
            .width(min: 50, ideal: 64)
            TableColumn("Пол") { node in Text(node.client.isFolder ? "" : node.client.sex.letter) }
                .width(min: 30, ideal: 36)
        }
        .contextMenu(forSelectionType: Int64.self) { ids in
            if let client = client(ids) { menu(for: client) }
        } primaryAction: { ids in
            if let client = client(ids) { open(client) }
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
    }

    @ToolbarContentBuilder private var toolbar: some ToolbarContent {
        ToolbarItemGroup {
            Button("Добавить открытую карту", systemImage: "square.and.arrow.down") {
                model.active.map(model.writeToDatabase)
            }
            .help("Записать открытую карту в эту базу")
            .disabled(model.active?.isUnsaved != true)
            Button("Новая запись", systemImage: "plus") { editor = .new }.help("Новая запись")
            Button("Новая папка", systemImage: "folder.badge.plus") { prompt = .newFolder }.help("Новая папка")
            Button("Изменить", systemImage: "pencil") { model.selected.map(edit) }.help("Изменить")
                .disabled(model.selected == nil)
            Button("Удалить", systemImage: "trash") { deleting = model.selected }.help("Удалить")
                .disabled(model.selected == nil)
            Button("Открыть карту") { model.selected.map(open) }
                .help("Открыть карту. То же делает двойной щелчок")
                .disabled(model.selected?.isFolder != false)
        }
    }

    private func client(_ ids: Set<Int64>) -> Client? { model.clients.first { ids.contains($0.id) } }

    private func open(_ client: Client) {
        guard !client.isFolder else { return }
        model.open(client.id)
        openWindow(id: "main")
    }

    private func edit(_ client: Client) {
        if client.isFolder { prompt = .rename(client) } else { editor = .edit(client) }
    }

    @ViewBuilder
    private func menu(for client: Client) -> some View {
        if !client.isFolder {
            Button("Открыть карту") { open(client) }
            Button("Изменить…") { editor = .edit(client) }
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

extension Sex {
    var letter: String {
        switch self {
        case .male: "М"
        case .female: "Ж"
        case .unspecified: "–"
        }
    }
}
