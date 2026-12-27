import AppKit
import EngineBindings

/// Moving, copying and exchanging records.
extension AppModel {
    func cut(_ client: Client) { putOnPasteboard(client, isCut: true) }
    func copy(_ client: Client) { putOnPasteboard(client, isCut: false) }

    private func putOnPasteboard(_ client: Client, isCut: Bool) {
        perform { try RecordClipboard(record: client.id, isCut: isCut).write(pasteboard) }
    }

    /// Puts the record from the pasteboard into `parent` of the chosen database.
    func paste(into parent: Int64?) {
        guard let clipboard = RecordClipboard.read(pasteboard) else { return }
        let id = clipboard.record
        if clipboard.isCut {
            // A second paste of the same record would only move it again.
            if move(id, to: collectionID, parent: parent) { pasteboard.clearContents() }
        } else {
            perform {
                let new = try engine.copyClient(id: id, collectionId: collectionID, parentId: parent)
                try reload()
                selection = new
            }
        }
    }

    /// Where ⌘V puts a record: into the selected folder, or beside the selected record.
    func pasteAtSelection() {
        guard let selected, selected.collectionId == collectionID else { return paste(into: nil) }
        paste(into: selected.isFolder ? selected.id : selected.parentId)
    }

    @discardableResult
    func move(_ id: Int64, to collection: Int64, parent: Int64?) -> Bool {
        perform {
            try engine.moveClient(id: id, collectionId: collection, parentId: parent)
            collectionID = collection
            try reload()
            selection = id
        }
    }

    func makeDatabase(of folder: Client) {
        perform {
            let id = try engine.folderToCollection(id: folder.id)
            try reload()
            collectionID = id
        }
    }

    /// Order of the level that holds `client`; without one, of the first level.
    func sortLevel(of client: Client?, byDate: Bool) {
        perform {
            try engine.sortLevel(
                collectionId: client?.collectionId ?? collectionID, parentId: client?.parentId, byDate: byDate)
            try reload()
        }
    }

    func levelGoesByDate(_ client: Client?) -> Bool {
        if let parent = client?.parentId { return everything.first { $0.id == parent }?.sortsByDate ?? false }
        return collections.first { $0.id == client?.collectionId ?? collectionID }?.sortsByDate ?? false
    }

    func deleteCollection(_ id: Int64) {
        perform {
            try engine.deleteCollection(id: id)
            try reload()
        }
    }

    func exportDatabases(_ ids: [Int64], to file: URL) async {
        await export(to: file) { try $0.exportCollections(ids: ids, file: $1) }
    }

    func exportFolder(_ id: Int64, to file: URL) async {
        await export(to: file) { try $0.exportFolder(id: id, file: $1) }
    }

    private func export(to file: URL, _ work: @escaping @Sendable (Engine, String) throws -> UInt32) async {
        do {
            let path = file.path(percentEncoded: false)
            let count = try await inBackground { try work($0, path) }
            notice = "Записей в файле «\(file.lastPathComponent)»: \(count). Открытие в старом Sotis не проверено."
        } catch {
            errorText = message(for: error)
        }
    }
}
