import EngineBindings
import Foundation

/// One chart of a tab. It may come from the database or exist only here until it is written there.
struct SetMember: Identifiable {
    enum State {
        case ready(Chart, [SignEvent])
        case blocked
        case failed(String)
    }

    /// Links between charts go by this number. It never changes and is never given again.
    let id: UInt32
    var kind = ChartKind.natal
    var bases: [UInt32] = []
    /// The chart whose clock this one follows.
    var source: UInt32?
    var converse = false
    /// Nil means the orbs the kind has as installed.
    var crossOrbs: OrbScheme?
    /// Settings of this very chart, which no style changes. Nil when that was never noted; then all that
    /// differs from the general settings counts as such.
    var own: [SettingField]?
    /// What the chart was calculated from last, when a style or a profile lay over its settings.
    var calculated: StyledChart?
    /// The record as it was read last. Nil for a chart that is not in the database.
    var client: Client?
    /// Nil only for a record without a usable time.
    var draft: ClientDraft?
    /// Differs from the record in the database, or has no record.
    var isUnsaved: Bool
    /// The exact moment kept in the file of a set.
    var savedMoment: Double?
    var state = State.blocked
    /// The time of the chart itself when it is not the one that was entered.
    var moment: String?
    /// Returns around the event, for a chart of a return.
    var returns: [ReturnMoment] = []

    var chart: Chart? {
        if case .ready(let chart, _) = state { chart } else { nil }
    }

    var title: String {
        let name = draft?.name ?? client?.name ?? ""
        if !name.isEmpty { return name }
        if kind != .natal { return kind.title }
        return draft.map { TimeText.full($0.time.local) } ?? "Без имени"
    }

    /// The title where the kind is written beside it.
    var titleBesideKind: String {
        guard title == kind.title, !kind.isMean, let time = draft?.time else { return title }
        return TimeText.full(time.local)
    }

    /// The title that tells apart two unnamed charts of one kind.
    var listTitle: String { title == titleBesideKind ? title : "\(title), \(titleBesideKind)" }

    /// `25.12.2026 06:54:28 [+03:00], 55°45′08″ с. ш. …, Москва`
    var details: String {
        guard !kind.isMean else { return moment.map { "Среднее время: \($0)" } ?? "" }
        guard let draft else { return client?.timeStatus.title ?? "" }
        return [
            "\(TimeText.full(draft.time.local)) [\(TimeText.offset(draft.time.offsetSeconds))]",
            Coordinate.text(draft.place.latitude, .latitude) + " "
                + Coordinate.text(draft.place.longitude, .longitude),
            draft.place.name,
        ].joined(separator: ", ")
    }

    /// Charts this one is made from.
    var links: [UInt32] { bases + (source.map { [$0] } ?? []) }

    /// Whether the record may be used without questions about its time.
    var isTimeKnown: Bool { draft != nil && (isUnsaved || client?.timeStatus.allowsChart ?? true) }

    /// What the engine needs. Nil for a record without a usable time.
    func linked(_ engine: Engine) -> ChartDraft? {
        guard let draft else { return nil }
        return ChartDraft(
            id: id, kind: kind, bases: bases, source: source, converse: converse && kind.hasConverse, draft: draft,
            jdUt: isUnsaved ? savedMoment : client?.jdUt, crossOrbs: crossOrbs ?? engine.crossOrbs(kind: kind))
    }

    /// Takes new data; the exact moment of the old ones no longer holds.
    mutating func change(to new: ClientDraft) {
        if draft?.time != new.time { savedMoment = nil }
        else if !isUnsaved { savedMoment = client?.jdUt }
        draft = new
        isUnsaved = true
    }
}
