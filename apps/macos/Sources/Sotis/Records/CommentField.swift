import EngineBindings
import SwiftUI

/// The comment of the selected record. It is written when the field loses the focus.
struct CommentField: View {
    let model: AppModel
    let client: Client?
    @State private var text = ""
    @FocusState private var isFocused: Bool

    var body: some View {
        TextField("Комментарий", text: $text, prompt: Text("Комментарий"), axis: .vertical)
            .textFieldStyle(.plain)
            .labelsHidden()
            .lineLimit(4, reservesSpace: true)
            .focused($isFocused)
            .padding(10)
            // A record without a time keeps its comment, but only the editor can change it.
            .disabled(client.flatMap(ClientDraft.init) == nil)
            .onAppear { text = client?.comment ?? "" }
            .onChange(of: client?.comment) { text = client?.comment ?? "" }
            .onChange(of: isFocused) { if !isFocused { write() } }
            .onDisappear(perform: write)
    }

    private func write() {
        if let client { model.setComment(text, of: client) }
    }
}
