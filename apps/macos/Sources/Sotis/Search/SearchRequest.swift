import EngineBindings
import Foundation

/// What is asked in the search window. It is kept between launches and can be saved to a file.
struct SearchRequest: Codable, Equatable {
    var conditions: [Condition] = []
    var female = true
    var male = true
    var events = true
    var comment = ""
    /// Databases left out of the search. New ones take part at once.
    var skipped: Set<Int64> = []

    func filter(_ collections: [Collection]) -> RecordFilter {
        var sexes: [Sex] = []
        // As in Sotis, all three marks and none of them both mean everyone.
        if !(female && male && events) {
            if female { sexes.append(.female) }
            if male { sexes.append(.male) }
            if events { sexes.append(.unspecified) }
        }
        return RecordFilter(
            collections: collections.map(\.id).filter { !skipped.contains($0) }, sexes: sexes, comment: comment)
    }
}
