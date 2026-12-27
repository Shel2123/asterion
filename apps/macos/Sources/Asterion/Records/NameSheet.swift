import SwiftUI

struct NameSheet: View {
    let prompt: NamePrompt
    let onSave: (String) -> Void
    @State private var name = ""
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        Form {
            TextField(prompt.title, text: $name, prompt: Text("Название"))
        }
        .padding()
        .frame(width: 380)
        .toolbar {
            ToolbarItem(placement: .cancellationAction) { Button("Отмена") { dismiss() } }
            ToolbarItem(placement: .confirmationAction) {
                Button("Сохранить", action: save)
                    .disabled(name.trimmingCharacters(in: .whitespaces).isEmpty)
            }
        }
        .onAppear { name = prompt.initial }
    }

    private func save() {
        onSave(name)
        dismiss()
    }
}
