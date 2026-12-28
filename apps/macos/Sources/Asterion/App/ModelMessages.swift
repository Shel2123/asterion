import SwiftUI

/// Windows that show the messages of the model.
enum MessageWindow {
    case main
    case database
}

/// Shows errors and results in the window where the user works, never in one hidden behind it.
struct ModelMessages: ViewModifier {
    @Bindable var model: AppModel
    let window: MessageWindow
    let review: () -> Void
    @Environment(\.controlActiveState) private var activity

    func body(content: Content) -> some View {
        content
            .onChange(of: activity, initial: true) { if activity == .key { model.messageWindow = window } }
            .onDisappear { if model.messageWindow == window { model.messageWindow = .main } }
            .alert("Не получилось", isPresented: isShown(\.errorText), presenting: model.errorText) { _ in
            } message: {
                Text($0)
            }
            .alert("Готово", isPresented: isShown(\.notice), presenting: model.notice) { _ in
                if model.reviewCount > 0 {
                    Button("Проверить время", action: review)
                }
                Button("Закрыть", role: .cancel) {}
            } message: {
                Text($0)
            }
    }

    private func isShown(_ text: ReferenceWritableKeyPath<AppModel, String?>) -> Binding<Bool> {
        Binding {
            model.isShown(text, in: window)
        } set: {
            if !$0 && model.messageWindow == window { model[keyPath: text] = nil }
        }
    }
}

extension AppModel {
    func isShown(_ text: KeyPath<AppModel, String?>, in window: MessageWindow) -> Bool {
        messageWindow == window && self[keyPath: text] != nil
    }
}

extension View {
    func messages(of model: AppModel, in window: MessageWindow, review: @escaping () -> Void) -> some View {
        modifier(ModelMessages(model: model, window: window, review: review))
    }
}
