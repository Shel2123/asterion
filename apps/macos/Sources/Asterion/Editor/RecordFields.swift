import EngineBindings
import SwiftUI

struct RecordFields: View {
    let engine: Engine
    @Bindable var form: RecordForm
    /// A chart of several others takes its time and place from them.
    var hasMoment = true

    var body: some View {
        Form {
            Section {
                TextField("Имя", text: $form.name)
                Picker("Пол", selection: $form.sex) {
                    ForEach(Sex.all, id: \.self) { Text($0.title) }
                }
            }
            if hasMoment { moment }
            Section("Комментарий") {
                TextField("Комментарий", text: $form.comment, axis: .vertical)
                    .labelsHidden()
                    .lineLimit(3...8)
            }
        }
        .formStyle(.grouped)
        .onChange(of: form.timeKey) { form.refresh() }
    }

    @ViewBuilder private var moment: some View {
            Section("Место") {
                CityField(engine: engine, form: form)
                TextField("Широта", text: $form.latitude, prompt: Text("55°45′08″ N"))
                TextField("Долгота", text: $form.longitude, prompt: Text("37°36′56″ E"))
                PlaceMap(
                    latitude: form.coordinates?.latitude ?? 50,
                    longitude: form.coordinates?.longitude ?? 30,
                    hasMark: form.coordinates != nil
                ) { form.setPlace(name: nil, latitude: $0, longitude: $1) }
                .frame(height: 170)
                .clipShape(.rect(cornerRadius: 8))
            }
            Section("Время") {
                TextField("Дата", text: $form.date, prompt: Text("25.12.2026"))
                TextField("Местное время", text: $form.time, prompt: Text("06:54:28"))
                Button("Сейчас") { form.setNow() }
                    .disabled(form.zone == nil)
                    .help("Дата и время в этом месте в данную минуту")
                Picker("Пояс", selection: $form.mode) {
                    ForEach(RecordForm.ZoneMode.allCases) { Text($0.title) }
                }
                if form.mode == .named {
                    Picker("Название", selection: $form.zoneName) {
                        ForEach(engine.zoneNames(), id: \.self) { Text($0) }
                    }
                }
                if form.mode == .fixed {
                    TextField("Смещение", text: $form.fixedOffset, prompt: Text("+03:00"))
                }
                ResolutionRow(form: form)
            }
    }
}
