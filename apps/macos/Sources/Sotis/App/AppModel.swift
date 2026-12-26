import EngineBindings
import Foundation
import Observation

@MainActor @Observable
final class AppModel {
    enum Sheet: Identifiable {
        case newRecord
        case edit(Client)
        case review(Int64?)

        var id: String {
            switch self {
            case .newRecord: "new"
            case .edit(let client): "edit \(client.id)"
            case .review: "review"
            }
        }
    }

    enum ChartState {
        case none
        case ready(Chart)
        case blocked
        case failed(String)
    }

    let engine: Engine
    private(set) var collections: [Collection] = []
    private(set) var clients: [Client] = []
    private(set) var chart = ChartState.none
    /// Records in every collection whose time or changes wait for the user.
    private(set) var reviewCount = 0
    private(set) var isBusy = false

    var collectionID: Int64 = 0 {
        didSet { if oldValue != collectionID { perform { try reloadClients() } } }
    }
    var selection: Int64? {
        didSet { if oldValue != selection { updateChart() } }
    }
    var search = ""
    var sheet: Sheet?
    var errorText: String?
    var notice: String?

    init(engine: Engine) throws {
        self.engine = engine
        try reload()
    }

    static func open() throws -> AppModel {
        let database = try AppResources.userDirectory().appending(path: "sotis.sqlite")
        return try AppModel(
            engine: Engine(
                dataDir: AppResources.dataDirectory.path(percentEncoded: false),
                database: database.path(percentEncoded: false)))
    }

    var selected: Client? { clients.first { $0.id == selection } }

    var nodes: [RecordNode] {
        search.isEmpty ? RecordNode.tree(clients) : RecordNode.search(clients, search)
    }

    /// New records go into the selected folder.
    private var targetFolder: Int64? { selected.flatMap { $0.isFolder ? $0.id : $0.parentId } }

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
    }

    private func reloadClients() throws {
        clients = try engine.clients(collectionId: collectionID)
        if selected == nil { selection = nil }
        reviewCount = try reviewRecords().count
        updateChart()
    }

    func reviewRecords() throws -> [Client] {
        try collections.flatMap { try engine.clients(collectionId: $0.id) }
            .filter { !$0.isFolder && ($0.pending > 0 || $0.timeStatus.needsAnswer) }
    }

    private func updateChart() {
        guard let client = selected, !client.isFolder else {
            chart = .none
            return
        }
        guard client.timeStatus.allowsChart else {
            chart = .blocked
            return
        }
        do {
            chart = .ready(try engine.chart(clientId: client.id))
            // The first calculation writes the ephemeris version into the record.
            if let index = clients.firstIndex(where: { $0.id == client.id }) {
                clients[index] = try engine.client(id: client.id)
            }
        } catch {
            chart = .failed(message(for: error))
        }
    }

    // MARK: Records

    func save(_ draft: ClientDraft, replacing id: Int64?) -> Bool {
        perform {
            if let id {
                try engine.updateClient(id: id, draft: draft)
                try reload()
            } else {
                let id = try engine.addClient(
                    collectionId: collectionID, parentId: targetFolder, draft: draft)
                try reload()
                selection = id
            }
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

    func move(_ id: Int64, to folder: Int64?) {
        perform {
            try engine.moveClient(id: id, parentId: folder)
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
    private func inBackground<T: Sendable>(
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
            let safety = folder.appending(path: "До восстановления \(stamp).sotisbackup")
            let (from, to) = (file.path(percentEncoded: false), safety.path(percentEncoded: false))
            try await inBackground { try $0.restore(file: from, safetyCopy: to) }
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
