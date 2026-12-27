import EngineBindings

/// A record with its children, for the outline. In Sotis any record may hold others.
struct RecordNode: Identifiable, Equatable {
    let client: Client
    var children: [RecordNode]?

    var id: Int64 { client.id }

    /// Every level has its own order: by name or by date.
    static func tree(_ clients: [Client], byDate: Bool = false) -> [RecordNode] {
        let known = Set(clients.map(\.id))
        let byParent = Dictionary(grouping: clients) { c in
            c.parentId.flatMap { known.contains($0) ? $0 : nil }
        }
        func nodes(under parent: Int64?, byDate: Bool) -> [RecordNode] {
            var level = byParent[parent] ?? []
            if byDate {
                level = level.enumerated()
                    .sorted { ($0.element.jdUt ?? 0, $0.offset) < ($1.element.jdUt ?? 0, $1.offset) }
                    .map(\.element)
            }
            // Folders first; the engine has already sorted by name.
            return (level.filter(\.isFolder) + level.filter { !$0.isFolder }).map { c in
                let children = nodes(under: c.id, byDate: c.sortsByDate)
                return RecordNode(client: c, children: children.isEmpty ? nil : children)
            }
        }
        return nodes(under: nil, byDate: byDate)
    }

    /// Search by name, date and comment gives a flat list.
    static func search(_ clients: [Client], _ query: String) -> [RecordNode] {
        clients.filter { c in
            c.name.localizedStandardContains(query) || c.comment.localizedStandardContains(query)
                || (c.local.map { "\(TimeText.date($0)) \(TimeText.time($0))" }?.contains(query) ?? false)
        }
        .map { RecordNode(client: $0, children: nil) }
    }
}
