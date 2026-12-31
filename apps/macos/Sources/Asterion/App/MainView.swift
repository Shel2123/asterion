import EngineBindings
import SwiftUI

struct MainView: View {
    @Bindable var model: AppModel
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        VStack(spacing: 0) {
            if !model.tabs.isEmpty {
                ChartTabs(model: model)
                Divider()
            }
            if let tab = model.active {
                if tab.isSet {
                    SetBar(model: model, tab: tab)
                    Divider()
                }
                DetailView(model: model, tab: tab)
            } else {
                ContentUnavailableView {
                    Label("Нет открытых карт", systemImage: "circle.hexagongrid")
                } actions: {
                    Button("Карта на сейчас") { model.openNow() }.buttonStyle(.borderedProminent)
                    Button("Создать карту…") { model.sheet = .newChart }
                    Button("Открыть базу данных") { openWindow(id: "database") }
                }
            }
        }
        .frame(minWidth: 1180, minHeight: 700)
        .navigationTitle(model.active?.tabTitle ?? "Asterion")
        .toolbar { toolbar }
        .overlay {
            if model.isBusy {
                ProgressView("Подождите…").padding().background(.regularMaterial, in: .rect(cornerRadius: 12))
            }
        }
        .sheet(item: $model.sheet) { sheet in
            switch sheet {
            case .newChart: EditorView(model: model, target: .newChart)
            case .edit(let tab): EditorView(model: model, target: .chart(tab))
            case .addition(let tab): EditorView(model: model, target: .addition(tab))
            case .newRecord: EditorView(model: model, target: .newRecord)
            case .editRecord(let client): EditorView(model: model, target: .record(client))
            case .export: ExportView(model: model)
            case .review(let id): ReviewView(model: model, first: id)
            case .aspects(let list): InfoSheet(title: "Список аспектов") { AspectsTable(aspects: list) }
            case .importNotes(let notes): InfoSheet(title: "Открыто из файла Sotis") { ImportNotes(notes: notes) }
            case .profileCharts(let request): ProfileCharts(model: model, request: request)
            case .takenProfiles(let taken, let styles):
                InfoSheet(title: "Профили и стили Sotis") { TakenProfiles(taken: taken, styles: styles) }
            case .design(let design): ProfileDesigner(model: model, design: design)
            case .details(let tab): InfoSheet(title: "Данные и расчёт") { DetailsForm(tab: tab) }
            }
        }
        .alert("Сохранить в новом формате?", isPresented: $model.oldFile.isPresent, presenting: model.oldFile) { old in
            Button("Сохранить") { model.saveSet(old.tab, to: old.file) }
            // After the alert is gone: another old file may need the same question.
            Button("Сохранить как…") { Task { model.saveSet(old.tab, asNew: true) } }
            Button("Отмена", role: .cancel) {}
        } message: { old in
            Text("Файл «\(old.file.lastPathComponent)» создан прежней версией Asterion. После сохранения она его больше не откроет.")
        }
        .confirmationDialog(
            "От этой карты зависят другие", isPresented: $model.removal.isPresent, presenting: model.removal
        ) { removal in
            Button("Убрать вместе с ними", role: .destructive) {
                model.finishRemoval(removal, keepingDependents: false)
            }
            if removal.canStay {
                Button("Оставить их самостоятельными") { model.finishRemoval(removal, keepingDependents: true) }
            }
            Button("Отмена", role: .cancel) {}
        } message: { removal in
            Text(model.names(removal))
        }
        .messages(of: model, in: .main) { model.sheet = .review(nil) }
    }

    @ToolbarContentBuilder private var toolbar: some ToolbarContent {
        ToolbarItemGroup(placement: .navigation) {
            Button("База данных", systemImage: "tablecells") { openWindow(id: "database") }
                .help("База данных, ⌘B")
            ProfileButton(model: model)
            StyleMenu(model: model)
            ObjectButton(model: model)
        }
        ToolbarItemGroup {
            TimeShiftControl(model: model).disabled(model.active?.hasClock != true)
            Button("Карта на сейчас", systemImage: "clock") { model.openNow() }
                .help("Карта на сейчас, ⇧⌘N")
            Button("Создать карту", systemImage: "plus") { model.sheet = .newChart }
                .help("Создать карту, ⌘N")
            Button("Изменить карту", systemImage: "pencil") { model.active.map { model.sheet = .edit($0) } }
                .help("Изменить карту, ⌘E")
                .disabled(model.active == nil)
            Button("Добавить карту в круг", systemImage: "plus.circle") {
                model.active.map { model.sheet = .addition($0) }
            }
            .help("Транзит, соляр, вторая карта…, ⇧⌘A")
            .disabled(model.active?.chart == nil)
            Button("Анализ хорара", systemImage: "scope") { openWindow(id: "horary") }
                .help("Анализ хорара, ⇧⌘H")
                .disabled(model.active?.chart == nil)
            Button("Записать в базу", systemImage: "square.and.arrow.down") {
                model.active.map(model.writeToDatabase)
            }
            .help("Записать в базу данных, ⌘S")
            .disabled(model.active?.canWrite != true)
        }
    }
}

struct InfoSheet<Content: View>: View {
    let title: String
    @ViewBuilder let content: Content
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(spacing: 0) {
            Text(title).font(.headline).padding()
            content
        }
        .frame(width: 520, height: 680)
        .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Закрыть") { dismiss() } } }
    }
}

extension Optional {
    /// For alerts: closing one clears the value.
    var isPresent: Bool {
        get { self != nil }
        set { if !newValue { self = nil } }
    }
}
