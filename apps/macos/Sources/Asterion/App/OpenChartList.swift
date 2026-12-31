import EngineBindings
import Foundation

/// Open tabs between launches, as in Sotis. The file is next to the database and never leaves it.
struct OpenChartList: Codable {
    struct Entry: Codable {
        var clientID: Int64?
        /// Only for charts with changes that are not in the database.
        var draft: ClientDraft?
        /// Only for tabs with several charts.
        var set: OpenSet?
        /// Nil for the usual profile, and in lists of older versions.
        var profile: OpenProfile.Saved?
        /// Settings of the only chart that no style changes.
        var own: [SettingField]?
        /// Nil when nothing is hidden.
        var hiding: Hiding?
    }

    /// What a tab knows about its set besides the set itself.
    struct OpenSet: Codable {
        var charts: ChartSet
        /// Records of the database behind the charts.
        var clients: [UInt32: Int64]
        var selected: UInt32
        var pair: OpenChart.Pair
        var file: URL?
        var isChanged: Bool
        /// The same for the charts of a set. Missing in lists of older versions.
        var own: [UInt32: [SettingField]]?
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
