import EngineBindings

/// A chart as one panel shows it: without what the profile hides for its slot.
struct PanelChart: Identifiable {
    let member: SetMember
    /// Its place among the charts of the tab, which gives the colour.
    let ring: Int
    let chart: Chart?
    let rules: ObjectRules?

    var id: UInt32 { member.id }
}

extension AppModel {
    /// The charts of a panel, the main one first. Empty when the profile does not say which.
    func charts(of panel: ProfilePanel, in tab: OpenChart) -> [PanelChart] {
        let open = tab.profile
        guard !open.profile.usesOpenCharts else { return openCharts(for: panel, in: tab) }
        return (tab.panelSlots[panel.id] ?? []).compactMap { slot in
            guard open.slots.indices.contains(Int(slot)) else { return nil }
            return panelChart(open.slots[Int(slot)], open.profile.slots[Int(slot)].objects, for: panel, in: tab)
        }
    }

    /// Rings keep their order; tables start with the selected chart.
    private func openCharts(for panel: ProfilePanel, in tab: OpenChart) -> [PanelChart] {
        var ids = tab.members.map(\.id)
        if !panel.content.isWheel {
            ids.removeAll { $0 == tab.selectedID }
            ids.insert(tab.selectedID, at: 0)
        }
        return ids.compactMap { panelChart($0, nil, for: panel, in: tab) }
    }

    private func panelChart(
        _ id: UInt32, _ rules: ObjectRules?, for panel: ProfilePanel, in tab: OpenChart
    ) -> PanelChart? {
        guard let ring = tab.members.firstIndex(where: { $0.id == id }) else { return nil }
        let member = tab.members[ring]
        let named = panel.content.named
        let hidesNothing = style == nil && named.isEmpty && rules.map(\.isEmpty) ?? true
        let chart = member.chart.map { hidesNothing ? $0 : engine.withRules(chart: $0, rules: rules ?? .none, named: named) }
        let shown = chart.map { tab.hiding.applied(to: $0, inAspects: panel.content.isAspects) }
        return PanelChart(member: member, ring: ring, chart: shown, rules: rules)
    }

    /// Aspects from one chart of a panel to another, or inside one, by the rules of the profile.
    func aspects(from first: PanelChart, to second: PanelChart, cusps: Bool = false) -> [Aspect] {
        guard let a = first.chart, let b = second.chart else { return [] }
        if first.id == second.id { return a.aspects }
        let sides = (side(first.member, a), side(second.member, b))
        let found = cusps
            ? engine.cuspAspectsBetween(first: sides.0, second: sides.1)
            : engine.aspectsBetween(first: sides.0, second: sides.1)
        let (from, to) = (first.rules?.noAspectsFrom ?? [], second.rules?.noAspectsTo ?? [])
        return found.filter { !from.contains($0.first) && !to.contains($0.second) }
    }
}

extension ObjectRules {
    static let none = ObjectRules(only: [], hidden: [], noAspectsFrom: [], noAspectsTo: [], houseSystem: nil)

    var isEmpty: Bool { only.isEmpty && hidden.isEmpty && noAspectsFrom.isEmpty && noAspectsTo.isEmpty }
}

extension PanelContent {
    /// Objects the panel asks for by itself.
    var named: [PairMember] { if case .aspects(_, _, let from, let to) = self { from + to } else { [] } }

    var isAspects: Bool { if case .aspects = self { true } else { false } }

    var isWheel: Bool {
        switch self {
        case .wheel, .horary: true
        default: false
        }
    }
}
