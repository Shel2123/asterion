import EngineBindings
import SwiftUI

/// Which charts go into the slots of a profile, when the open ones are not enough.
struct ProfileCharts: View {
    let model: AppModel
    let request: AppModel.ProfileRequest
    @State private var choices: [SlotChoice] = []
    @State private var picking: Int?
    @Environment(\.dismiss) private var dismiss

    private var profile: Profile { request.profile.profile }

    var body: some View {
        Form {
            Section {
                ForEach(choices.indices, id: \.self) { index in row(index) }
            } header: {
                Text("Карты для профиля «\(profile.name)»")
            } footer: {
                if profile.slots.count > choices.count {
                    Text("Ещё карт программа построит сама: \(profile.slots.count - choices.count).")
                }
            }
        }
        .formStyle(.grouped)
        .frame(width: 520, height: min(180 + 60 * Double(choices.count), 560))
        .toolbar {
            ToolbarItem(placement: .cancellationAction) { Button("Отмена") { dismiss() } }
            ToolbarItem(placement: .confirmationAction) { Button("Показать", action: confirm).disabled(!isUnique) }
        }
        .onAppear {
            guard choices.isEmpty else { return }
            choices = model.fitting(profile, in: request.tab).map { $0.map(SlotChoice.member) ?? .now }
        }
    }

    /// One chart in two slots would be compared with itself.
    private var isUnique: Bool {
        let used = choices.filter { $0 != .now }
        return Set(used).count == used.count
    }

    private func row(_ index: Int) -> some View {
        let slot = Array(profile.chosenSlots)[index]
        let kind = slot.kind ?? model.engine.usualKind(group: slot.group)
        return LabeledContent("\(index + 1). \(kind.title)") {
            HStack {
                Picker("Карта", selection: $choices[index]) {
                    ForEach(members(for: slot)) { Text($0.listTitle).tag(SlotChoice.member($0.id)) }
                    if case .record(let id) = choices[index] { Text(name(id)).tag(choices[index]) }
                    Text("Новая, на сейчас").tag(SlotChoice.now)
                }
                .labelsHidden()
                if slot.group == .natal {
                    Button("Из базы…") { picking = index }
                        .popover(isPresented: Binding { picking == index } set: { if !$0 { picking = nil } }) {
                            RecordPicker(records: model.everything) { choices[index] = .record($0.id) }
                        }
                }
            }
        }
    }

    private func members(for slot: ProfileSlot) -> [SetMember] {
        request.tab.members.filter {
            !request.tab.profile.made.contains($0.id) && model.engine.chartGroup(kind: $0.kind) == slot.group
        }
    }

    private func name(_ id: Int64) -> String { model.everything.first { $0.id == id }?.name ?? "" }

    private func confirm() {
        dismiss()
        model.perform { try model.apply(request.profile, choices, in: request.tab) }
    }
}
