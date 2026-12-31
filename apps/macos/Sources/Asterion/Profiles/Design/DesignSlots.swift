import EngineBindings
import SwiftUI

/// The charts a profile asks for, and those it calculates from them.
struct DesignSlots: View {
    let model: AppModel
    let design: ProfileDesign

    var body: some View {
        Section {
            Toggle("Показывать открытые карты", isOn: Binding(get: { design.profile.usesOpenCharts }) { new in
                design.change { $0.usesOpenCharts = new }
            })
            .help("Профиль подходит к любым картам и не спрашивает, какие нужны")
            if !design.profile.usesOpenCharts {
                ForEach(design.profile.slots.indices, id: \.self) { row($0) }
                kinds("Добавить карту") { add($0, made: nil) }
                kinds("Добавить расчётную карту") { add($0, made: madeFrom($0)) }
                    .help("Программа построит её сама из других карт профиля")
            }
        } header: {
            Text("Карты профиля")
        }
    }

    private func kinds(_ title: String, _ choose: @escaping (ChartKind) -> Void) -> some View {
        Menu(title) {
            ForEach(KindChoice.groups, id: \.title) { group in
                Menu(group.title) {
                    ForEach(group.choices, id: \.kind) { choice in Button(choice.title) { choose(choice.kind) } }
                    if group.choices.contains(where: { $0.kind == .return(planet: .sun, skip: 0) }) {
                        Button("Лунар") { choose(.return(planet: .moon, skip: 0)) }
                    }
                }
            }
        }
    }

    @ViewBuilder private func row(_ index: Int) -> some View {
        let slot = design.profile.slots[index]
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                Text(model.slotTitle(index, of: design.profile))
                Spacer()
                Button("Убрать карту", systemImage: "minus.circle") {
                    model.perform { try design.apply(.removeSlot(slot: UInt32(index))) }
                }
                .labelStyle(.iconOnly)
                .buttonStyle(.borderless)
                .disabled(design.profile.slots.count == 1)
            }
            switch slot.madeFrom {
            case .source(let base, let source, let skip):
                picker("Опорная", base, before: index) { .source(base: $0, source: source, skip: skip) }
                picker("Дата и место", source, before: index) { .source(base: base, source: $0, skip: skip) }
            case .members(let slots):
                Menu("Из карт: \(slots.map { String($0 + 1) }.joined(separator: ", "))") {
                    ForEach(0..<index, id: \.self) { place in member(UInt32(place), slots, of: index) }
                }
            case nil: EmptyView()
            }
        }
    }

    private func picker(
        _ title: String, _ value: UInt32, before index: Int, _ made: @escaping (UInt32) -> MadeFrom
    ) -> some View {
        Picker(title, selection: Binding(get: { value }) { put(made($0), in: index) }) {
            ForEach(0..<index, id: \.self) { Text(model.slotTitle($0, of: design.profile)).tag(UInt32($0)) }
        }
        .font(.caption)
    }

    private func member(_ slot: UInt32, _ slots: [UInt32], of index: Int) -> some View {
        Toggle(model.slotTitle(Int(slot), of: design.profile), isOn: Binding(get: { slots.contains(slot) }) { isOn in
            let new = isOn ? (slots + [slot]).sorted() : slots.filter { $0 != slot }
            put(.members(slots: new), in: index)
        })
        // A mean needs two charts.
        .disabled(slots.count <= 2 && slots.contains(slot))
    }

    private func put(_ made: MadeFrom, in index: Int) { design.change { $0.slots[index].madeFrom = made } }

    private func madeFrom(_ kind: ChartKind) -> MadeFrom {
        if kind.isMean { return .members(slots: Array(0..<UInt32(min(2, design.profile.slots.count)))) }
        return .source(base: 0, source: UInt32(min(1, design.profile.slots.count - 1)), skip: 0)
    }

    private func add(_ kind: ChartKind, made: MadeFrom?) {
        let slot = ProfileSlot(
            group: model.engine.chartGroup(kind: kind), kind: kind, madeFrom: made, objects: .none)
        if case .members(let slots) = made, slots.count < 2 {
            model.errorText = "Для средней карты нужны хотя бы две карты профиля. Сначала добавьте вторую."
            return
        }
        model.perform { try design.apply(.addSlot(slot: slot)) }
    }
}

extension AppModel {
    /// "2. Соляр": charts of one kind differ only by the number.
    func slotTitle(_ index: Int, of profile: Profile) -> String {
        guard profile.slots.indices.contains(index) else { return "\(index + 1)" }
        let slot = profile.slots[index]
        return "\(index + 1). \((slot.kind ?? engine.usualKind(group: slot.group)).title)"
    }
}
