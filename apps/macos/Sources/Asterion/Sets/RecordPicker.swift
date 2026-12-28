import EngineBindings
import SwiftUI

/// Finds a record of the database for a second natal chart.
struct RecordPicker: View {
    let records: [Client]
    let choose: (Client) -> Void
    @State private var text = ""
    @Environment(\.dismiss) private var dismiss

    /// Enough to look through; the rest is found by typing.
    private static let limit = 200

    var body: some View {
        VStack(spacing: 8) {
            TextField("Имя", text: $text, prompt: Text("Имя")).textFieldStyle(.roundedBorder)
            List(found, id: \.id) { client in
                Button {
                    choose(client)
                    dismiss()
                } label: {
                    VStack(alignment: .leading, spacing: 1) {
                        Text(client.name.isEmpty ? "Без имени" : client.name)
                        Text(client.local.map(TimeText.full) ?? "").font(.caption).foregroundStyle(.secondary)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .contentShape(.rect)
                }
                .buttonStyle(.plain)
            }
        }
        .padding(10)
        .frame(width: 320, height: 380)
    }

    private var found: [Client] {
        let usable = records.filter { !$0.isFolder && $0.timeStatus.allowsChart && ClientDraft($0) != nil }
        let named = text.isEmpty ? usable : usable.filter { $0.name.localizedStandardContains(text) }
        return Array(named.prefix(Self.limit))
    }
}
