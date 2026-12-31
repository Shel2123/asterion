import EngineBindings
import SwiftUI

/// Everything about the chosen panel besides its place on the canvas.
struct PanelInspector: View {
    let model: AppModel
    let design: ProfileDesign
    let panel: ProfilePanel

    var body: some View {
        Section(panel.content.title) {
            content
            Picker("Место", selection: side) {
                Text("Свободно").tag(PanelSide.free)
                Text("Слева на всю высоту").tag(PanelSide.left)
                Text("Справа на всю высоту").tag(PanelSide.right)
                Text("Сверху на всю ширину").tag(PanelSide.top)
                Text("Снизу на всю ширину").tag(PanelSide.bottom)
                Text("Весь экран").tag(PanelSide.whole)
            }
            if design.profile.screens.count > 1 {
                Picker("Ведёт на экран", selection: leadsTo) {
                    Text("Никуда").tag(UInt32?.none)
                    ForEach(design.profile.screens.indices, id: \.self) { index in
                        if index != design.screen { Text(design.profile.screenTitle(index)).tag(UInt32?.some(UInt32(index))) }
                    }
                }
            }
            Button("Убрать панель", systemImage: "trash", role: .destructive) {
                model.perform { try design.removePanel() }
            }
        }
        if !design.profile.usesOpenCharts && model.engine.chartLimit(content: panel.content) > 0 {
            PanelChartChoice(model: model, design: design, panel: panel)
        }
    }

    @ViewBuilder private var content: some View {
        switch panel.content {
        case .wheel(let start, let equal, let shown, let active, let hasSwitches, let harmonic, let hidden, let without):
            Picker("Слева на круге", selection: Binding(get: { start }) { new in
                put(.wheel(
                    start: new, equalHouses: equal, shown: shown, active: active, hasSwitches: hasSwitches,
                    harmonic: harmonic, hidden: hidden, withoutAspects: without))
            }) {
                Text("Асцендент").tag(WheelStart.ascendant)
                Text("Асцендент активной карты").tag(WheelStart.activeAscendant)
                Text("Середина неба вверху").tag(WheelStart.midheaven)
                Text("0° Овна").tag(WheelStart.aries)
                Text("0° Тельца").tag(WheelStart.taurus)
            }
            Toggle("Равные дома", isOn: Binding(get: { equal }) { new in
                put(.wheel(
                    start: start, equalHouses: new, shown: shown, active: active, hasSwitches: hasSwitches,
                    harmonic: harmonic, hidden: hidden, withoutAspects: without))
            })
            Toggle("Кнопки, скрывающие карты", isOn: Binding(get: { hasSwitches }) { new in
                put(.wheel(
                    start: start, equalHouses: equal, shown: shown, active: active, hasSwitches: new,
                    harmonic: harmonic, hidden: hidden, withoutAspects: without))
            })
        case .aspects(let fromCusps, let toCusps, let from, let to):
            Picker("Столбцы", selection: Binding(get: { fromCusps }) {
                put(.aspects(fromCusps: $0, toCusps: toCusps, from: from, to: to))
            }) { sides }
            Picker("Строки", selection: Binding(get: { toCusps }) {
                put(.aspects(fromCusps: fromCusps, toCusps: $0, from: from, to: to))
            }) { sides }
        case .label(let text, let horizontal, let vertical, let owner):
            Toggle("Имя владельца компьютера", isOn: Binding(get: { owner }) {
                put(.label(text: text, horizontal: horizontal, vertical: vertical, owner: $0))
            })
            if !owner {
                TextField("Текст", text: Binding(get: { text }) {
                    put(.label(text: $0, horizontal: horizontal, vertical: vertical, owner: owner))
                })
            }
            Picker("По ширине", selection: Binding(get: { horizontal }) {
                put(.label(text: text, horizontal: $0, vertical: vertical, owner: owner))
            }) {
                Text("Слева").tag(Placement.start)
                Text("В середине").tag(Placement.center)
                Text("Справа").tag(Placement.end)
            }
            Picker("По высоте", selection: Binding(get: { vertical }) {
                put(.label(text: text, horizontal: horizontal, vertical: $0, owner: owner))
            }) {
                Text("Сверху").tag(Placement.start)
                Text("В середине").tag(Placement.center)
                Text("Снизу").tag(Placement.end)
            }
        default: EmptyView()
        }
    }

    @ViewBuilder private var sides: some View {
        Text("Планеты").tag(false)
        Text("Куспиды").tag(true)
    }

    private func put(_ content: PanelContent) { design.changePanel { $0.content = content } }

    private var side: Binding<PanelSide> {
        Binding(get: { panel.frame.side }) { side in design.changePanel { $0.frame.side = side } }
    }

    private var leadsTo: Binding<UInt32?> {
        Binding(get: { panel.leadsTo }) { screen in design.changePanel { $0.leadsTo = screen } }
    }
}

/// Which charts of the profile a panel shows, the main one first.
private struct PanelChartChoice: View {
    private enum Way: Hashable { case own, all, panel(UInt32) }

    let model: AppModel
    let design: ProfileDesign
    let panel: ProfilePanel

    var body: some View {
        Section("Карты панели") {
            Picker("Какие", selection: way) {
                Text("Выбранные").tag(Way.own)
                Text("Все карты профиля").tag(Way.all)
                ForEach(design.current.panels.filter { $0.id != panel.id }, id: \.id) {
                    Text("Как у панели «\($0.content.title)»").tag(Way.panel($0.id))
                }
            }
            if case .own(let slots) = panel.charts {
                ForEach(slots.indices, id: \.self) { index in row(slots, index) }
                if slots.count < Int(model.engine.chartLimit(content: panel.content)), let free = free(slots).first {
                    Button("Добавить карту", systemImage: "plus") { put(slots + [free]) }
                }
            }
        }
    }

    private func row(_ slots: [UInt32], _ index: Int) -> some View {
        HStack {
            Picker("\(index + 1)", selection: Binding(get: { slots[index] }) { new in
                var slots = slots
                slots[index] = new
                put(slots)
            }) {
                ForEach([slots[index]] + free(slots), id: \.self) { slot in
                    Text(model.slotTitle(Int(slot), of: design.profile)).tag(slot)
                }
            }
            Button("Не показывать", systemImage: "minus.circle") {
                var slots = slots
                slots.remove(at: index)
                put(slots)
            }
            .labelStyle(.iconOnly)
            .buttonStyle(.borderless)
        }
    }

    private func free(_ slots: [UInt32]) -> [UInt32] {
        design.profile.slots.indices.map(UInt32.init).filter { !slots.contains($0) }
    }

    private func put(_ slots: [UInt32]) { design.changePanel { $0.charts = .own(slots: slots) } }

    private var way: Binding<Way> {
        Binding {
            switch panel.charts {
            case .own: .own
            case .all: .all
            case .of(let id): .panel(id)
            }
        } set: { way in
            // The charts shown now are the start of a choice.
            let shown = model.engine.panelCharts(
                profile: design.profile, screen: UInt32(design.screen), panel: panel.id)
            design.changePanel {
                switch way {
                case .own: $0.charts = .own(slots: shown)
                case .all: $0.charts = .all
                case .panel(let id): $0.charts = .of(panel: id)
                }
            }
        }
    }
}
