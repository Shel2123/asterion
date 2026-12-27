import EngineBindings
import SwiftUI

struct ConditionEditor: View {
    @State var draft: ConditionDraft
    let save: (Condition) -> Void
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(spacing: 0) {
            Text(draft.kind.title).font(.headline).padding(.top)
            Form {
                objectPicker(draft.kind == .aspect ? "Первый объект" : "Объект", $draft.object)
                switch draft.kind {
                case .sign:
                    choices(ZodiacDegree.names.enumerated().map { (UInt8($0), $1) }, $draft.signs)
                    Toggle("В этих знаках его нет", isOn: $draft.isAbsent)
                case .house:
                    choices((UInt8(1)...12).map { ($0, roman($0)) }, $draft.houses)
                    Toggle("В этих домах его нет", isOn: $draft.isAbsent)
                case .degree:
                    Picker("Знак", selection: $draft.sign) {
                        ForEach(UInt8(0)..<12, id: \.self) { Text(ZodiacDegree.names[Int($0)]).tag($0) }
                    }
                    Picker("Градус", selection: $draft.degree) {
                        ForEach(1...30, id: \.self) { Text("\($0)-й").tag($0) }
                    }
                case .motion:
                    Picker("Движение", selection: $draft.isRetrograde) {
                        Text("Ретроградное").tag(true)
                        Text("Директное").tag(false)
                    }
                case .aspect:
                    objectPicker("Второй объект", $draft.second)
                    TextField("Углы через пробел", text: $draft.angles)
                    Picker("Орбис", selection: $draft.orb) {
                        ForEach(1...12, id: \.self) { Text("\($0)°").tag($0) }
                    }
                    Toggle("Этих аспектов нет", isOn: $draft.isAbsent)
                }
            }
            .formStyle(.grouped)
        }
        .frame(width: 420, height: height)
        .toolbar {
            ToolbarItem(placement: .cancellationAction) { Button("Отмена") { dismiss() } }
            ToolbarItem(placement: .confirmationAction) {
                Button("Готово") {
                    if let condition = draft.condition { save(condition) }
                    dismiss()
                }
                .disabled(draft.condition == nil)
            }
        }
    }

    private var height: CGFloat {
        switch draft.kind {
        case .sign, .house: 380
        case .aspect: 380
        case .degree, .motion: 260
        }
    }

    private func objectPicker(_ title: String, _ selection: Binding<PairMember>) -> some View {
        Picker(title, selection: selection) {
            ForEach(draft.kind.objects, id: \.self) { Text($0.title).tag($0) }
        }
    }

    private func choices(_ items: [(UInt8, String)], _ selection: Binding<Set<UInt8>>) -> some View {
        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), alignment: .leading), count: 3), spacing: 8) {
            ForEach(items, id: \.0) { value, title in
                Toggle(title, isOn: Binding {
                    selection.wrappedValue.contains(value)
                } set: {
                    if $0 { selection.wrappedValue.insert(value) } else { selection.wrappedValue.remove(value) }
                })
                .toggleStyle(.checkbox)
            }
        }
    }
}
