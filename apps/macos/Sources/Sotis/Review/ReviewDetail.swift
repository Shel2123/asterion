import EngineBindings
import SwiftUI

struct ReviewDetail: View {
    let model: AppModel
    let client: Client
    let onAnswer: () -> Void
    @State private var versions: [SourceVersion] = []
    @State private var group: [Client] = []

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                Text(client.name).font(.title2.bold())
                Text(client.timeStatus.needsAnswer ? client.timeStatus.explanation : "Запись изменилась в источнике. Ваши правки сохранены, пока вы не примете новое значение.")
                    .foregroundStyle(.secondary)
                if client.timeStatus == .offsetLost, group.count > 1 {
                    LostOffsetGroup(clients: group, onConfirm: confirmGroup)
                }
                if versions.count > 1 || !client.timeStatus.needsAnswer { current }
                ForEach(versions.filter(isShown), id: \.id) { version in
                    VersionCard(client: client, version: version, engine: model.engine, answer: answer)
                }
            }
            .padding()
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .textSelection(.enabled)
        .onAppear(perform: load)
    }

    private var current: some View {
        GroupBox("Сейчас в программе") {
            Grid(alignment: .leading, verticalSpacing: 5) {
                GridRow { Text("Имя"); Text(client.name) }
                if let local = client.local, let offset = client.offsetSeconds {
                    GridRow { Text("Время"); Text("\(TimeText.full(local)) (\(TimeText.offset(offset)))") }
                }
                if let place = client.place { GridRow { Text("Место"); Text(place.name) } }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(6)
        }
    }

    /// Rejected versions stay in the database but need no answer.
    private func isShown(_ version: SourceVersion) -> Bool { version.state != .rejected }

    private func load() {
        model.perform {
            versions = try model.engine.sourceVersions(clientId: client.id)
            group = try model.reviewRecords().filter { $0.timeStatus == .offsetLost }
        }
    }

    private func confirmGroup() {
        if model.perform({ try model.engine.confirmLostOffsets(clientIds: group.map(\.id)) }) { onAnswer() }
    }

    private func answer(_ choice: VersionChoice, _ version: SourceVersion) {
        let engine = model.engine
        let done = model.perform {
            switch choice {
            case .confirmTime: try engine.confirmTime(clientId: client.id, versionId: version.id)
            case .confirmShown: try engine.confirmShownTime(clientId: client.id)
            case .accept: try engine.resolveVersion(versionId: version.id, accept: true)
            case .reject: try engine.resolveVersion(versionId: version.id, accept: false)
            }
        }
        if done { onAnswer() }
    }
}

enum VersionChoice { case confirmTime, confirmShown, accept, reject }
