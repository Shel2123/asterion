import EngineBindings
import SwiftUI

/// Answers about time after an import. Nothing is confirmed without a click here.
struct ReviewView: View {
    let model: AppModel
    let first: Int64?
    @State private var records: [Client] = []
    @State private var selection: Int64?
    @Environment(\.dismiss) private var dismiss

    private static let order: [TimeStatus] = [.offsetLost, .conflict, .needsReview, .unverified]

    var body: some View {
        HSplitView {
            List(selection: $selection) {
                ForEach(Self.order, id: \.self) { status in
                    section(status.title, records.filter { $0.timeStatus == status })
                }
                section("Изменилось в источнике", records.filter { !$0.timeStatus.needsAnswer })
            }
            .frame(minWidth: 240, idealWidth: 270, maxWidth: 340)

            Group {
                if let client = records.first(where: { $0.id == selection }) {
                    ReviewDetail(model: model, client: client, onAnswer: reload)
                        .id(client)
                } else {
                    ContentUnavailableView(
                        records.isEmpty ? "Всё проверено" : "Выберите запись", systemImage: "checkmark.circle")
                }
            }
            .frame(minWidth: 480, maxWidth: .infinity, maxHeight: .infinity)
        }
        .frame(width: 860, height: 600)
        .toolbar {
            ToolbarItem(placement: .confirmationAction) { Button("Закрыть") { dismiss() } }
        }
        .onAppear {
            reload()
            selection = first ?? records.first?.id
        }
    }

    @ViewBuilder
    private func section(_ title: String, _ list: [Client]) -> some View {
        if !list.isEmpty {
            Section("\(title): \(list.count)") {
                ForEach(list, id: \.id) { Text($0.name.isEmpty ? "Без имени" : $0.name) }
            }
        }
    }

    private func reload() {
        model.perform {
            try model.reload()
            records = try model.reviewRecords()
        }
        if !records.contains(where: { $0.id == selection }) { selection = records.first?.id }
    }
}
