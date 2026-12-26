import EngineBindings
import SwiftUI

struct EditorView: View {
    enum Target {
        case newChart
        case chart(OpenChart)
        case newRecord
        case record(Client)
    }

    let model: AppModel
    let target: Target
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
                Button(confirmTitle, action: confirm).disabled(form?.draft == nil)
            }
        }
        .onAppear {
            if form == nil { model.perform { form = try makeForm() } }
        }
    }

    private var confirmTitle: String {
        switch target {
        case .newChart, .chart: "Построить"
        case .newRecord, .record: "Записать в базу"
        }
    }

    private func makeForm() throws -> RecordForm {
        switch target {
        case .newChart, .newRecord: return try RecordForm(engine: model.engine, client: nil)
        case .chart(let tab):
            if let draft = tab.draft { return RecordForm(engine: model.engine, draft: draft) }
            return try RecordForm(engine: model.engine, client: tab.client)
        case .record(let client): return try RecordForm(engine: model.engine, client: client)
        }
    }

    private func confirm() {
        guard let draft = form?.draft else { return }
        switch target {
        case .newChart: model.openDraft(draft)
        case .chart(let tab): model.change(tab, to: draft)
        case .newRecord: guard model.save(draft, replacing: nil) else { return }
        case .record(let client): guard model.save(draft, replacing: client.id) else { return }
        }
        dismiss()
    }
}
