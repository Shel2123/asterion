import AppKit
import EngineBindings
import Observation

@MainActor @Observable
final class AppModel {
    struct OldFile {
        let tab: OpenChart
        let file: URL
    }

    /// A chart that others need waits for the answer what becomes of them.
    struct Removal {
        let tab: OpenChart
        let id: UInt32
        /// Everything that needs the chart, near and far.
        let dependents: [UInt32]
        /// They only follow its clock, so they can live without it.
        let canStay: Bool
    }

    enum Sheet: Identifiable {
        case newChart
        case edit(OpenChart)
        case addition(OpenChart)
        case newRecord
        case editRecord(Client)
        case review(Int64?)
        case export
        case aspects([Aspect])
        case details(OpenChart)
        case importNotes([SetNote])
        case profileCharts(ProfileRequest)
        case takenProfiles([TakenProfile], [TakenStyle])
        case design(ProfileDesign)

        var id: String {
            switch self {
            case .newChart: "new chart"
            case .edit(let tab): "edit \(tab.id)"
            case .addition(let tab): "addition \(tab.id)"
            case .newRecord: "new record"
            case .editRecord(let client): "record \(client.id)"
            case .review: "review"
            case .export: "export"
            case .aspects: "aspects"
            case .details(let tab): "details \(tab.id)"
            case .importNotes: "import notes"
            case .profileCharts(let request): "charts \(request.tab.id)"
            case .takenProfiles: "taken profiles"
            case .design: "design"
            }
        }
    }

    let engine: Engine
    private(set) var collections: [Collection] = []
    /// Records of every database.
    private(set) var everything: [Client] = []
    private(set) var tabs: [OpenChart] = []
    var activeID: UUID? {
        didSet { if oldValue != activeID { keepTabs() } }
    }
    /// Records in every collection whose time or changes wait for the user.
    private(set) var reviewCount = 0
    private(set) var isBusy = false

    var collectionID: Int64 = 0 {
        didSet { if oldValue != collectionID && selected?.collectionId != collectionID { selection = nil } }
    }
    /// The row chosen in the database window.
    var selection: Int64?
    var shiftUnit = TimeUnit.day
    var shiftAmount = 1
    var search = ""
    var sheet: Sheet?
    var errorText: String?
    var notice: String?
    /// A file of an older version waits for the answer whether it may be replaced.
    var oldFile: OldFile?
    var removal: Removal?
    /// Built-in ones first, the usual one before all.
    var profiles: [OpenProfile] = []
    /// The chosen style of a school. It lies over the settings of every open chart.
    var style: Style?
    var styles: [Style] = []
    var planetSets: [PlanetSet] = []
    var damagedStyles: [String] = []
    /// Files of profiles that cannot be read.
    var damagedProfiles: [String] = []
    /// Where the two texts above are shown: the window used last.
    var messageWindow = MessageWindow.main
    /// The field of the quick search in the database window has the focus.
    var isSearching = false

    /// Nil in tests: nothing is kept between launches.
    @ObservationIgnored private let tabsFile: URL?

    /// Photographs of clients. Nil in tests.
    var photos: URL? { tabsFile?.deletingLastPathComponent().appending(path: "Фотографии") }

    var planetSetsFile: URL? { tabsFile?.deletingLastPathComponent().appending(path: "Наборы планет.json") }

    let criteria: SearchModel
    @ObservationIgnored let pasteboard: NSPasteboard

    init(engine: Engine, tabsFile: URL? = nil, pasteboard: NSPasteboard = .general) throws {
        self.engine = engine
        self.pasteboard = pasteboard
        criteria = SearchModel(
            engine: engine,
            file: tabsFile?.deletingLastPathComponent().appending(path: "Последний запрос.json"))
        self.tabsFile = tabsFile
        // Read before `reload`, which writes the list of open tabs.
        let list = tabsFile.map(OpenChartList.read)
        reloadProfiles()
        reloadStyles()
        reloadPlanetSets()
        try reload()
        if let list { openTabs(list) }
    }

    static func open() throws -> AppModel {
        let folder = try AppResources.userDirectory()
        return try AppModel(
            engine: Engine(
                dataDir: AppResources.dataDirectory.path(percentEncoded: false),
                database: folder.appending(path: "asterion.sqlite").path(percentEncoded: false)),
            tabsFile: folder.appending(path: "Открытые карты.json"))
    }

    /// The engine always has at least one.
    var usualProfile: OpenProfile { profiles[0] }
    var active: OpenChart? { tabs.first { $0.id == activeID } }
    var selected: Client? { everything.first { $0.id == selection } }
    /// Records of the chosen database.
    var clients: [Client] { everything.filter { $0.collectionId == collectionID } }
    var collection: Collection? { collections.first { $0.id == collectionID } }

    /// The search looks into every database, as in Sotis.
    var nodes: [RecordNode] {
        search.isEmpty
            ? RecordNode.tree(clients, byDate: collection?.sortsByDate ?? false)
            : RecordNode.search(everything, search)
    }

    func name(ofCollection id: Int64) -> String { collections.first { $0.id == id }?.name ?? "" }

    /// New records go into the selected folder.
    private var targetFolder: Int64? {
        guard let selected, selected.collectionId == collectionID else { return nil }
        return selected.isFolder ? selected.id : selected.parentId
    }

    /// Runs an action of the user; a failure is always shown.
    @discardableResult
    func perform(_ action: () throws -> Void) -> Bool {
        do {
            try action()
            return true
        } catch {
            errorText = message(for: error)
            return false
        }
    }

    func reload() throws {
        collections = try engine.collections()
        if !collections.contains(where: { $0.id == collectionID }) {
            collectionID = collections.first?.id ?? 0
        }
        try reloadClients()
        refreshTabs()
    }

    private func reloadClients() throws {
        everything = try collections.flatMap { try engine.clients(collectionId: $0.id) }
        if selected == nil { selection = nil }
        reviewCount = reviewRecords().count
    }

    func reviewRecords() -> [Client] {
        everything.filter { !$0.isFolder && ($0.pending > 0 || $0.timeStatus.needsAnswer) }
    }

    // MARK: Open charts

    func calculate(_ tab: OpenChart) {
        guard !tab.isSet && !hasStyle(tab) else { return calculateSet(tab) }
        tab.selected.calculated = nil
        do {
            let chart: Chart
            if tab.isUnsaved, let draft = tab.draft {
                chart = try engine.draftChart(draft: draft)
            } else if let client = tab.client, client.timeStatus.allowsChart {
                // The saved moment itself, not a repeated conversion from local time.
                chart = try engine.chart(clientId: client.id)
                // The first calculation writes the ephemeris version into the record.
                let updated = try engine.client(id: client.id)
                tab.selected.client = updated
                if let index = everything.firstIndex(where: { $0.id == updated.id }) { everything[index] = updated }
            } else {
                tab.selected.state = .blocked
                tab.pairAspects = []
                return
            }
            let events = try engine.signEvents(input: chart.input, settings: chart.settings)
            tab.selected.state = .ready(chart, events)
            tab.pairAspects = chart.aspects
        } catch {
            tab.selected.state = .failed(message(for: error))
        }
    }

    func add(_ tab: OpenChart) {
        calculate(tab)
        tabs.append(tab)
        activeID = tab.id
    }

    /// Opens a record, or goes to its tab when it is open already.
    func open(_ id: Int64) {
        for tab in tabs {
            guard let member = tab.members.first(where: { $0.client?.id == id }) else { continue }
            select(member.id, in: tab)
            activeID = tab.id
            return
        }
        perform {
            let client = try engine.client(id: id)
            if !client.isFolder { add(OpenChart(client: client, profile: usualProfile)) }
        }
    }

    func openDraft(_ draft: ClientDraft, own: [SettingField]? = nil) {
        let tab = OpenChart(draft: draft, profile: usualProfile)
        tab.selected.own = own
        add(tab)
    }

    /// A chart of the present moment for the place of the active chart, or for the last place used.
    func openNow() {
        perform {
            openDraft(try draftOfNow(at: active?.draft?.place))
        }
    }

    func draftOfNow(at place: Place?) throws -> ClientDraft {
        let place =
            try place ?? engine.recentPlaces(limit: 1).first
            ?? Place(name: "Москва", latitude: 55.752_22, longitude: 37.615_56)
        let zone = engine.zoneAt(latitude: place.latitude, longitude: place.longitude) ?? "Etc/UTC"
        let jd = Date.now.timeIntervalSince1970 / 86400 + 2_440_587.5
        return ClientDraft(
            name: "", sex: .unspecified, comment: "",
            time: try engine.timeAt(jdUt: jd, zone: zone), place: place,
            settings: try engine.defaultSettings())
    }

    /// Changes only the open chart; the database waits for `writeToDatabase`.
    func change(_ tab: OpenChart, to draft: ClientDraft, own: [SettingField]? = nil) {
        guard tab.draft != draft || own != nil && tab.selected.own != own else { return }
        if tab.draft != draft { tab.selected.change(to: draft) }
        tab.selected.own = own ?? tab.selected.own
        tab.isSetChanged = tab.keepsFile
        calculate(tab)
        keepTabs()
    }

    func shift(_ direction: Int32) {
        guard let tab = active, tab.hasClock else { return }
        // A chart that follows the clock of another one moves together with it.
        let id = clock(of: tab.selectedID, in: tab)
        guard let index = tab.members.firstIndex(where: { $0.id == id }), var draft = tab.members[index].draft
        else { return }
        perform {
            draft.time = try engine.shiftTime(
                time: draft.time, unit: shiftUnit, amount: direction * Int32(clamping: shiftAmount))
            tab.members[index].change(to: draft)
            tab.isSetChanged = tab.keepsFile
            calculate(tab)
            keepTabs()
        }
    }

    /// Returns to what the database holds.
    func revert(_ tab: OpenChart) {
        guard let client = tab.client else { return }
        tab.selected.draft = ClientDraft(client)
        tab.selected.isUnsaved = false
        tab.selected.own = nil
        tab.isSetChanged = tab.keepsFile
        calculate(tab)
        keepTabs()
    }

    func writeToDatabase(_ tab: OpenChart) {
        guard let draft = tab.draft, tab.canWrite else { return }
        perform {
            let id: Int64
            if let client = tab.client {
                id = client.id
                try engine.updateClient(id: id, draft: draft)
            } else {
                id = try engine.addClient(
                    collectionId: collectionID, parentId: targetFolder, draft: draft)
            }
            tab.selected.client = try engine.client(id: id)
            tab.selected.isUnsaved = false
            calculate(tab)
            try reload()
            selection = id
        }
        keepTabs()
    }

    func close(_ tab: OpenChart) {
        guard let index = tabs.firstIndex(where: { $0.id == tab.id }) else { return }
        tabs.remove(at: index)
        if activeID == tab.id {
            activeID = tabs.indices.contains(index) ? tabs[index].id : tabs.last?.id
        }
        keepTabs()
    }

    func closeAll() {
        tabs = []
        activeID = nil
        keepTabs()
    }

    /// After a change in the database: open records show the new values, unsaved work stays.
    private func refreshTabs() {
        for tab in tabs {
            var isStale = false
            for index in tab.members.indices {
                guard let old = tab.members[index].client else { continue }
                guard let new = try? engine.client(id: old.id) else {
                    // The record is gone; the chart stays if it can live without it.
                    if !tab.members[index].isUnsaved { tab.members[index].savedMoment = old.jdUt }
                    tab.members[index].client = nil
                    tab.members[index].isUnsaved = tab.members[index].draft != nil
                    continue
                }
                tab.members[index].client = new
                if !tab.members[index].isUnsaved && new != old {
                    isStale = isStale || new.differsInChart(from: old)
                    tab.members[index].draft = ClientDraft(new)
                    tab.members[index].own = nil
                }
            }
            if isStale {
                tab.isSetChanged = tab.keepsFile
                calculate(tab)
            }
        }
        tabs.removeAll { tab in tab.members.allSatisfy { $0.client == nil && $0.draft == nil } }
        if active == nil { activeID = tabs.last?.id }
        keepTabs()
    }

    private func openTabs(_ list: OpenChartList) {
        for entry in list.entries {
            guard let tab = restore(entry) else { continue }
            if entry.set == nil { tab.selected.own = entry.own }
            if let profile = entry.profile { restore(profile, in: tab) }
            tab.hiding = entry.hiding ?? Hiding()
            tabs.append(tab)
        }
        tabs.forEach(calculate)
        activeID = tabs.indices.contains(list.active) ? tabs[list.active].id : tabs.last?.id
    }

    private func restore(_ entry: OpenChartList.Entry) -> OpenChart? {
        if let set = entry.set { return restore(set) }
        let client = entry.clientID.flatMap { try? engine.client(id: $0) }
        if let draft = entry.draft { return OpenChart(draft: draft, client: client, profile: usualProfile) }
        return client.map { OpenChart(client: $0, profile: usualProfile) }
    }

    func keepTabs() {
        guard let tabsFile else { return }
        let entries = tabs.map { tab in
            var entry = OpenChartList.Entry(profile: tab.profile.saved)
            entry.hiding = tab.hiding == Hiding() ? nil : tab.hiding
            if tab.keepsFile {
                entry.set = openList(tab)
            } else {
                entry.clientID = tab.client?.id
                entry.draft = tab.isUnsaved ? tab.draft : nil
                entry.own = tab.selected.own
            }
            return entry
        }
        let list = OpenChartList(
            entries: entries, active: tabs.firstIndex { $0.id == activeID } ?? 0)
        do {
            try list.write(tabsFile)
        } catch {
            errorText = "Список открытых карт не сохранён: \(error.localizedDescription)"
        }
    }

    // MARK: Records

    /// Writes a record from the database window and opens it.
    func save(_ draft: ClientDraft, replacing old: Int64?) -> Bool {
        perform {
            let id: Int64
            if let old {
                id = old
                try engine.updateClient(id: old, draft: draft)
            } else {
                id = try engine.addClient(
                    collectionId: collectionID, parentId: targetFolder, draft: draft)
            }
            try reload()
            selection = id
            open(id)
        }
    }

    func setComment(_ comment: String, of client: Client) {
        guard var draft = ClientDraft(client), draft.comment != comment else { return }
        draft.comment = comment
        perform {
            try engine.updateClient(id: client.id, draft: draft)
            try reload()
        }
    }

    func addFolder(named name: String) {
        perform {
            let id = try engine.addFolder(
                collectionId: collectionID, parentId: targetFolder, name: name)
            try reload()
            selection = id
        }
    }

    func rename(_ id: Int64, to name: String) {
        perform {
            try engine.rename(id: id, name: name)
            try reload()
        }
    }

    func delete(_ id: Int64) {
        perform {
            try engine.deleteClient(id: id)
            try reload()
        }
    }

    func addCollection(named name: String) {
        perform {
            let id = try engine.addCollection(name: name)
            try reload()
            collectionID = id
        }
    }

    func renameCollection(to name: String) {
        perform {
            try engine.renameCollection(id: collectionID, name: name)
            try reload()
        }
    }

    // MARK: Files

    /// Long work leaves the main thread; the engine locks its own state.
    func inBackground<T: Sendable>(
        _ work: @escaping @Sendable (Engine) throws -> T
    ) async throws -> T {
        isBusy = true
        defer { isBusy = false }
        let engine = engine
        return try await Task.detached { try work(engine) }.value
    }

    func importSotis(_ file: URL) async {
        do {
            let path = file.path(percentEncoded: false)
            let known = Set(collections.map(\.id))
            let report = try await inBackground { try $0.importSotis(file: path) }
            try reload()
            if let new = collections.first(where: { !known.contains($0.id) && $0.count > 0 }) {
                collectionID = new.id
            }
            notice = report.text
        } catch {
            errorText = message(for: error)
        }
    }

    func backup(to file: URL) async {
        do {
            let path = file.path(percentEncoded: false)
            try await inBackground { try $0.backup(file: path) }
            notice = "Копия сохранена: \(file.lastPathComponent)"
        } catch {
            errorText = message(for: error)
        }
    }

    func restore(from file: URL) async {
        do {
            let folder = try AppResources.userDirectory().appending(path: "Копии")
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            let stamp = Date.now.formatted(.iso8601.dateTimeSeparator(.space).timeSeparator(.omitted))
            let safety = folder.appending(path: "До восстановления \(stamp).asterionbackup")
            let (from, to) = (file.path(percentEncoded: false), safety.path(percentEncoded: false))
            try await inBackground { try $0.restore(file: from, safetyCopy: to) }
            // Numbers of records in the copy may belong to other people.
            closeAll()
            reloadStyles()
            selection = nil
            try reload()
            notice = "Данные восстановлены. Прежние сохранены: \(safety.path(percentEncoded: false))"
        } catch {
            errorText = message(for: error)
        }
    }
}

extension TimeStatus {
    var needsAnswer: Bool {
        switch self {
        case .unverified, .offsetLost, .needsReview, .conflict: true
        case .verified, .confirmed, .missing: false
        }
    }
}

extension ImportReport {
    var text: String {
        var lines = ["Добавлено записей: \(added)."]
        if unchanged > 0 { lines.append("Без изменений: \(unchanged).") }
        if changed > 0 { lines.append("Изменились в источнике и ждут вашего решения: \(changed).") }
        if deletedHere > 0 { lines.append("Удалены здесь раньше и не возвращены: \(deletedHere).") }
        return lines.joined(separator: "\n")
    }
}

extension Client {
    /// Calculation itself writes the version of the ephemeris into the record; that is no change.
    func differsInChart(from other: Client) -> Bool {
        ClientDraft(self) != ClientDraft(other) || jdUt != other.jdUt || timeStatus != other.timeStatus
    }
}
