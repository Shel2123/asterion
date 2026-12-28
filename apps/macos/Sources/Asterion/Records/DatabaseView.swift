import EngineBindings
import SwiftUI

/// "База данных": the list of databases, the table of records and the comment below it.
struct DatabaseView: View {
    @Bindable var model: AppModel
    @State private var prompt: NamePrompt?
    @State private var deleting: Client?
    @State private var deletingDatabase: Collection?
    @State private var editor: Editing?
    @AppStorage("database columns") private var columns = TableColumnCustomization<RecordNode>()
    @Environment(\.openWindow) private var openWindow

    private enum Editing: Identifiable {
        case new
        case edit(Client)
        case review(Int64?)
        case export
        var id: String {
            switch self {
            case .new: "new"
            case .edit(let client): "\(client.id)"
            case .review: "review"
            case .export: "export"
            }
        }
    }

    var body: some View {
        NavigationSplitView {
            List(selection: collection) {
                Section("Базы") {
                    ForEach(model.collections, id: \.id) { item in
                        Label(item.name, systemImage: "cylinder.split.1x2").badge(Int(item.count))
                            .contextMenu { databaseMenu(item) }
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
        .searchable(text: $model.search, isPresented: $model.isSearching, prompt: "Имя, дата, комментарий")
        .toolbar { toolbar }
        .sheet(item: $prompt) { prompt in
            NameSheet(prompt: prompt) { name in apply(prompt, name) }
        }
        .sheet(item: $editor) { editor in
            switch editor {
            case .new: EditorView(model: model, target: .newRecord)
            case .edit(let client): EditorView(model: model, target: .record(client))
            case .review(let id): ReviewView(model: model, first: id)
            case .export: ExportView(model: model)
            }
        }
        .messages(of: model, in: .database) { editor = .review(nil) }
        .confirmationDialog(
            "Удалить «\(deleting?.name ?? "")»?", isPresented: $deleting.isPresent, presenting: deleting
        ) { client in
            Button("Удалить", role: .destructive) { model.delete(client.id) }
        } message: { client in
            Text(client.isFolder ? "Карты из папки останутся и поднимутся на уровень выше." : "Отменить удаление нельзя.")
        }
        .confirmationDialog(
            "Удалить базу «\(deletingDatabase?.name ?? "")»?", isPresented: $deletingDatabase.isPresent,
            presenting: deletingDatabase
        ) { item in
            Button("Удалить базу и записи: \(item.count)", role: .destructive) { model.deleteCollection(item.id) }
        } message: { _ in
            Text("Все её записи и папки будут удалены. Отменить удаление нельзя.")
        }
    }

    @ViewBuilder
    private func databaseMenu(_ item: Collection) -> some View {
        Button("Переименовать…") {
            model.collectionID = item.id
            prompt = .renameCollection(item.name)
        }
        Button("Экспорт в .sdb…") {
            model.collectionID = item.id
            editor = .export
        }
        Divider()
        Button("Удалить базу…", role: .destructive) { deletingDatabase = item }
            .disabled(model.collections.count < 2)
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
        Table(model.nodes, children: \.children, selection: $model.selection, columnCustomization: $columns) {
            TableColumn("Имя / Событие") { (node: RecordNode) in NameCell(client: node.client) }
                .width(min: 160, ideal: 210)
                .customizationID("name")
                .disabledCustomizationBehavior(.visibility)
            TableColumn("Дата и время") { node in
                Text(node.client.local.map(TimeText.full) ?? "").monospacedDigit()
            }
            .width(min: 140, ideal: 150)
            .customizationID("date")
            TableColumn("GMT") { node in
                Text(node.client.offsetSeconds.map(TimeText.offset) ?? "").monospacedDigit()
            }
            .width(min: 50, ideal: 56)
            .customizationID("gmt")
            TableColumn("Место") { node in Text(node.client.place?.name ?? "") }
                .width(min: 90, ideal: 130)
            .customizationID("place")
            TableColumn("Шир.") { node in
                Text(node.client.place.map { Degrees.way($0.latitude) } ?? "").monospacedDigit()
            }
            .width(min: 50, ideal: 60)
            .customizationID("latitude")
            TableColumn("Долг.") { node in
                Text(node.client.place.map { Degrees.way($0.longitude) } ?? "").monospacedDigit()
            }
            .width(min: 50, ideal: 64)
            .customizationID("longitude")
            TableColumn("Пол") { node in Text(node.client.isFolder ? "" : node.client.sex.letter) }
                .width(min: 30, ideal: 36)
            .customizationID("sex")
            TableColumn("Комментарий") { node in Text(node.client.comment).lineLimit(1) }
                .width(min: 80, ideal: 160)
                .customizationID("comment")
                .defaultVisibility(.hidden)
            TableColumn("База") { node in Text(model.name(ofCollection: node.client.collectionId)) }
                .width(min: 80, ideal: 120)
                .customizationID("database")
                .defaultVisibility(.hidden)
        }
        .contextMenu(forSelectionType: Int64.self) { ids in
            if let client = client(ids) { menu(for: client) } else { levelMenu(nil) }
        } primaryAction: { ids in
            if let client = client(ids) { open(client) }
        }
        .onCommand(#selector(NSText.cut(_:)), perform: model.selected.map { client in { model.cut(client) } })
        .onCommand(#selector(NSText.copy(_:)), perform: model.selected.map { client in { model.copy(client) } })
        .onCommand(#selector(NSText.paste(_:)), perform: model.pasteAtSelection)
        .onDeleteCommand { deleting = model.selected }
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
            Menu("Колонки", systemImage: "rectangle.split.3x1") {
                ForEach(Self.columnTitles, id: \.id) { column in
                    Toggle(column.title, isOn: isVisible(column.id, byDefault: column.isShown))
                }
            }
            .help("Какие колонки показывать")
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

    private static let columnTitles: [(id: String, title: String, isShown: Bool)] = [
        ("date", "Дата и время", true), ("gmt", "GMT", true), ("place", "Место", true),
        ("latitude", "Широта", true), ("longitude", "Долгота", true), ("sex", "Пол", true),
        ("comment", "Комментарий", false), ("database", "База", false),
    ]

    private func isVisible(_ id: String, byDefault: Bool) -> Binding<Bool> {
        Binding {
            switch columns[visibility: id] {
            case .visible: true
            case .hidden: false
            default: byDefault
            }
        } set: {
            columns[visibility: id] = $0 ? .visible : .hidden
        }
    }

    private func client(_ ids: Set<Int64>) -> Client? { model.everything.first { ids.contains($0.id) } }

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
        Divider()
        Button("Вырезать") { model.cut(client) }
        Button("Копировать") { model.copy(client) }
        if RecordClipboard.read(model.pasteboard) != nil && model.search.isEmpty {
            Button("Вставить рядом") { model.paste(into: client.parentId) }
            Button("Вставить внутрь") { model.paste(into: client.id) }
        }
        Menu("Переместить") {
            ForEach(model.collections, id: \.id) { item in
                Menu(item.name) {
                    Button("На верхний уровень") { model.move(client.id, to: item.id, parent: nil) }
                    Divider()
                    ForEach(folders(in: item.id, except: client), id: \.id) { folder in
                        Button(folder.name) { model.move(client.id, to: item.id, parent: folder.id) }
                    }
                }
            }
        }
        if client.isFolder {
            Button("Вынести как базу") { model.makeDatabase(of: client) }
            Button("Сохранить раздел в .sdb…") {
                guard let file = FilePanel.save(client.name, as: .sdb) else { return }
                Task { await model.exportFolder(client.id, to: file) }
            }
        }
        Divider()
        levelMenu(client)
        Divider()
        Button("Удалить…", role: .destructive) { deleting = client }
    }

    private func folders(in collection: Int64, except client: Client) -> [Client] {
        model.everything.filter { $0.isFolder && $0.collectionId == collection && $0.id != client.id }
    }

    /// What concerns a whole level: its order, and pasting into an empty place.
    @ViewBuilder
    private func levelMenu(_ client: Client?) -> some View {
        if client == nil && RecordClipboard.read(model.pasteboard) != nil {
            Button("Вставить") { model.paste(into: nil) }
        }
        Picker("Сортировать этот уровень", selection: Binding {
            model.levelGoesByDate(client)
        } set: {
            model.sortLevel(of: client, byDate: $0)
        }) {
            Text("По имени").tag(false)
            Text("По дате").tag(true)
        }
        .pickerStyle(.menu)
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
