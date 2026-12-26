import EngineBindings
import Foundation
import Observation

/// A chart in a tab. It may come from the database or exist only here until it is written there.
@MainActor @Observable
final class OpenChart: Identifiable {
    enum State {
        case ready(Chart, [SignEvent])
        case blocked
        case failed(String)
    }

    let id = UUID()
    /// The record as it was read last. Nil for a chart that is not in the database.
    var client: Client?
    /// Nil only for a record without a usable time.
    var draft: ClientDraft?
    /// Differs from the record in the database, or has no record.
    var isUnsaved: Bool
    var state = State.blocked

    init(client: Client) {
        self.client = client
        draft = ClientDraft(client)
        isUnsaved = false
    }

    init(draft: ClientDraft, client: Client? = nil) {
        self.draft = draft
        self.client = client
        isUnsaved = true
    }

    var chart: Chart? {
        if case .ready(let chart, _) = state { chart } else { nil }
    }

    var title: String {
        let name = draft?.name ?? client?.name ?? ""
        if !name.isEmpty { return name }
        return draft.map { TimeText.full($0.time.local) } ?? "Без имени"
    }

    /// `25.12.2026 06:54:28 [+03:00], 55°45′08″ с. ш. …, Москва`
    var details: String {
        guard let draft else { return client?.timeStatus.title ?? "" }
        return [
            "\(TimeText.full(draft.time.local)) [\(TimeText.offset(draft.time.offsetSeconds))]",
            Coordinate.text(draft.place.latitude, .latitude) + " "
                + Coordinate.text(draft.place.longitude, .longitude),
            draft.place.name,
        ].joined(separator: ", ")
    }
}

extension ClientDraft {
    init?(_ client: Client) {
        guard let local = client.local, let offset = client.offsetSeconds, let place = client.place
        else { return nil }
        self.init(
            name: client.name, sex: client.sex, comment: client.comment,
            time: TimeChoice(local: local, zone: client.zone, offsetSeconds: offset),
            place: place, settings: client.settings)
    }
}
