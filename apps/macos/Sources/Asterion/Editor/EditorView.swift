import EngineBindings
import SwiftUI

struct EditorView: View {
    enum Target {
        case newChart
        case chart(OpenChart)
        /// One more chart on the wheel of a tab.
        case addition(OpenChart)
        case newRecord
        case record(Client)
    }

    let model: AppModel
    let target: Target
    @State private var form: RecordForm?
    /// Only for a tab with several charts.
    @State private var link: ChartLink?
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        Group {
            if let form {
                TabView {
                    if let tab, let link = Binding($link) {
                        LinkFields(model: model, tab: tab, link: link, form: form)
                            .tabItem { Text("Тип и связи") }
                    }
                    RecordFields(engine: model.engine, form: form, hasMoment: link?.kind.isMean != true)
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
                Button(confirmTitle, action: confirm).disabled(form?.draft == nil || link?.isComplete == false)
            }
        }
        .onAppear {
            if form == nil {
                model.perform {
                    form = try makeForm()
                    link = makeLink()
                }
            }
        }
    }

    private var confirmTitle: String {
        switch target {
        case .newChart, .chart: "Построить"
        case .addition: "Добавить"
        case .newRecord, .record: "Записать в базу"
        }
    }

    private var tab: OpenChart? {
        switch target {
        case .chart(let tab), .addition(let tab): tab
        case .newChart, .newRecord, .record: nil
        }
    }

    private func makeLink() -> ChartLink? {
        switch target {
        case .chart(let tab) where tab.isSet:
            let member = tab.selected
            return ChartLink(
                id: member.id, kind: member.kind, bases: member.bases, converse: member.converse,
                crossOrbs: member.crossOrbs ?? model.engine.crossOrbs(kind: member.kind), clientID: member.client?.id)
        case .addition(let tab):
            let base = tab.members.first { $0.kind == .natal }?.id ?? tab.selectedID
            return ChartLink(kind: .transit, bases: [base], crossOrbs: model.engine.crossOrbs(kind: .transit))
        default: return nil
        }
    }

    private func makeForm() throws -> RecordForm {
        switch target {
        case .newChart, .newRecord: return try RecordForm(engine: model.engine, client: nil)
        case .chart(let tab):
            if let draft = tab.draft { return RecordForm(engine: model.engine, draft: draft) }
            return try RecordForm(engine: model.engine, client: tab.client)
        case .addition(let tab):
            // The present moment in the place of the open chart.
            guard var draft = tab.draft else { return try RecordForm(engine: model.engine, client: nil) }
            (draft.name, draft.comment, draft.sex) = ("", "", .unspecified)
            draft.settings.orbs = model.engine.innerOrbs(kind: .transit)
            let form = RecordForm(engine: model.engine, draft: draft)
            form.setNow()
            return form
        case .record(let client): return try RecordForm(engine: model.engine, client: client)
        }
    }

    private func confirm() {
        guard let draft = form?.draft else { return }
        switch target {
        case .newChart: model.openDraft(draft)
        case .chart(let tab), .addition(let tab):
            if let link { model.put(link, draft, in: tab) } else { model.change(tab, to: draft) }
        case .newRecord: guard model.save(draft, replacing: nil) else { return }
        case .record(let client): guard model.save(draft, replacing: client.id) else { return }
        }
        dismiss()
    }
}
