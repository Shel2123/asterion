import SwiftUI

@main
struct SotisApp: App {
    @State private var state = LaunchState()

    var body: some Scene {
        Window("Sotis", id: "main") {
            switch state.result {
            case .success(let model): MainView(model: model)
            case .failure(let error):
                ContentUnavailableView(
                    "Не удалось открыть базу", systemImage: "externaldrive.badge.xmark",
                    description: Text(message(for: error)))
            }
        }
        .defaultSize(width: 1280, height: 820)
        .commands {
            if case .success(let model) = state.result { AppCommands(model: model) }
        }

        SwiftUI.Settings {
            if case .success(let model) = state.result { PreferencesView(engine: model.engine) }
        }
    }
}

/// Opens the engine once, before the first window.
@MainActor
struct LaunchState {
    let result = Result { try AppModel.open() }
}
