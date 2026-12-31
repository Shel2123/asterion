import EngineBindings
import Foundation
import Observation

/// A tab: one chart, or several linked ones on one wheel.
@MainActor @Observable
final class OpenChart: Identifiable {
    /// Whose aspects are shown: from the objects of the first chart to the second.
    struct Pair: Codable, Equatable {
        var first, second: UInt32
    }

    let id = UUID()
    /// In the order of the rings, from the inner one. Never empty.
    var members: [SetMember]
    /// The chart shown in the tables. All that asks a tab for its chart gets this one.
    var selectedID: UInt32
    var pair: Pair
    var pairAspects: [Aspect] = []
    /// How the screen is laid out.
    var profile: OpenProfile
    /// Places in the slots of the profile for every panel on the screen.
    var panelSlots: [UInt32: [UInt32]] = [:]
    var hiding = Hiding()
    /// Where the set was saved or opened from.
    var file: URL?
    /// The set differs from its file.
    var isSetChanged = false
    @ObservationIgnored private var lastID: UInt32

    init(_ members: [SetMember], profile: OpenProfile) {
        precondition(!members.isEmpty, "a tab shows at least one chart")
        self.members = members
        self.profile = profile
        let first = members[0].id
        selectedID = first
        pair = Pair(first: first, second: first)
        lastID = members.map(\.id).max() ?? first
    }

    convenience init(client: Client, profile: OpenProfile) {
        self.init([SetMember(id: 1, client: client, draft: ClientDraft(client), isUnsaved: false)], profile: profile)
    }

    convenience init(draft: ClientDraft, client: Client? = nil, profile: OpenProfile) {
        self.init([SetMember(id: 1, client: client, draft: draft, isUnsaved: true)], profile: profile)
    }

    /// The number the next chart will have.
    var nextID: UInt32 { lastID + 1 }

    /// Numbers of removed charts may still stand in the slots of a profile.
    func neverGive(_ ids: [UInt32]) { lastID = max(lastID, ids.max() ?? 0) }

    func newID() -> UInt32 {
        lastID += 1
        return lastID
    }

    /// Linked charts, or one that is more than a birth: both need the calculation of sets.
    var isSet: Bool { hasSeveral || members[0].kind != .natal }
    var hasSeveral: Bool { members.count > 1 }
    /// Lives in a file of its own. One chart may be kept so too.
    var keepsFile: Bool { isSet || file != nil }

    func member(_ id: UInt32) -> SetMember? { members.first { $0.id == id } }

    private var index: Int { members.firstIndex { $0.id == selectedID } ?? 0 }

    var selected: SetMember {
        get { members[index] }
        set { members[index] = newValue }
    }

    // MARK: The selected chart

    var client: Client? { selected.client }
    var draft: ClientDraft? { selected.draft }
    var isUnsaved: Bool { selected.isUnsaved }
    var state: SetMember.State { selected.state }
    var chart: Chart? { selected.chart }
    var title: String { selected.title }
    var details: String { selected.details }

    /// Only a chart with a time of its own can be moved through time.
    var hasClock: Bool { draft != nil && !selected.kind.isMean }
    /// The database holds births and events, not charts derived from them.
    var canWrite: Bool { isUnsaved && selected.kind == .natal }

    // MARK: The whole tab

    var tabTitle: String {
        guard hasSeveral else { return title }
        let main = members.first { $0.kind == .natal } ?? members[0]
        return "\(main.title) +\(members.count - 1)"
    }

    /// Closing would lose something.
    var isLost: Bool { keepsFile ? isSetChanged : isUnsaved }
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
