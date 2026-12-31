import EngineBindings
import Observation

/// A profile while the user changes it. Nothing is written until it is saved.
@MainActor @Observable
final class ProfileDesign: Identifiable {
    /// Where the work started. Only a profile of the user's own is replaced by the result.
    let source: OpenProfile
    private(set) var profile: Profile
    private(set) var screen = 0
    var panelID: UInt32?
    private(set) var past: [Profile] = []
    private(set) var future: [Profile] = []
    @ObservationIgnored private let engine: Engine

    private static let longestPast = 100

    init(_ source: OpenProfile, name: String, engine: Engine) {
        self.source = source
        self.engine = engine
        var profile = source.profile
        profile.name = name
        // Some profiles were made on a bigger screen than they say. Shown sizes stay the same.
        for index in profile.screens.indices {
            let size = PanelPlacement.extent(of: profile.screens[index])
            profile.screens[index].width = size.width
            profile.screens[index].height = size.height
        }
        self.profile = profile
        screen = min(source.screen, profile.screens.count - 1)
    }

    var current: ProfileScreen { profile.screens[screen] }
    var panel: ProfilePanel? { current.panels.first { $0.id == panelID } }
    var chosenCount: Int { profile.chosenSlots.count }

    func show(_ index: Int) {
        guard profile.screens.indices.contains(index) else { return }
        screen = index
        panelID = nil
    }

    // MARK: Changes

    /// A change that touches the links between panels, charts and screens.
    func apply(_ edit: ProfileEdit) throws {
        replace(try engine.editedProfile(profile: profile, edit: edit))
    }

    /// A change of one thing that nothing refers to.
    func change(_ action: (inout Profile) -> Void) {
        var new = profile
        action(&new)
        replace(new)
    }

    func changePanel(_ action: (inout ProfilePanel) -> Void) {
        guard let index = current.panels.firstIndex(where: { $0.id == panelID }) else { return }
        change { action(&$0.screens[screen].panels[index]) }
    }

    func add(_ content: PanelContent) throws {
        try apply(.addPanel(screen: UInt32(screen), content: content))
        panelID = current.panels.last?.id
    }

    func removePanel() throws {
        guard let panelID else { return }
        try apply(.removePanel(screen: UInt32(screen), panel: panelID))
    }

    func place(_ id: UInt32, _ frame: PanelFrame) throws {
        try apply(.placePanel(screen: UInt32(screen), panel: id, frame: frame))
    }

    func addScreen() throws {
        let taken = Set(profile.screens.indices.map(profile.screenTitle))
        // One of these is free: there is one more of them than there are screens.
        let title = (1...profile.screens.count + 1).map { "Экран \($0)" }.first { !taken.contains($0) }
        try apply(.addScreen(title: title ?? ""))
        show(profile.screens.count - 1)
    }

    func removeScreen() throws { try apply(.removeScreen(screen: UInt32(screen))) }

    func moveScreen(by step: Int) throws {
        let next = screen + step
        guard profile.screens.indices.contains(next) else { return }
        try apply(.swapScreens(first: UInt32(screen), second: UInt32(next)))
        show(next)
    }

    // MARK: Undoing

    func undo() {
        guard let last = past.popLast() else { return }
        future.append(profile)
        put(last)
    }

    func redo() {
        guard let next = future.popLast() else { return }
        past.append(profile)
        put(next)
    }

    private func replace(_ new: Profile) {
        guard new != profile else { return }
        past = (past + [profile]).suffix(Self.longestPast)
        future = []
        put(new)
    }

    private func put(_ new: Profile) {
        profile = new
        screen = min(screen, new.screens.count - 1)
        if panel == nil { panelID = nil }
    }
}
