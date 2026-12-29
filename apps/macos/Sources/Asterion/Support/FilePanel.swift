import AppKit
import UniformTypeIdentifiers

extension UTType {
    static let sdb = UTType(filenameExtension: "sdb") ?? .data
    static let sotisCharts = UTType(filenameExtension: "smh") ?? .data
    static let chartSet = UTType(exportedAs: "local.asterion.charts")
}

@MainActor
enum FilePanel {
    static func open(_ types: [UTType]) -> URL? {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = types
        return panel.runModal() == .OK ? panel.url : nil
    }

    /// Names come from records, so characters that a file name cannot hold are replaced.
    static func save(_ name: String, as type: UTType) -> URL? {
        let panel = NSSavePanel()
        panel.allowedContentTypes = [type]
        let clean = name.replacing(/[\/:\\]/, with: "-").trimmingCharacters(in: .whitespacesAndNewlines)
        panel.nameFieldStringValue = clean.isEmpty ? "Asterion" : String(clean.prefix(120))
        return panel.runModal() == .OK ? panel.url : nil
    }
}
