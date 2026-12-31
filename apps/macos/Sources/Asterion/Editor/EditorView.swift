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
    /// Nil where the form goes into the database, which knows no styles.
    @State private var edit: SettingsEdit?
    /// Only for a tab with several charts.
    @State private var link: ChartLink?
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        Group {
            if let form {
                TabView {
                    if let tab, let link = Binding($link) {
                        LinkFields(model: model, tab: tab, link: link, form: form, edit: $edit)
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
                    edit = try makeEdit()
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
                crossOrbs: edit?.shown.crossOrbs ?? model.engine.crossOrbs(kind: member.kind), clientID: member.client?.id)
        case .addition(let tab):
            let base = tab.members.first { $0.kind == .natal }?.id ?? tab.selectedID
            let orbs = edit?.shown.crossOrbs ?? model.engine.crossOrbs(kind: .transit)
            return ChartLink(kind: .transit, bases: [base], crossOrbs: orbs)
        default: return nil
        }
    }

    private func makeEdit() throws -> SettingsEdit? {
        switch target {
        case .newRecord, .record: return nil
        case .newChart: return try model.edit(new: model.draftOfNow(at: nil), kind: .natal)
        case .chart(let tab): return try model.edit(of: tab)
        case .addition(let tab):
            guard var draft = tab.draft else { return nil }
            (draft.name, draft.comment, draft.sex) = ("", "", .unspecified)
            draft.settings.orbs = model.engine.innerOrbs(kind: .transit)
            return try model.edit(new: draft, kind: .transit)
        }
    }

    private func makeForm() throws -> RecordForm {
        switch target {
        case .newChart, .newRecord:
            let form = try RecordForm(engine: model.engine, client: nil)
            if let edit { form.settings = edit.shown.draft.settings }
            return form
        case .chart(let tab):
            if let edit { return RecordForm(engine: model.engine, draft: edit.shown.draft) }
            return try RecordForm(engine: model.engine, client: tab.client)
        case .addition:
            // The present moment in the place of the open chart.
            guard let edit else { return try RecordForm(engine: model.engine, client: nil) }
            let form = RecordForm(engine: model.engine, draft: edit.shown.draft)
            form.setNow()
            return form
        case .record(let client): return try RecordForm(engine: model.engine, client: client)
        }
    }

    private func confirm() {
        guard let draft = form?.draft else { return }
        switch target {
        case .newRecord: guard model.save(draft, replacing: nil) else { return }
        case .record(let client): guard model.save(draft, replacing: client.id) else { return }
        case .newChart, .chart, .addition: guard model.perform({ try show(draft) }) else { return }
        }
        dismiss()
    }

    private func show(_ draft: ClientDraft) throws {
        let edited = try edit?.finish(draft, link, model.engine)
        let draft = edited?.chart.draft ?? draft
        guard let tab else { return model.openDraft(draft, own: edited?.own) }
        guard var link else { return model.change(tab, to: draft, own: edited?.own) }
        link.crossOrbs = edited?.chart.crossOrbs ?? link.crossOrbs
        model.put(link, draft, own: edited?.own, in: tab)
    }
}
