import AppKit
import EngineBindings
import SwiftUI
import Testing

@testable import Sotis

/// Draws every screen into files to look at them. Runs only when SOTIS_SHOTS names a folder with
/// demo data: `task mac:shots`.
@MainActor
struct ScreenshotTests {
    private nonisolated static let folder = ProcessInfo.processInfo.environment["SOTIS_SHOTS"]

    @Test(.enabled(if: folder != nil))
    func everyScreen() async throws {
        let folder = URL(filePath: try #require(Self.folder))
        let model = try AppModel(
            engine: Engine(
                dataDir: AppResources.dataDirectory.path(percentEncoded: false),
                database: folder.appending(path: "sotis.sqlite").path(percentEncoded: false)))
        let size = CGSize(width: 1280, height: 820)

        for client in model.clients where !client.isFolder {
            model.selection = client.id
            guard case .ready(let chart) = model.chart else { continue }
            try await shoot(MainView(model: model), size, "main-\(client.id)", in: folder)
            guard client.parentId == nil else { continue }
            try await shoot(AspectsTable(chart: chart), CGSize(width: 440, height: 820), "aspects", in: folder)
            try await shoot(DignitiesTable(chart: chart), CGSize(width: 440, height: 420), "dignities", in: folder)
            try await shoot(PointsTable(chart: chart), CGSize(width: 440, height: 820), "points", in: folder)
            try await shoot(PlaceTab(client: client, chart: chart), CGSize(width: 440, height: 820), "place", in: folder)
            try await shoot(EditorView(model: model, client: client), CGSize(width: 640, height: 700), "editor", in: folder)
            try await shoot(
                CalculationForm(settings: .constant(client.settings)), CGSize(width: 640, height: 700),
                "settings", in: folder)
        }
        for client in try model.reviewRecords() where [.offsetLost, .conflict].contains(client.timeStatus) {
            try await shoot(
                ReviewView(model: model, first: client.id), CGSize(width: 860, height: 600),
                "review-\(client.id)", in: folder)
        }
    }

    private func shoot(_ view: some View, _ size: CGSize, _ name: String, in folder: URL) async throws {
        for (suffix, appearance) in [("light", NSAppearance.Name.aqua), ("dark", .darkAqua)] {
            let window = NSWindow(
                contentRect: CGRect(origin: .zero, size: size), styleMask: [.titled],
                backing: .buffered, defer: false)
            window.isReleasedWhenClosed = false
            window.appearance = NSAppearance(named: appearance)
            let host = NSHostingView(rootView: view.frame(width: size.width, height: size.height))
            window.contentView = host
            window.orderBack(nil)
            try await Task.sleep(for: .milliseconds(700))
            let capture = Process()
            capture.executableURL = URL(filePath: "/usr/sbin/screencapture")
            capture.arguments = [
                "-x", "-o", "-l\(window.windowNumber)",
                folder.appending(path: "\(name)-\(suffix).png").path(percentEncoded: false),
            ]
            try capture.run()
            while capture.isRunning { try await Task.sleep(for: .milliseconds(20)) }
            #expect(capture.terminationStatus == 0)
            window.close()
        }
    }
}
