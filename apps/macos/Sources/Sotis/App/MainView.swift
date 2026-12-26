import EngineBindings
import SwiftUI

struct MainView: View {
    @Bindable var model: AppModel

    var body: some View {
        NavigationSplitView {
            SidebarView(model: model)
                .navigationSplitViewColumnWidth(min: 230, ideal: 270, max: 380)
        } detail: {
            DetailView(model: model)
        }
        .frame(minWidth: 1150, minHeight: 640)
        .overlay {
            if model.isBusy {
                ProgressView("Подождите…").padding().background(.regularMaterial, in: .rect(cornerRadius: 12))
            }
        }
        .sheet(item: $model.sheet) { sheet in
            switch sheet {
            case .newRecord: EditorView(model: model, client: nil)
            case .edit(let client): EditorView(model: model, client: client)
            case .review(let id): ReviewView(model: model, first: id)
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
}

extension Optional {
    /// For alerts: closing one clears the value.
    fileprivate var isPresent: Bool {
        get { self != nil }
        set { if !newValue { self = nil } }
    }
}
