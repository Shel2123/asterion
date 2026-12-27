import EngineBindings
import SwiftUI

struct NameCell: View {
    let client: Client

    var body: some View {
        HStack(spacing: 5) {
            if client.isFolder { Image(systemName: "folder").foregroundStyle(.secondary) }
            Text(client.name.isEmpty ? "Без имени" : client.name)
                .fontWeight(client.isFolder ? .semibold : .regular)
                .lineLimit(1)
            if !client.isFolder && (client.pending > 0 || client.timeStatus.needsAnswer) {
                Image(systemName: client.timeStatus.allowsChart ? "clock" : "clock.badge.exclamationmark")
                    .foregroundStyle(client.timeStatus.allowsChart ? .secondary : Palette.hard)
                    .help(client.timeStatus.title)
                    .accessibilityLabel(client.timeStatus.title)
            }
        }
    }
}
