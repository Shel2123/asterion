import EngineBindings
import SwiftUI

struct ChartHeader: View {
    let model: AppModel
    let client: Client
    let chart: Chart

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(client.name.isEmpty ? "Без имени" : client.name).font(.title2.bold())
            if let local = client.local, let offset = client.offsetSeconds {
                Text("\(TimeText.full(local)) (\(TimeText.offset(offset))\(zone)), \(client.place?.name ?? "")")
                    .foregroundStyle(.secondary)
            }
            if client.timeStatus == .unverified {
                HStack {
                    Label("Время не сверено", systemImage: "clock.badge.questionmark")
                        .foregroundStyle(Palette.hard)
                    Button("Проверить…") { model.sheet = .review(client.id) }.buttonStyle(.link)
                }
            }
            if client.pending > 0 {
                HStack {
                    Label("В источнике есть другая версия", systemImage: "arrow.triangle.branch")
                    Button("Сравнить…") { model.sheet = .review(client.id) }.buttonStyle(.link)
                }
            }
            if let note = chart.houses.fallbackNote {
                Label(note, systemImage: "exclamationmark.triangle").foregroundStyle(Palette.hard)
            }
            if !client.comment.isEmpty {
                Text(client.comment).font(.callout).foregroundStyle(.secondary).lineLimit(3).help(client.comment)
            }
        }
        .textSelection(.enabled)
    }

    private var zone: String { client.zone.map { ", \($0)" } ?? "" }
}
