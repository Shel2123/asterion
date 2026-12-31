import EngineBindings
import Foundation

/// Making profiles of the user's own.
extension AppModel {
    /// A profile that came with the program or from Sotis is changed only in a copy.
    func design(_ source: OpenProfile) {
        let name = source.origin == .own ? source.profile.name : freeName(source.profile.name + ", свой")
        sheet = .design(ProfileDesign(source, name: name, engine: engine))
    }

    func designNew() {
        var empty = usualProfile
        empty.screen = 0
        let screen = ProfileScreen(title: "Экран 1", width: 1350, height: 760, panels: [])
        let profile = Profile(
            name: "", description: "", usesOpenCharts: true, slots: empty.profile.slots, screens: [screen])
        let source = OpenProfile(origin: .builtIn, profile: profile)
        sheet = .design(ProfileDesign(source, name: freeName("Мой профиль"), engine: engine))
    }

    /// Writes the profile and shows it in the active tab. False when it could not be written.
    func save(_ design: ProfileDesign) -> Bool {
        var profile = design.profile
        profile.name = profile.name.trimmingCharacters(in: .whitespaces)
        let old = design.source.origin == .own ? design.source.profile.name : nil
        guard !profile.name.isEmpty else { return refuse("Введите название профиля.") }
        guard fileName(profile.name) == old.map(fileName) || !isTaken(profile.name) else {
            return refuse("Профиль «\(profile.name)» уже есть. Выберите другое название.")
        }
        let isSaved = perform {
            try engine.saveProfile(profile: profile)
            if let old, fileName(old) != fileName(profile.name) { try engine.deleteProfile(name: old) }
        }
        guard isSaved else { return false }
        reloadProfiles()
        guard let saved = profiles.first(where: { $0.origin == .own && $0.profile.name == profile.name }) else {
            return refuse("Сохранённый профиль не читается.")
        }
        for tab in tabs where tab.profile.origin == .own && tab.profile.profile.name == old { renew(tab, saved) }
        if let tab = active, tab.profile.profile != saved.profile { choose(saved, in: tab) }
        return true
    }

    /// Tabs that showed the profile go back to the usual one.
    func delete(_ profile: OpenProfile) {
        guard profile.origin == .own else { return }
        perform {
            try engine.deleteProfile(name: profile.profile.name)
            for tab in tabs where tab.profile.origin == .own && tab.profile.profile.name == profile.profile.name {
                try apply(usualProfile, [], in: tab)
            }
            reloadProfiles()
        }
    }

    /// The charts stay in their slots when the slots are the same.
    private func renew(_ tab: OpenChart, _ saved: OpenProfile) {
        let old = tab.profile
        guard old.profile.slots == saved.profile.slots,
            old.profile.usesOpenCharts == saved.profile.usesOpenCharts
        else {
            perform { try apply(usualProfile, [], in: tab) }
            return
        }
        var next = saved
        next.screen = saved.profile.screens.indices.contains(old.screen) ? old.screen : 0
        (next.slots, next.made) = (old.slots, old.made)
        tab.profile = next
        tab.hiding.rings = [:]
        placePanels(tab)
        keepTabs()
    }

    // MARK: Names

    /// Names that differ only in case or in a separator would be one file.
    private func fileName(_ name: String) -> String {
        name.map { "/\\:".contains($0) ? "-" : String($0) }.joined().lowercased()
    }

    private func isTaken(_ name: String) -> Bool {
        profiles.contains { $0.origin == .own && fileName($0.profile.name) == fileName(name) }
    }

    private func freeName(_ name: String) -> String {
        // One of this many names is free, because each profile takes only one.
        let names = [name] + (2...profiles.count + 2).map { "\(name) \($0)" }
        return names.first { !isTaken($0) } ?? name
    }

    private func refuse(_ text: String) -> Bool {
        errorText = text
        return false
    }
}
