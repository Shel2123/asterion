import EngineBindings
import SwiftUI
import UniformTypeIdentifiers

/// The menus keep the names and the order of Sotis; the keys are the same with ⌘ for Ctrl.
struct AppCommands: Commands {
    @Bindable var model: AppModel
    @Environment(\.openWindow) private var openWindow
    @AppStorage(WheelView.equalHousesKey) private var equalHouses = true

    var body: some Commands {
        CommandGroup(replacing: .newItem) {
            Button("Создать карту…") { model.sheet = .newChart }
                .keyboardShortcut("n")
            Button("Карта на сейчас") { model.openNow() }
                .keyboardShortcut("n", modifiers: [.command, .shift])
            Button("База данных") { openWindow(id: "database") }
                .keyboardShortcut("b")
            Button("Поиск по критериям…") { openWindow(id: "search") }
                .keyboardShortcut("f", modifiers: [.command, .shift])
            Button("Изменить карту…") { model.active.map { model.sheet = .edit($0) } }
                .keyboardShortcut("e")
                .disabled(model.active == nil)
            Button("Добавить карту в круг…") { model.active.map { model.sheet = .addition($0) } }
                .keyboardShortcut("a", modifiers: [.command, .shift])
                .disabled(model.active?.chart == nil)
            Button("Открыть набор карт…", action: openSet)
                .keyboardShortcut("o")
            Divider()
            Button("Закрыть карту") { model.active.map(model.close) }
                .keyboardShortcut("w", modifiers: [.command, .shift])
                .disabled(model.active == nil)
            Button("Закрыть все карты") { model.closeAll() }
                .disabled(model.tabs.isEmpty)
        }
        CommandGroup(replacing: .saveItem) {
            Button("Записать в базу данных") { model.active.map(model.writeToDatabase) }
                .keyboardShortcut("s")
                .disabled(model.active?.canWrite != true)
            Button("Сохранить набор карт…") { model.active.map { model.saveSet($0) } }
                .keyboardShortcut("s", modifiers: [.command, .shift])
                .disabled(model.active?.draft == nil)
            Button("Сохранить набор как…") { model.active.map { model.saveSet($0, asNew: true) } }
                .disabled(model.active?.draft == nil)
        }
        CommandGroup(replacing: .importExport) {
            Button("Импорт базы Sotis…", action: importSotis)
                .keyboardShortcut("i")
            Button("Взять профили и стили из Sotis…") { model.takeProfiles() }
            Button("Экспорт в .sdb…") { model.sheet = .export }
            Button("Проверка времени…") { model.sheet = .review(nil) }
                .keyboardShortcut("r", modifiers: [.command, .shift])
            Divider()
            Button("Сохранить копию данных…", action: backup)
            Button("Восстановить из копии…", action: restore)
        }
        CommandGroup(replacing: .printItem) {
            Button("Печать…") { model.printChart() }
                .keyboardShortcut("p")
                .disabled(model.active?.chart == nil)
            Button("Сохранить PDF…") { model.savePDF() }
                .disabled(model.active?.chart == nil)
            Button("Сохранить рисунок…") { model.savePicture() }
                .disabled(model.active?.chart == nil)
            Button("Копировать рисунок") { model.copyPicture() }
                .disabled(model.active?.chart == nil)
        }
        CommandGroup(after: .pasteboard) {
            Divider()
            Button("Найти в базе данных", action: find)
                .keyboardShortcut("f")
        }
        CommandGroup(before: .toolbar) {
            Toggle("Равные дома на круге", isOn: $equalHouses)
            Menu("Профиль экрана") {
                ForEach(model.profiles, id: \.saved) { item in
                    Button(item.profile.name) { model.active.map { model.choose(item, in: $0) } }
                }
            }
            .disabled(model.active == nil)
            Button("Изменить профиль…") { model.active.map { model.design($0.profile) } }
                .keyboardShortcut("d")
                .disabled(model.active == nil)
            Button("Новый профиль…") { model.designNew() }
            Menu("Стиль") { StyleChoice(model: model) }
            Divider()
        }
        CommandMenu("Инструменты") {
            Button("Сдвинуть время вперёд") { model.shift(1) }
                .keyboardShortcut(.rightArrow, modifiers: [.command, .option])
                .disabled(model.active?.hasClock != true)
            Button("Сдвинуть время назад") { model.shift(-1) }
                .keyboardShortcut(.leftArrow, modifiers: [.command, .option])
                .disabled(model.active?.hasClock != true)
            Picker("Шаг", selection: $model.shiftUnit) {
                ForEach(TimeUnit.all, id: \.self) { Text($0.title) }
            }
        }
        CommandMenu("Анализ") {
            Button("Анализ хорара") { openWindow(id: "horary") }
                .keyboardShortcut("h", modifiers: [.command, .shift])
                .disabled(model.active?.chart == nil)
            Button("Список аспектов") { model.active.map { model.sheet = .aspects($0.pairAspects) } }
                .disabled(model.active?.chart == nil)
            Button("Данные и расчёт карты") { model.active.map { model.sheet = .details($0) } }
                .disabled(model.active?.chart == nil)
        }
    }

    private func openSet() {
        FilePanel.open([.chartSet, .sotisCharts]).map(model.openFile)
    }

    private func find() {
        openWindow(id: "database")
        // A field that has lost the focus gets it back only after a change.
        model.isSearching = false
        Task { model.isSearching = true }
    }

    private func importSotis() {
        let panel = NSOpenPanel()
        panel.message = "Выберите Sotis.db или файл .sdb. Файл только читается и не изменяется."
        panel.prompt = "Импортировать"
        if panel.runModal() == .OK, let file = panel.url {
            Task { await model.importSotis(file) }
        }
    }

    private func backup() {
        let panel = NSSavePanel()
        panel.nameFieldStringValue =
            "Asterion \(Date.now.formatted(.iso8601.year().month().day())).asterionbackup"
        if panel.runModal() == .OK, let file = panel.url {
            Task { await model.backup(to: file) }
        }
    }

    private func restore() {
        let panel = NSOpenPanel()
        panel.message =
            "Все текущие данные заменятся данными из копии, открытые карты закроются. Прежние данные будут сохранены отдельно."
        panel.prompt = "Восстановить"
        if panel.runModal() == .OK, let file = panel.url {
            Task { await model.restore(from: file) }
        }
    }
}
