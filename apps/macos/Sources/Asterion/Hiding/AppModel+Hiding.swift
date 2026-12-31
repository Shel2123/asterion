import EngineBindings
import Foundation

/// Hiding planets and whole charts in a tab, and the named sets of planets.
extension AppModel {
    func hide(_ hiding: Hiding, in tab: OpenChart) {
        guard tab.hiding != hiding else { return }
        tab.hiding = hiding
        keepTabs()
    }

    func toggle(_ body: Planet, inAspects: Bool, in tab: OpenChart) {
        var hiding = tab.hiding
        if inAspects {
            hiding.inAspects = (hiding.inAspects ?? hiding.objects).symmetricDifference([body])
        } else {
            hiding.objects.formSymmetricDifference([body])
        }
        hide(hiding, in: tab)
    }

    func show(_ set: PlanetSet, in tab: OpenChart) {
        var hiding = tab.hiding
        hiding.objects = Set(Planet.all).subtracting(set.shown)
        hiding.inAspects = nil
        hide(hiding, in: tab)
    }

    /// Objects that the charts of the tab can show. Selena is there only when the profile names it.
    func objects(of tab: OpenChart) -> [Planet] {
        let named = tab.profile.profile.slots.contains { $0.objects.only.contains(.body(.selena)) }
        return Planet.all + (named ? [.selena] : [])
    }

    // MARK: Sets of planets

    func reloadPlanetSets() {
        guard let file = planetSetsFile, let data = try? Data(contentsOf: file) else { return }
        // A damaged list only means that there are no sets; the charts do not depend on it.
        planetSets = (try? JSONDecoder().decode([PlanetSet].self, from: data)) ?? []
    }

    /// A set with the same name is replaced.
    func savePlanetSet(_ name: String, from tab: OpenChart) {
        let name = name.trimmingCharacters(in: .whitespaces)
        guard !name.isEmpty else { return }
        let set = PlanetSet(name: name, shown: Set(Planet.all).subtracting(tab.hiding.objects))
        writePlanetSets(planetSets.filter { $0.name != name } + [set])
    }

    func deletePlanetSet(_ name: String) { writePlanetSets(planetSets.filter { $0.name != name }) }

    private func writePlanetSets(_ sets: [PlanetSet]) {
        perform {
            if let file = planetSetsFile { try JSONEncoder().encode(sets).write(to: file, options: .atomic) }
            planetSets = sets
        }
    }
}
