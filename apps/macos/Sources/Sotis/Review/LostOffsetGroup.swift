import EngineBindings
import SwiftUI

/// One answer for all records whose UTC is confirmed and only the offset was lost.
struct LostOffsetGroup: View {
    let clients: [Client]
    let onConfirm: () -> Void

    var body: some View {
        GroupBox {
            HStack {
                Text("Таких записей \(clients.count). UTC у них подтверждён и не изменится, вернётся только смещение по месту.")
                Spacer()
                Button("Подтвердить все \(clients.count)", action: onConfirm).buttonStyle(.borderedProminent)
            }
            .padding(6)
        }
    }
}
