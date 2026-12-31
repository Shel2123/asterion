import EngineBindings

/// What the user hides in a tab. The charts themselves are not changed.
struct Hiding: Codable, Equatable {
    var objects: Set<Planet> = []
    /// Nil when the tables of aspects hide the same as everything else.
    var inAspects: Set<Planet>?
    /// Charts hidden on a wheel of the profile, by its screen and panel. A wheel that is not here
    /// is as the profile makes it.
    var rings: [String: Set<UInt32>] = [:]

    var hidesObjects: Bool { !objects.isEmpty || inAspects?.isEmpty == false }

    func applied(to chart: Chart, inAspects isAspects: Bool = false) -> Chart {
        chart.without(isAspects ? inAspects ?? objects : objects)
    }
}

extension Chart {
    func without(_ hidden: Set<Planet>) -> Chart {
        guard !hidden.isEmpty else { return self }
        var chart = self
        chart.positions.removeAll { hidden.contains($0.body) }
        chart.dignities.removeAll { hidden.contains($0.body) }
        chart.aspects = aspects.without(hidden)
        return chart
    }
}

extension [Aspect] {
    func without(_ hidden: Set<Planet>) -> [Aspect] {
        guard !hidden.isEmpty else { return self }
        let isHidden = { (member: PairMember) in
            if case .body(let body) = member { hidden.contains(body) } else { false }
        }
        return filter { !isHidden($0.first) && !isHidden($0.second) }
    }
}

/// A named choice of planets, as in the list of planet sets in Sotis.
struct PlanetSet: Codable, Equatable {
    var name: String
    var shown: Set<Planet>
}
