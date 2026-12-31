import SwiftUI

@main
struct AsterionApp: App {
    @State private var state = LaunchState()

    var body: some Scene {
        Window("Asterion", id: "main") {
            switch state.result {
            case .success(let model): MainView(model: model)
            case .failure(let error):
                ContentUnavailableView(
                    "Не удалось открыть базу", systemImage: "externaldrive.badge.xmark",
                    description: Text(message(for: error)))
            }
        }
        .defaultSize(width: 1440, height: 860)
        .commands {
            if case .success(let model) = state.result { AppCommands(model: model) }
        }

        Window("База данных", id: "database") {
            if case .success(let model) = state.result { DatabaseView(model: model) }
        }
        .defaultSize(width: 1040, height: 640)

        Window("Анализ хорара", id: "horary") {
            if case .success(let model) = state.result { HoraryView(model: model) }
        }
        .defaultSize(width: 620, height: 640)

        Window("Поиск по критериям", id: "search") {
            if case .success(let model) = state.result { SearchView(model: model, search: model.criteria) }
        }
        .defaultSize(width: 860, height: 640)

        SwiftUI.Settings {
            if case .success(let model) = state.result { TabView {
                    PreferencesView(engine: model.engine).tabItem { Label("Расчёт", systemImage: "function") }
                    HintPreferences().tabItem { Label("Мышь", systemImage: "cursorarrow.rays") }
                }
            }
        }
    }
}

/// Opens the engine once, before the first window.
@MainActor
struct LaunchState {
    let result = Result { try AppModel.open() }
}
