import EngineBindings
import SwiftUI

/// Switches between client databases.
struct CollectionPicker: View {
    @Bindable var model: AppModel
    @Binding var prompt: NamePrompt?

    var body: some View {
        HStack {
            Picker("База", selection: $model.collectionID) {
                ForEach(model.collections, id: \.id) { collection in
                    Text("\(collection.name) (\(collection.count))").tag(collection.id)
                }
            }
            .labelsHidden()
            Menu("Базы", systemImage: "ellipsis.circle") {
                Button("Новая база…") { prompt = .newCollection }
                Button("Переименовать базу…") { prompt = .renameCollection(current) }
            }
            .labelStyle(.iconOnly)
            .menuIndicator(.hidden)
            .fixedSize()
        }
        .padding(.horizontal)
        .padding(.bottom, 6)
    }

    private var current: String {
        model.collections.first { $0.id == model.collectionID }?.name ?? ""
    }
}
