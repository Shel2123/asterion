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
        for client in model.clients where !client.isFolder { model.open(client.id) }
        model.openNow()
        for (index, tab) in model.tabs.enumerated() {
            model.activeID = tab.id
            try await shoot(MainView(model: model), CGSize(width: 1440, height: 830), "main-\(index)", in: folder)
            try await shoot(
                MainView(model: model), CGSize(width: 1180, height: 700), "main-small-\(index)", in: folder)
        }
        model.activeID = model.tabs.first { $0.title.contains("Sotis") }?.id
        let tab = try #require(model.active)
        let chart = try #require(tab.chart)
        let client = try #require(tab.client)
        try await shoot(DatabaseView(model: model), CGSize(width: 1040, height: 640), "database", in: folder)
        try await shoot(AspectsTable(chart: chart), CGSize(width: 520, height: 820), "aspects", in: folder)
        try await shoot(DetailsForm(tab: tab), CGSize(width: 520, height: 820), "details", in: folder)
        try await shoot(
            EditorView(model: model, target: .chart(tab)), CGSize(width: 640, height: 700), "editor", in: folder)
        let form = try RecordForm(engine: model.engine, client: nil)
        try await shoot(
            Form { CityField(engine: model.engine, form: form) }.formStyle(.grouped)
                .task {
                    try? await Task.sleep(for: .milliseconds(100))
                    // The search runs only on a change, and the form is drawn twice.
                    form.placeName = form.placeName == "москва" ? "Москва" : "москва"
                },
            CGSize(width: 600, height: 330), "cities", in: folder)
        try await shoot(
            CalculationForm(settings: .constant(client.settings)), CGSize(width: 640, height: 700), "settings",
            in: folder)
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
