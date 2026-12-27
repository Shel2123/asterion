import AppKit

/// A record on the pasteboard. "Cut" only marks it: the record leaves its place when the paste
/// succeeds, in the same transaction.
struct RecordClipboard: Codable, Equatable {
    static let type = NSPasteboard.PasteboardType("local.asterion.record")

    var record: Int64
    var isCut: Bool

    static func read(_ pasteboard: NSPasteboard) -> RecordClipboard? {
        pasteboard.data(forType: type).flatMap { try? JSONDecoder().decode(Self.self, from: $0) }
    }

    func write(_ pasteboard: NSPasteboard) throws {
        let data = try JSONEncoder().encode(self)
        pasteboard.clearContents()
        pasteboard.setData(data, forType: Self.type)
    }
}
