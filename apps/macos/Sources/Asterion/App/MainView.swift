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
        .navigationTitle(model.active?.title ?? "Asterion")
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
            case .newRecord: EditorView(model: model, target: .newRecord)
            case .editRecord(let client): EditorView(model: model, target: .record(client))
            case .export: ExportView(model: model)
            case .review(let id): ReviewView(model: model, first: id)
            case .aspects(let chart): InfoSheet(title: "Список аспектов") { AspectsTable(chart: chart) }
            case .details(let tab): InfoSheet(title: "Данные и расчёт") { DetailsForm(tab: tab) }
            }
        }
        .alert("Не получилось", isPresented: $model.errorText.isPresent) {
        } message: {
            Text(model.errorText ?? "")
        }
        .alert("Готово", isPresented: $model.notice.isPresent) {
            if model.reviewCount > 0 {
                Button("Проверить время") { model.sheet = .review(nil) }
            }
            Button("Закрыть", role: .cancel) {}
        } message: {
            Text(model.notice ?? "")
        }
    }

    @ToolbarContentBuilder private var toolbar: some ToolbarContent {
        ToolbarItemGroup(placement: .navigation) {
            Button("База данных", systemImage: "tablecells") { openWindow(id: "database") }
                .help("База данных, ⌘B")
        }
        ToolbarItemGroup {
            TimeShiftControl(model: model).disabled(model.active?.draft == nil)
            Button("Карта на сейчас", systemImage: "clock") { model.openNow() }
                .help("Карта на сейчас, ⇧⌘N")
            Button("Создать карту", systemImage: "plus") { model.sheet = .newChart }
                .help("Создать карту, ⌘N")
            Button("Изменить карту", systemImage: "pencil") { model.active.map { model.sheet = .edit($0) } }
                .help("Изменить карту, ⌘E")
                .disabled(model.active == nil)
            Button("Анализ хорара", systemImage: "scope") { openWindow(id: "horary") }
                .help("Анализ хорара, ⇧⌘H")
                .disabled(model.active?.chart == nil)
            Button("Записать в базу", systemImage: "square.and.arrow.down") {
                model.active.map(model.writeToDatabase)
            }
            .help("Записать в базу данных, ⌘S")
            .disabled(model.active?.isUnsaved != true)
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
