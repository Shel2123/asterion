import AppKit
import EngineBindings
import SwiftUI

/// What came over from the folder of Sotis, profile by profile.
struct TakenProfiles: View {
    let taken: [TakenProfile]
    var styles: [TakenStyle] = []

    var body: some View {
        Form {
            section(.full)
            section(.limited)
            section(.none)
            if !styles.isEmpty {
                Section("Стили: \(styles.count)") {
                    ForEach(styles, id: \.name) { style in
                        VStack(alignment: .leading, spacing: 2) {
                            Text(style.name)
                            if !style.reasons.isEmpty {
                                Text(style.reasons).font(.caption).foregroundStyle(.secondary)
                            }
                        }
                    }
                }
            }
            Section {
                Text("Файлы Sotis только прочитаны и не изменены.").foregroundStyle(.secondary)
            }
        }
        .formStyle(.grouped)
        .textSelection(.enabled)
    }

    @ViewBuilder private func section(_ level: TakenProfile.Level) -> some View {
        let found = taken.filter { $0.level == level }
        if !found.isEmpty {
            Section("\(level.title): \(found.count)") {
                ForEach(found, id: \.name) { profile in
                    VStack(alignment: .leading, spacing: 2) {
                        Text(profile.name)
                        if !profile.reasons.isEmpty {
                            Text(profile.reasons).font(.caption).foregroundStyle(.secondary)
                        }
                    }
                }
            }
        }
    }
}

extension TakenProfile {
    enum Level {
        case full, limited, none

        var title: String {
            switch self {
            case .full: "Работают полностью"
            case .limited: "С ограничениями"
            case .none: "Пока не работают"
            }
        }
    }

    var level: Level { isDamaged || isEmpty ? .none : notes.isEmpty ? .full : .limited }

    var reasons: String {
        if isDamaged { return "файл не читается" }
        var seen = Set<String>()
        return notes.map(\.text).filter { seen.insert($0).inserted }.joined(separator: "; ")
    }
}

extension ProfileNote {
    var text: String {
        switch self {
        case .unknownSetting(let section, let key): "неизвестная настройка \(section)/\(key)"
        case .badValue(let section, let key): "непонятное значение \(section)/\(key)"
        case .unsupportedPanel(_, let name): "нет панели «\(PanelContent.title(ofSotis: name))»"
        case .unknownKind(_, let title): "нет типа карты «\(title)», взят обычный"
        case .unknownObject(let code): "нет объекта \(code)"
        case .noChart(let screen, _): "на экране \(screen) не указана карта"
        }
    }
}

extension AppModel {
    func takeProfiles() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.message = "Выберите папку программы Sotis. Она только читается и не изменяется."
        panel.prompt = "Взять"
        if panel.runModal() == .OK, let folder = panel.url { takeProfiles(from: folder) }
    }
}
