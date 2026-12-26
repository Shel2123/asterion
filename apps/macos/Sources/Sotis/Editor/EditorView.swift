import EngineBindings
import SwiftUI

struct EditorView: View {
    let model: AppModel
    let client: Client?
    @State private var form: RecordForm?
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        Group {
            if let form {
                TabView {
                    RecordFields(engine: model.engine, form: form)
                        .tabItem { Text("Данные") }
                    CalculationForm(settings: Bindable(form).settings)
                        .tabItem { Text("Расчёт") }
                }
                .padding()
            } else {
                ProgressView()
            }
        }
        .frame(width: 640, height: 700)
        .toolbar {
            ToolbarItem(placement: .cancellationAction) { Button("Отмена") { dismiss() } }
            ToolbarItem(placement: .confirmationAction) {
                Button(client == nil ? "Построить" : "Сохранить", action: save)
                    .disabled(form?.draft == nil)
            }
        }
        .onAppear {
            if form == nil {
                model.perform { form = try RecordForm(engine: model.engine, client: client) }
            }
        }
    }

    private func save() {
        guard let draft = form?.draft else { return }
        if model.save(draft, replacing: client?.id) { dismiss() }
    }
}
