import EngineBindings
import Foundation

/// Open tabs between launches, as in Sotis. The file is next to the database and never leaves it.
struct OpenChartList: Codable {
    struct Entry: Codable {
        var clientID: Int64?
        /// Only for charts with changes that are not in the database.
        var draft: ClientDraft?
    }

    var entries: [Entry] = []
    var active = 0

    static func read(_ file: URL) -> OpenChartList {
        // A lost or damaged list only means that no tabs open.
        (try? JSONDecoder().decode(OpenChartList.self, from: Data(contentsOf: file))) ?? OpenChartList()
    }

    func write(_ file: URL) throws {
        try JSONEncoder().encode(self).write(to: file, options: .atomic)
    }
}
