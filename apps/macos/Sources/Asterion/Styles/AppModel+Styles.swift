import EngineBindings

/// Styles of the schools. A style lies over the settings of the open charts while it is chosen; the
/// charts themselves, their files and the database stay as they are.
extension AppModel {
    func reloadStyles() {
        style = engine.chosenStyle()
        perform {
            let list = try engine.styles()
            styles = list.styles
            damagedStyles = list.damaged
        }
    }

    /// Nil takes the style off.
    func choose(style name: String?) {
        guard perform({ try engine.chooseStyle(name: name) }) else { return }
        stylesChanged()
    }

    func stylesChanged() {
        reloadStyles()
        tabs.forEach(calculate)
    }

    // MARK: Calculation

    /// The profile of the screen may give a chart another house system.
    private func houses(of id: UInt32, in tab: OpenChart) -> HouseSystem? {
        let open = tab.profile
        guard let slot = open.slots.firstIndex(of: id), open.profile.slots.indices.contains(slot) else { return nil }
        return open.profile.slots[slot].objects.houseSystem
    }

    func hasStyle(_ tab: OpenChart) -> Bool {
        style != nil || tab.members.contains { houses(of: $0.id, in: tab) != nil }
    }

    /// The charts as they are calculated. Every chart remembers what it was calculated from.
    func styled(_ charts: [ChartDraft], in tab: OpenChart) throws -> [ChartDraft] {
        guard hasStyle(tab) else {
            for index in tab.members.indices { tab.members[index].calculated = nil }
            return charts
        }
        return try charts.map { chart in
            guard let index = tab.members.firstIndex(where: { $0.id == chart.id }) else { return chart }
            let styled = try engine.styled(
                chart: chart, own: tab.members[index].own, housesOfProfile: houses(of: chart.id, in: tab))
            tab.members[index].calculated = styled
            return styled.chart
        }
    }

    // MARK: Editing

    /// How the editor shows the chart that is chosen in the tab.
    func edit(of tab: OpenChart) throws -> SettingsEdit? {
        guard let saved = tab.selected.linked(engine) else { return nil }
        return try edit(saved, own: tab.selected.own, houses: houses(of: saved.id, in: tab))
    }

    func edit(_ saved: ChartDraft, own: [SettingField]? = nil, houses: HouseSystem? = nil) throws -> SettingsEdit {
        let shown = try engine.styled(chart: saved, own: own, housesOfProfile: houses).chart
        return SettingsEdit(saved: saved, own: own, shown: shown)
    }

    /// A chart that does not exist yet.
    func edit(new draft: ClientDraft, kind: ChartKind) throws -> SettingsEdit {
        try edit(
            ChartDraft(
                id: 0, kind: kind, bases: [], source: nil, converse: false, draft: draft, jdUt: nil,
                crossOrbs: engine.crossOrbs(kind: kind)))
    }
}

/// The settings of a chart in the editor: without the style, and as the user sees them.
struct SettingsEdit {
    let saved: ChartDraft
    let own: [SettingField]?
    let shown: ChartDraft

    /// What to keep of the finished form.
    func finish(_ draft: ClientDraft, _ link: ChartLink?, _ engine: Engine) throws -> EditedChart {
        var result = shown
        result.draft = draft
        if let link { (result.kind, result.crossOrbs) = (link.kind, link.crossOrbs) }
        return try engine.edited(saved: saved, own: own, shown: shown, result: result)
    }
}
