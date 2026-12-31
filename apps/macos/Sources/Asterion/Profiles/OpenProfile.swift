import EngineBindings

/// The screen profile of a tab: which screen is shown and which charts stand in its slots.
struct OpenProfile: Equatable {
    enum Origin: String, Codable {
        case builtIn, own, sotis
    }

    /// Kept between launches. The profile itself is read again.
    struct Saved: Codable, Hashable {
        var origin: Origin
        var name: String
        var screen: Int
        var slots: [UInt32]
        var made: [UInt32]
    }

    let origin: Origin
    let profile: Profile
    var screen = 0
    /// Numbers of charts in the order of the slots. Empty for a profile that shows what is open.
    var slots: [UInt32] = []
    /// Charts the profile made itself. They leave the tab together with it.
    var made: [UInt32] = []

    var saved: Saved {
        Saved(origin: origin, name: profile.name, screen: screen, slots: slots, made: made)
    }

    var current: ProfileScreen { profile.screens[min(screen, profile.screens.count - 1)] }

    /// The slots the user fills. The rest are made from them.
    var chosenSlots: ArraySlice<ProfileSlot> { profile.chosenSlots }
}

extension Profile {
    var chosenSlots: ArraySlice<ProfileSlot> { slots.prefix { $0.madeFrom == nil } }
}
