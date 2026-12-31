import EngineBindings
import Foundation

/// Several linked charts in one tab.
extension AppModel {
    /// Calculates every chart of the set again. What cannot be calculated shows why, never old numbers.
    func calculateSet(_ tab: OpenChart) {
        let unknown = tab.members.filter { !$0.isTimeKnown }
        guard unknown.isEmpty else {
            for index in tab.members.indices {
                tab.members[index].state = tab.members[index].isTimeKnown
                    ? .failed("Сначала проверьте время карты «\(unknown[0].title)».") : .blocked
            }
            tab.pairAspects = []
            return
        }
        do {
            let charts = try styled(followSources(tab), in: tab)
            let outcomes = try engine.calculateSet(charts: charts)
            var problems: [UInt32: ChartProblem] = [:]
            for (index, outcome) in outcomes.enumerated() {
                switch outcome {
                case .ready(let chart):
                    tab.members[index].state = .ready(chart, [])
                    tab.members[index].moment = momentText(tab.members[index], chart)
                case .failed(let problem):
                    problems[tab.members[index].id] = problem
                    tab.members[index].moment = nil
                }
            }
            for index in tab.members.indices {
                guard let problem = problems[tab.members[index].id] else { continue }
                tab.members[index].state = .failed(text(problem, of: tab.members[index], in: tab, problems))
            }
            try completeSelected(tab)
        } catch {
            for index in tab.members.indices { tab.members[index].state = .failed(message(for: error)) }
        }
        calculatePair(tab)
    }

    /// Charts that follow the clock of another one take its time, on the screen too.
    private func followSources(_ tab: OpenChart) throws -> [ChartDraft] {
        let charts = try engine.followSources(charts: drafts(of: tab))
        for (index, chart) in charts.enumerated() where chart.source != nil {
            guard tab.members[index].draft?.time != chart.draft.time else { continue }
            tab.members[index].change(to: chart.draft)
            tab.members[index].savedMoment = chart.jdUt
        }
        return charts
    }

    /// The chart whose own time stands behind this one.
    func clock(of id: UInt32, in tab: OpenChart) -> UInt32 {
        var id = id
        // A chain cannot be longer than the set; a circle ends here too.
        for _ in tab.members {
            guard let source = tab.member(id)?.source, tab.member(source) != nil else { break }
            id = source
        }
        return id
    }

    func drafts(of tab: OpenChart) -> [ChartDraft] { tab.members.compactMap { $0.linked(engine) } }

    /// Events and neighbouring returns take time, so only the chart on the screen has them.
    private func completeSelected(_ tab: OpenChart) throws {
        var member = tab.selected
        guard case .ready(let chart, _) = member.state else { return }
        if member.kind.isSky {
            member.state = .ready(chart, try engine.signEvents(input: chart.input, settings: chart.settings))
        }
        member.returns = try engine.returnsOf(charts: styled(drafts(of: tab), in: tab), id: member.id, count: 2)
        tab.selected = member
    }

    private func momentText(_ member: SetMember, _ chart: Chart) -> String? {
        guard let time = member.draft?.time else { return nil }
        guard member.kind.hasOwnMoment else { return nil }
        guard member.kind.isMean else { return clockText(chart.input.jdUt, time) }
        let utc = try? engine.civil(moment: Moment(jdUt: chart.input.jdUt, offsetSeconds: 0))
        return utc.map { "\(TimeText.full($0)) UTC" }
    }

    /// A moment by the clock of the place where the event is.
    func clockText(_ jd: Double, _ time: TimeChoice) -> String? {
        if let zone = time.zone, let there = try? engine.timeAt(jdUt: jd, zone: zone) {
            return "\(TimeText.full(there.local)) [\(TimeText.offset(there.offsetSeconds))]"
        }
        let there = try? engine.civil(moment: Moment(jdUt: jd, offsetSeconds: time.offsetSeconds))
        return there.map { "\(TimeText.full($0)) [\(TimeText.offset(time.offsetSeconds))]" }
    }

    private func text(
        _ problem: ChartProblem, of member: SetMember, in tab: OpenChart, _ all: [UInt32: ChartProblem]
    ) -> String {
        switch problem {
        case .base(let id):
            guard let base = tab.member(id), let reason = all[id] else { return "Не рассчитана опорная карта." }
            // A circle has a problem of its own, so the chain ends.
            return "Не рассчитана опорная карта «\(base.title)». \(text(reason, of: base, in: tab, all))"
        case .missing: return "В наборе нет карты, от которой зависит эта."
        case .cycle(let ids):
            let names = ids.compactMap { tab.member($0) }.map { "«\($0.listTitle)»" }.joined(separator: ", ")
            return "Карты ссылаются друг на друга по кругу: \(names)."
        case .noReturn(let planet, let next):
            let near = next.flatMap { jd in member.draft.flatMap { clockText(jd, $0.time) } }
            return "\(planet.title): к этой дате нужного возвращения ещё не было. "
                + (near.map { "Ближайшее будет \($0)." } ?? "В пределах эфемерид его нет.")
        case .noMoment: return "Нужного момента не нашлось: в этом месте или в это время такого положения не бывает."
        case .badNumbers: return "Проверьте числа в данных карты: такой расчёт невозможен."
        case .calculation(let detail): return message(for: EngineError.Calculation(detail: detail))
        }
    }

    // MARK: Aspects between charts

    func calculatePair(_ tab: OpenChart) {
        let (first, second) = (tab.member(tab.pair.first), tab.member(tab.pair.second))
        guard let first, let second, let a = first.chart, let b = second.chart else {
            tab.pairAspects = []
            return
        }
        tab.pairAspects = first.id == second.id
            ? a.aspects : engine.aspectsBetween(first: side(first, a), second: side(second, b))
    }

    func side(_ member: SetMember, _ chart: Chart) -> Side {
        let orbs = member.calculated?.chart.crossOrbs ?? member.crossOrbs ?? engine.crossOrbs(kind: member.kind)
        return Side(kind: member.kind, chart: chart, crossOrbs: orbs)
    }

    func showPair(_ first: UInt32, _ second: UInt32, in tab: OpenChart) {
        tab.pair = OpenChart.Pair(first: first, second: second)
        calculatePair(tab)
        keepTabs()
    }

    /// The chart itself against what it is based on. Rings have no say in it.
    func usualPair(_ tab: OpenChart, for id: UInt32) -> OpenChart.Pair {
        let base = tab.member(id)?.bases.first ?? tab.members.map(\.id).filter { $0 != id }.min() ?? id
        return OpenChart.Pair(first: id, second: base)
    }

    // MARK: Changes

    func select(_ id: UInt32, in tab: OpenChart) {
        guard tab.selectedID != id, tab.member(id) != nil else { return }
        tab.selectedID = id
        if tab.isSet { perform { try completeSelected(tab) } }
        keepTabs()
    }

    /// Adds a chart to the tab or changes one of it.
    func put(_ link: ChartLink, _ draft: ClientDraft, own: [SettingField]? = nil, in tab: OpenChart) {
        let old = link.id.flatMap(tab.member)
        var member = old ?? SetMember(id: tab.newID(), isUnsaved: true)
        member.kind = link.kind
        member.bases = link.bases
        member.converse = link.converse
        member.crossOrbs = link.crossOrbs
        member.own = own ?? member.own
        let client = link.clientID.flatMap { id in everything.first { $0.id == id } }
        member.client = client
        if let client, draft == ClientDraft(client), link.kind == .natal {
            member.draft = draft
            member.isUnsaved = false
        } else if let old = member.draft, draft != old {
            // Time entered by hand is the chart's own.
            if draft.time.local != old.time.local { member.source = nil }
            member.change(to: draft)
        } else if member.draft == nil {
            member.change(to: draft)
        }
        if let index = tab.members.firstIndex(where: { $0.id == member.id }) {
            tab.members[index] = member
        } else {
            tab.members.append(member)
            tab.selectedID = member.id
            tab.pair = usualPair(tab, for: member.id)
        }
        finish(tab)
    }

    /// Asks first when other charts need this one.
    func remove(_ id: UInt32, from tab: OpenChart) {
        guard tab.hasSeveral, tab.member(id) != nil else { return }
        perform {
            let dependents = try engine.dependents(charts: drafts(of: tab), id: id)
            if dependents.isEmpty { return remove([id], in: tab) }
            let isBase = tab.members.contains { $0.bases.contains(id) }
            removal = Removal(tab: tab, id: id, dependents: dependents, canStay: !isBase)
        }
    }

    func finishRemoval(_ removal: Removal, keepingDependents: Bool) {
        let tab = removal.tab
        guard keepingDependents else { return remove([removal.id] + removal.dependents, in: tab) }
        for index in tab.members.indices where tab.members[index].source == removal.id {
            tab.members[index].source = nil
        }
        remove([removal.id], in: tab)
    }

    func names(_ removal: Removal) -> String {
        removal.dependents.compactMap { removal.tab.member($0) }.map { "«\($0.listTitle)»" }.joined(separator: ", ")
    }

    private func remove(_ ids: [UInt32], in tab: OpenChart) {
        let rest = tab.members.filter { !ids.contains($0.id) }
        guard !rest.isEmpty else { return close(tab) }
        tab.members = rest
        if tab.member(tab.selectedID) == nil { tab.selectedID = rest[0].id }
        if ids.contains(tab.pair.first) || ids.contains(tab.pair.second) {
            tab.pair = usualPair(tab, for: tab.selectedID)
        }
        finish(tab)
    }

    /// Moves a chart to a neighbouring ring. Nothing is calculated again.
    func moveRing(_ id: UInt32, by step: Int, in tab: OpenChart) {
        guard let from = tab.members.firstIndex(where: { $0.id == id }), tab.members.indices.contains(from + step)
        else { return }
        tab.members.swapAt(from, from + step)
        tab.isSetChanged = true
        keepTabs()
    }

    /// Takes another of the returns around the event.
    func choose(_ moment: ReturnMoment, in tab: OpenChart) {
        guard case .return(let planet, _) = tab.selected.kind else { return }
        tab.selected.kind = .return(planet: planet, skip: moment.skip)
        finish(tab)
    }

    private func finish(_ tab: OpenChart) {
        tab.isSetChanged = tab.keepsFile
        calculate(tab)
        keepTabs()
    }

    // MARK: Files

    func saveSet(_ tab: OpenChart, asNew: Bool = false) {
        guard let file = (asNew ? nil : tab.file) ?? FilePanel.save(tab.tabTitle, as: .chartSet) else { return }
        if engine.isOldSet(file: file.path(percentEncoded: false)) {
            oldFile = OldFile(tab: tab, file: file)
        } else {
            saveSet(tab, to: file)
        }
    }

    func saveSet(_ tab: OpenChart, to file: URL) {
        perform {
            let charts = drafts(of: tab)
            guard charts.count == tab.members.count else { throw EngineError.TimeNotConfirmed }
            try engine.saveSet(set: ChartSet(charts: charts), file: file.path(percentEncoded: false))
            tab.file = file
            tab.isSetChanged = false
        }
        keepTabs()
    }

    /// A set of this program or charts saved by Sotis.
    func openFile(_ file: URL) {
        if file.pathExtension.lowercased() == "smh" { importCharts(file) } else { openSet(file) }
    }

    /// The charts become a new set: a file of Sotis is only read.
    private func importCharts(_ file: URL) {
        perform {
            let found = try engine.importSmh(file: file.path(percentEncoded: false))
            let tab = OpenChart(found.set.charts.map { SetMember($0, client: nil) }, profile: usualProfile)
            tab.isSetChanged = true
            tab.pair = usualPair(tab, for: tab.members.last { !$0.bases.isEmpty }?.id ?? tab.members[0].id)
            add(tab)
            keepTabs()
            if !found.notes.isEmpty { sheet = .importNotes(found.notes) }
        }
    }

    func openSet(_ file: URL) {
        if let tab = tabs.first(where: { $0.file == file }) {
            activeID = tab.id
            return
        }
        perform {
            let set = try engine.openSet(file: file.path(percentEncoded: false))
            let tab = OpenChart(set.charts.map { SetMember($0, client: nil) }, profile: usualProfile)
            tab.file = file
            tab.pair = usualPair(tab, for: tab.members.last { !$0.bases.isEmpty }?.id ?? tab.members[0].id)
            add(tab)
        }
    }

    func restore(_ open: OpenChartList.OpenSet) -> OpenChart? {
        guard !open.charts.charts.isEmpty else { return nil }
        let members = open.charts.charts.map { chart in
            SetMember(chart, client: open.clients[chart.id].flatMap { try? engine.client(id: $0) })
        }
        let tab = OpenChart(members, profile: usualProfile)
        for index in members.indices { tab.members[index].own = open.own?[members[index].id] }
        if tab.member(open.selected) != nil { tab.selectedID = open.selected }
        if tab.member(open.pair.first) != nil, tab.member(open.pair.second) != nil { tab.pair = open.pair }
        tab.file = open.file
        tab.isSetChanged = open.isChanged
        return tab
    }

    func openList(_ tab: OpenChart) -> OpenChartList.OpenSet {
        let clients = tab.members.compactMap { m in m.client.map { (m.id, $0.id) } }
        let own = tab.members.compactMap { m in m.own.map { (m.id, $0) } }
        return OpenChartList.OpenSet(
            charts: ChartSet(charts: drafts(of: tab)), clients: Dictionary(uniqueKeysWithValues: clients),
            selected: tab.selectedID, pair: tab.pair, file: tab.file, isChanged: tab.isSetChanged,
            own: Dictionary(uniqueKeysWithValues: own))
    }
}

extension SetMember {
    /// A chart from a file. It counts as written in the database only if the record is the same.
    init(_ chart: ChartDraft, client: Client?) {
        self.init(id: chart.id, isUnsaved: true)
        kind = chart.kind
        bases = chart.bases
        source = chart.source
        converse = chart.converse
        crossOrbs = chart.crossOrbs
        draft = chart.draft
        savedMoment = chart.jdUt
        self.client = client
        if let client, ClientDraft(client) == chart.draft { isUnsaved = false }
    }
}
