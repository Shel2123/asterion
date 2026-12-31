import EngineBindings
import Foundation

/// What to put into a slot that no open chart fits.
enum SlotChoice: Hashable {
    case member(UInt32)
    case record(Int64)
    case now
}

/// Screen profiles: which are there, and what happens to a tab when one is chosen.
extension AppModel {
    /// A profile waits until the user says which charts go into it.
    struct ProfileRequest {
        let tab: OpenChart
        let profile: OpenProfile
    }

    func reloadProfiles() {
        let builtIn = engine.builtInProfiles().map { OpenProfile(origin: .builtIn, profile: $0) }
        profiles = builtIn
        perform {
            let list = try engine.profiles()
            profiles += list.profiles.map {
                OpenProfile(origin: $0.origin == .own ? .own : .sotis, profile: $0.profile)
            }
            damagedProfiles = list.damaged
        }
    }

    func takeProfiles(from folder: URL) {
        perform {
            let path = folder.path(percentEncoded: false)
            let taken = try engine.takeProfiles(folder: path)
            reloadProfiles()
            // The folder with the profiles alone has no styles.
            let hasStyles = FileManager.default.fileExists(atPath: folder.appending(path: "style").path)
            let styles = hasStyles ? try engine.takeStyles(folder: path) : []
            if hasStyles { stylesChanged() }
            sheet = .takenProfiles(taken, styles)
        }
    }

    // MARK: Choosing

    /// Shows the profile at once if the open charts suit it, otherwise asks for the missing ones.
    func choose(_ profile: OpenProfile, in tab: OpenChart) {
        guard !profile.profile.usesOpenCharts else {
            perform { try apply(profile, [], in: tab) }
            return
        }
        let found = fitting(profile.profile, in: tab)
        let choices = found.compactMap { $0.map(SlotChoice.member) }
        if choices.count == found.count {
            perform { try apply(profile, choices, in: tab) }
        } else {
            sheet = .profileCharts(ProfileRequest(tab: tab, profile: profile))
        }
    }

    /// The first free chart of the right group for every slot. A chart of the very kind goes first.
    func fitting(_ profile: Profile, in tab: OpenChart) -> [UInt32?] {
        var free = tab.members.filter { !tab.profile.made.contains($0.id) }
        return profile.chosenSlots.map { slot in
            let index = free.firstIndex { $0.kind == slot.kind }
                ?? free.firstIndex { engine.chartGroup(kind: $0.kind) == slot.group }
            return index.map { free.remove(at: $0).id }
        }
    }

    /// Puts the charts into the slots and makes the rest. Either all of it happens or nothing.
    func apply(_ profile: OpenProfile, _ choices: [SlotChoice], in tab: OpenChart) throws {
        let hadUnsaved = !tab.keepsFile && tab.isUnsaved
        var members = tab.members
        removeMade(of: tab, from: &members)
        let slots = profile.profile.usesOpenCharts ? [] : Array(profile.profile.chosenSlots)
        let chosen = try fill(slots, choices, &members, in: tab)
        let drafts = chosen.compactMap { id in members.first { $0.id == id }?.linked(engine) }
        guard drafts.count == chosen.count else { throw EngineError.TimeNotConfirmed }
        var next = profile
        if !profile.profile.usesOpenCharts {
            let made = try engine.madeCharts(profile: profile.profile, chosen: drafts, firstId: tab.nextID)
            made.forEach { _ in _ = tab.newID() }
            members += made.map { SetMember($0, client: nil) }
            next.made = made.map(\.id)
            next.slots = chosen + next.made
        }
        tab.members = members
        tab.profile = next
        // The panels are other ones now.
        tab.hiding.rings = [:]
        if tab.member(tab.selectedID) == nil { tab.selectedID = chosen.first ?? members[0].id }
        if tab.member(tab.pair.first) == nil || tab.member(tab.pair.second) == nil {
            tab.pair = usualPair(tab, for: tab.selectedID)
        }
        placePanels(tab)
        // Until now the draft of the only chart told about unsaved work.
        if hadUnsaved && tab.keepsFile { tab.isSetChanged = true }
        calculate(tab)
        keepTabs()
    }

    /// The number of a chart for every slot. New charts join the members.
    private func fill(
        _ slots: [ProfileSlot], _ choices: [SlotChoice], _ members: inout [SetMember], in tab: OpenChart
    ) throws -> [UInt32] {
        guard slots.count == choices.count else { throw EngineError.BadProfile }
        var chosen: [Int: UInt32] = [:]
        for index in slots.indices {
            if case .member(let id) = choices[index] { chosen[index] = id }
        }
        // Births go first, because the others are based on them wherever they stand.
        let empty = slots.indices.filter { chosen[$0] == nil }
        for index in empty.filter({ slots[$0].group == .natal }) + empty.filter({ slots[$0].group != .natal }) {
            let near = chosen.sorted { $0.key < $1.key }.map(\.value)
            let member = try newMember(choices[index], for: slots[index], near, members, id: tab.newID())
            chosen[index] = member.id
            members.append(member)
        }
        return slots.indices.compactMap { chosen[$0] }
    }

    /// A made chart that something of the user's rests on becomes the user's own.
    private func removeMade(of tab: OpenChart, from members: inout [SetMember]) {
        let made = Set(tab.profile.made)
        var needed = Set<UInt32>()
        // Every pass adds a chart or is the last one.
        for _ in members.indices {
            let users = members.filter { !made.contains($0.id) || needed.contains($0.id) }
            let more = Set(users.flatMap(\.links)).intersection(made).subtracting(needed)
            if more.isEmpty { break }
            needed.formUnion(more)
        }
        members.removeAll { made.contains($0.id) && !needed.contains($0.id) }
    }

    private func newMember(
        _ choice: SlotChoice, for slot: ProfileSlot, _ chosen: [UInt32], _ members: [SetMember], id: UInt32
    ) throws -> SetMember {
        let kind = slot.kind ?? engine.usualKind(group: slot.group)
        if case .record(let record) = choice {
            let client = try engine.client(id: record)
            guard client.timeStatus.allowsChart, let draft = ClientDraft(client) else {
                throw EngineError.TimeNotConfirmed
            }
            return SetMember(id: id, client: client, draft: draft, isUnsaved: false)
        }
        // A new chart is of the present moment, in the place of the chart before it.
        let place = chosen.compactMap { id in members.first { $0.id == id }?.draft?.place }.first
        var draft = try draftOfNow(at: place)
        draft.settings.orbs = engine.innerOrbs(kind: kind)
        // The profile may have no slot for a birth, then any birth of the tab will do.
        let births = members.filter { $0.kind == .natal }.map(\.id)
        let near = chosen.filter(births.contains)
        let bases = Array((near + births.filter { !near.contains($0) }).prefix(kind.leastBases))
        guard bases.count == kind.leastBases else { throw EngineError.BadProfile }
        return SetMember(id: id, kind: kind, bases: bases, draft: draft, isUnsaved: true)
    }

    // MARK: Showing

    func showScreen(_ index: Int, in tab: OpenChart) {
        guard tab.profile.profile.screens.indices.contains(index) else { return }
        tab.profile.screen = index
        placePanels(tab)
        keepTabs()
    }

    /// Finds the charts of every panel of the screen once, not on every drawing.
    func placePanels(_ tab: OpenChart) {
        let open = tab.profile
        guard !open.profile.usesOpenCharts else { return tab.panelSlots = [:] }
        let panels = open.current.panels.map { panel in
            (panel.id, engine.panelCharts(profile: open.profile, screen: UInt32(open.screen), panel: panel.id))
        }
        tab.panelSlots = Dictionary(panels, uniquingKeysWith: { first, _ in first })
    }

    func restore(_ saved: OpenProfile.Saved, in tab: OpenChart) {
        guard var open = profiles.first(where: { $0.origin == saved.origin && $0.profile.name == saved.name }),
            // The profile may have been changed since.
            open.profile.usesOpenCharts || open.profile.slots.count == saved.slots.count
        else { return }
        open.screen = open.profile.screens.indices.contains(saved.screen) ? saved.screen : 0
        open.slots = saved.slots
        open.made = saved.made
        tab.profile = open
        tab.neverGive(saved.slots)
        placePanels(tab)
    }
}
