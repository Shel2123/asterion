import EngineBindings
import SwiftUI

/// Which planets the tab shows, and separately which ones its aspect tables show.
struct ObjectChoice: View {
    let model: AppModel
    let tab: OpenChart
    @State private var name = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Grid(alignment: .leading, horizontalSpacing: 14, verticalSpacing: 3) {
                GridRow {
                    Text("Показывать").font(.headline)
                    if isSeparate { Text("В таблице аспектов").font(.caption).foregroundStyle(.secondary) }
                }
                ForEach(model.objects(of: tab), id: \.self) { body in
                    GridRow {
                        Toggle(isOn: isShown(body, inAspects: false)) {
                            HStack(spacing: 6) {
                                Glyph.planet(body, size: 15).frame(width: 18)
                                Text(body.title)
                            }
                        }
                        if isSeparate {
                            Toggle(body.title, isOn: isShown(body, inAspects: true)).labelsHidden()
                        }
                    }
                }
            }
            Toggle("Для таблицы аспектов свой выбор", isOn: separate)
            Button("Показать все") { model.hide(Hiding(rings: tab.hiding.rings), in: tab) }
                .disabled(!tab.hiding.hidesObjects)
            Divider()
            sets
        }
        .padding(14)
        .frame(width: 300)
    }

    @ViewBuilder private var sets: some View {
        Text("Наборы планет").font(.headline)
        ForEach(model.planetSets, id: \.name) { set in
            HStack {
                Button(set.name) { model.show(set, in: tab) }.buttonStyle(.link)
                Spacer()
                Button("Удалить набор «\(set.name)»", systemImage: "trash") { model.deletePlanetSet(set.name) }
                    .labelStyle(.iconOnly)
                    .buttonStyle(.borderless)
            }
        }
        HStack {
            TextField("Название набора", text: $name).onSubmit(save)
            Button("Запомнить", action: save)
                .disabled(name.trimmingCharacters(in: .whitespaces).isEmpty)
                .help("Запомнить планеты, которые сейчас показаны")
        }
    }

    private var isSeparate: Bool { tab.hiding.inAspects != nil }

    private var separate: Binding<Bool> {
        Binding(get: { isSeparate }) { isOn in
            var hiding = tab.hiding
            hiding.inAspects = isOn ? hiding.objects : nil
            model.hide(hiding, in: tab)
        }
    }

    private func isShown(_ body: Planet, inAspects: Bool) -> Binding<Bool> {
        Binding {
            let hidden = inAspects ? tab.hiding.inAspects ?? tab.hiding.objects : tab.hiding.objects
            return !hidden.contains(body)
        } set: { _ in
            model.toggle(body, inAspects: inAspects, in: tab)
        }
    }

    private func save() {
        model.savePlanetSet(name, from: tab)
        name = ""
    }
}

/// Opens the choice from the toolbar. The filled symbol tells that something is hidden.
struct ObjectButton: View {
    let model: AppModel
    @State private var isOpen = false

    var body: some View {
        let isHiding = model.active?.hiding.hidesObjects == true
        Button("Планеты", systemImage: isHiding ? "eye.slash.fill" : "eye") { isOpen = true }
            .help(isHiding ? "Часть планет скрыта. Выбрать планеты" : "Выбрать, какие планеты показывать")
            .disabled(model.active == nil)
            .popover(isPresented: $isOpen) {
                if let tab = model.active { ObjectChoice(model: model, tab: tab) }
            }
    }
}
