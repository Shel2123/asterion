import SwiftUI
import UniformTypeIdentifiers

struct AppCommands: Commands {
    let model: AppModel

    var body: some Commands {
        CommandGroup(replacing: .newItem) {
            Button("Новая карта…") { model.sheet = .newRecord }
                .keyboardShortcut("n")
            Divider()
            Button("Импорт базы Sotis…", action: importSotis)
                .keyboardShortcut("i")
            Button("Проверка времени…") { model.sheet = .review(nil) }
                .keyboardShortcut("r", modifiers: [.command, .shift])
            Divider()
            Button("Сохранить копию данных…", action: backup)
            Button("Восстановить из копии…", action: restore)
        }
    }

    private func importSotis() {
        let panel = NSOpenPanel()
        panel.message = "Выберите Sotis.db. Файл только читается и не изменяется."
        panel.prompt = "Импортировать"
        if panel.runModal() == .OK, let file = panel.url {
            Task { await model.importSotis(file) }
        }
    }

    private func backup() {
        let panel = NSSavePanel()
        panel.nameFieldStringValue =
            "Sotis \(Date.now.formatted(.iso8601.year().month().day())).sotisbackup"
        if panel.runModal() == .OK, let file = panel.url {
            Task { await model.backup(to: file) }
        }
    }

    private func restore() {
        let panel = NSOpenPanel()
        panel.message =
            "Все текущие данные заменятся данными из копии. Прежние данные будут сохранены отдельно."
        panel.prompt = "Восстановить"
        if panel.runModal() == .OK, let file = panel.url {
            Task { await model.restore(from: file) }
        }
    }
}
