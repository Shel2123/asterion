import EngineBindings

/// A record with its children, for the outline. In Sotis any record may hold others.
struct RecordNode: Identifiable, Equatable {
    let client: Client
    var children: [RecordNode]?

    var id: Int64 { client.id }

    static func tree(_ clients: [Client]) -> [RecordNode] {
        let known = Set(clients.map(\.id))
        let byParent = Dictionary(grouping: clients) { c in
            c.parentId.flatMap { known.contains($0) ? $0 : nil }
        }
        func nodes(under parent: Int64?) -> [RecordNode] {
            let level = byParent[parent] ?? []
            // Folders first; the engine has already sorted by name.
            return (level.filter(\.isFolder) + level.filter { !$0.isFolder }).map { c in
                let children = nodes(under: c.id)
                return RecordNode(client: c, children: children.isEmpty ? nil : children)
            }
        }
        return nodes(under: nil)
    }

    /// Search by name, date and comment gives a flat list.
    static func search(_ clients: [Client], _ query: String) -> [RecordNode] {
        clients.filter { c in
            c.name.localizedStandardContains(query) || c.comment.localizedStandardContains(query)
                || (c.local.map(TimeText.date)?.contains(query) ?? false)
        }
        .map { RecordNode(client: $0, children: nil) }
    }
}
