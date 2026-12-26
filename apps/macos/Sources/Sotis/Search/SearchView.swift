import EngineBindings
import SwiftUI
import UniformTypeIdentifiers

/// "Поиск в базе данных по критериям": the request above, the results below.
struct SearchView: View {
    let model: AppModel
    @Bindable var search: SearchModel
    @State private var editing: ConditionDraft?
    @State private var selection: Int64?
    /// Sotis draws the chosen record at once when its list "карта" is on.
    @AppStorage("search opens charts") private var opensAtOnce = false
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        VSplitView {
            HStack(alignment: .top, spacing: 14) {
                conditions
                filters.frame(width: 230)
            }
            .padding(12)
            .frame(minHeight: 230, idealHeight: 270)
            results.frame(minHeight: 200)
        }
        .frame(minWidth: 760, minHeight: 540)
        .navigationTitle("Поиск по критериям")
        .sheet(item: $editing) { draft in
            ConditionEditor(draft: draft) { condition in
                if let index = draft.index, search.request.conditions.indices.contains(index) {
                    search.request.conditions[index] = condition
                } else {
                    search.request.conditions.append(condition)
                }
            }
        }
        .alert("Не получилось", isPresented: $search.errorText.isPresent) {
        } message: {
            Text(search.errorText ?? "")
        }
    }

    private var conditions: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text("Условия").font(.headline)
                Text("Должны выполняться все").foregroundStyle(.secondary)
                Spacer()
                Menu("Добавить") {
                    ForEach(ConditionDraft.Kind.allCases, id: \.self) { kind in
                        Button(kind.title) { editing = ConditionDraft(kind) }
                    }
                }
                .fixedSize()
                Button("Открыть запрос", systemImage: "folder", action: openRequest)
                    .labelStyle(.iconOnly).help("Открыть запрос")
                Button("Сохранить запрос", systemImage: "square.and.arrow.down", action: saveRequest)
                    .labelStyle(.iconOnly).help("Сохранить запрос")
                    .disabled(search.request.conditions.isEmpty)
            }
            List {
                ForEach(Array(search.request.conditions.enumerated()), id: \.offset) { index, condition in
                    HStack {
                        Text(condition.text).frame(maxWidth: .infinity, alignment: .leading)
                        Button("Изменить условие", systemImage: "pencil") {
                            editing = ConditionDraft(condition, index: index)
                        }
                        Button("Удалить условие", systemImage: "trash") {
                            search.request.conditions.remove(at: index)
                        }
                    }
                    .labelStyle(.iconOnly)
                    .buttonStyle(.borderless)
                }
            }
            .listStyle(.bordered)
            .overlay {
                if search.request.conditions.isEmpty {
                    Text("Добавьте условие, например «Планета в знаке».").foregroundStyle(.secondary)
                }
            }
        }
    }

    private var filters: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Где искать").font(.headline)
            ScrollView {
                VStack(alignment: .leading, spacing: 4) {
                    ForEach(model.collections, id: \.id) { item in
                        Toggle("\(item.name) (\(item.count))", isOn: takesPart(item.id))
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .frame(maxHeight: 90)
            Divider()
            HStack {
                Toggle("Женские", isOn: $search.request.female)
                Toggle("Мужские", isOn: $search.request.male)
            }
            Toggle("События и без пола", isOn: $search.request.events)
            TextField("Строка в комментарии", text: $search.request.comment, prompt: Text("Строка в комментарии"))
                .labelsHidden()
                .textFieldStyle(.roundedBorder)
            Spacer(minLength: 0)
            if let progress = search.progress {
                ProgressView(value: progress)
                Button("Остановить") { search.stop() }.keyboardShortcut(.cancelAction)
            } else {
                Button("Искать") { search.start(in: model.collections) }
                    .buttonStyle(.borderedProminent)
                    .keyboardShortcut(.defaultAction)
            }
        }
        .toggleStyle(.checkbox)
    }

    private var results: some View {
        VStack(spacing: 0) {
            List(selection: $selection) {
                ForEach(search.results, id: \.id) { client in
                    HStack {
                        Text(model.name(ofCollection: client.collectionId)).foregroundStyle(.secondary)
                        Text(client.name)
                        Spacer()
                        Text(client.local.map(TimeText.full) ?? "").monospacedDigit().foregroundStyle(.secondary)
                    }
                    .tag(client.id)
                }
            }
            .contextMenu(forSelectionType: Int64.self) { ids in
                if let id = ids.first {
                    Button("Открыть карту") { open(id) }
                    Button("Показать в базе данных") { showInDatabase(id) }
                }
            } primaryAction: { ids in
                ids.first.map(open)
            }
            .onChange(of: selection) { if opensAtOnce, let selection { model.open(selection) } }
            Divider()
            HStack {
                Text(search.summary?.text ?? "").foregroundStyle(.secondary).textSelection(.enabled)
                Spacer()
                Toggle("Строить карту по щелчку", isOn: $opensAtOnce).toggleStyle(.checkbox)
                Button("Показать в базе") { selection.map(showInDatabase) }.disabled(selection == nil)
                Button("Сохранить CSV…", action: saveTable).disabled(search.results.isEmpty)
            }
            .padding(10)
        }
    }

    private func takesPart(_ id: Int64) -> Binding<Bool> {
        Binding {
            !search.request.skipped.contains(id)
        } set: {
            if $0 { search.request.skipped.remove(id) } else { search.request.skipped.insert(id) }
        }
    }

    private func open(_ id: Int64) {
        model.open(id)
        openWindow(id: "main")
    }

    private func showInDatabase(_ id: Int64) {
        guard let client = model.everything.first(where: { $0.id == id }) else { return }
        model.search = ""
        model.collectionID = client.collectionId
        model.selection = id
        openWindow(id: "database")
    }

    private func openRequest() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.json]
        guard panel.runModal() == .OK, let file = panel.url else { return }
        do {
            search.request = try SearchModel.read(file)
        } catch {
            search.errorText = "Это не запрос, сохранённый в этой программе."
        }
    }

    private func saveRequest() {
        guard let file = FilePanel.save("Запрос", as: .json) else { return }
        do { try search.write(file) } catch { search.errorText = message(for: error) }
    }

    private func saveTable() {
        guard let file = FilePanel.save("Найденное", as: .commaSeparatedText) else { return }
        do {
            // The mark lets table editors recognise UTF-8.
            try ("\u{feff}" + search.csv()).write(to: file, atomically: true, encoding: .utf8)
        } catch {
            search.errorText = message(for: error)
        }
    }
}
