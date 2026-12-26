import EngineBindings
import SwiftUI

struct RecordRow: View {
    let client: Client

    var body: some View {
        if client.isFolder {
            Label(client.name, systemImage: "folder")
        } else {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text(client.name.isEmpty ? "Без имени" : client.name)
                    if let local = client.local, client.timeStatus.allowsChart {
                        Text(TimeText.date(local)).font(.caption).foregroundStyle(.secondary)
                    }
                }
                Spacer()
                if client.pending > 0 || client.timeStatus.needsAnswer {
                    Image(systemName: client.timeStatus.allowsChart ? "clock" : "clock.badge.exclamationmark")
                        .foregroundStyle(client.timeStatus.allowsChart ? .secondary : Palette.hard)
                        .help(client.timeStatus.title)
                        .accessibilityLabel(client.timeStatus.title)
                }
            }
        }
    }
}
