import AppKit
import EngineBindings
import SwiftUI
import Testing

@testable import Asterion

/// Draws every screen into files to look at them. Runs only when ASTERION_SHOTS names a folder with
/// demo data: `task mac:shots`.
@MainActor
struct ScreenshotTests {
    private nonisolated static let folder = ProcessInfo.processInfo.environment["ASTERION_SHOTS"]

    @Test(.enabled(if: folder != nil))
    func everyScreen() async throws {
        let folder = URL(filePath: try #require(Self.folder))
        let model = try AppModel(
            engine: Engine(
                dataDir: AppResources.dataDirectory.path(percentEncoded: false),
                database: folder.appending(path: "asterion.sqlite").path(percentEncoded: false)))
        for client in model.clients where !client.isFolder { model.open(client.id) }
        model.openNow()
        for (index, tab) in model.tabs.enumerated() {
            model.activeID = tab.id
            try await shoot(MainView(model: model), CGSize(width: 1440, height: 830), "main-\(index)", in: folder)
            try await shoot(
                MainView(model: model), CGSize(width: 1180, height: 700), "main-small-\(index)", in: folder)
        }
        try await shootSets(model, in: folder)
        model.activeID = model.tabs.first { $0.title.contains("Sotis") }?.id
        let tab = try #require(model.active)
        let chart = try #require(tab.chart)
        let client = try #require(tab.client)
        try await shoot(DatabaseView(model: model), CGSize(width: 1040, height: 640), "database", in: folder)
        try await shoot(AspectsTable(aspects: chart.aspects), CGSize(width: 520, height: 820), "aspects", in: folder)
        try await shoot(DetailsForm(tab: tab), CGSize(width: 520, height: 820), "details", in: folder)
        try await shoot(
            EditorView(model: model, target: .chart(tab)), CGSize(width: 640, height: 700), "editor", in: folder)
        UserDefaults.standard.set("57", forKey: "significators")
        defer { UserDefaults.standard.removeObject(forKey: "significators") }
        try await shoot(HoraryView(model: model), CGSize(width: 620, height: 640), "horary", in: folder)
        try await shoot(
            AddonsView(engine: model.engine, chart: chart), CGSize(width: 620, height: 600), "addons", in: folder)
        model.criteria.request.conditions = [
            .inSign(object: .body(.sun), signs: Data([9]), absent: false),
            .aspect(first: .body(.sun), second: .body(.moon), angles: [120, 180], orb: 12, absent: true),
        ]
        await model.criteria.run(in: model.collections)
        try await shoot(
            SearchView(model: model, search: model.criteria), CGSize(width: 860, height: 640), "search", in: folder)
        for kind in ConditionDraft.Kind.allCases {
            try await shoot(
                ConditionEditor(draft: ConditionDraft(kind)) { _ in }, CGSize(width: 420, height: 380),
                "condition-\(kind)", in: folder)
        }
        try await shoot(ObjectChoice(model: model, tab: tab), CGSize(width: 300, height: 560), "objects", in: folder)
        let design = ProfileDesign(model.profiles[1], name: "Мой профиль", engine: model.engine)
        try await shoot(
            ProfileDesigner(model: model, design: design), CGSize(width: 1120, height: 680), "designer", in: folder)
        design.change { $0.usesOpenCharts = false }
        design.panelID = 2
        try await shoot(
            ProfileDesigner(model: model, design: design), CGSize(width: 1120, height: 680), "designer-panel", in: folder)
        try await shoot(ExportView(model: model), CGSize(width: 440, height: 460), "export", in: folder)
        for (index, tab) in model.tabs.enumerated() {
            guard case .ready(let chart, let events) = tab.state else { continue }
            let report = ReportPages(engine: model.engine, tab: tab, chart: chart, events: events, equalHouses: true)
            try ReportRenderer.pdf(report).write(to: folder.appending(path: "report-\(index).pdf"))
            try ReportRenderer.picture(report).write(to: folder.appending(path: "picture-\(index).png"))
        }
        model.openNow()
        try await shootKinds(model, try #require(model.active), in: folder)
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
        for client in model.reviewRecords() where [.offsetLost, .conflict].contains(client.timeStatus) {
            try await shoot(
                ReviewView(model: model, first: client.id), CGSize(width: 860, height: 600),
                "review-\(client.id)", in: folder)
        }
    }

    /// Every profile in the folder of Sotis named by SOTIS_FOLDER, on fictional charts.
    @Test(.enabled(if: folder != nil && ProcessInfo.processInfo.environment["SOTIS_FOLDER"] != nil))
    func everyProfile() async throws {
        let folder = URL(filePath: try #require(Self.folder))
        let model = try AppModel(
            engine: Engine(
                dataDir: AppResources.dataDirectory.path(percentEncoded: false),
                database: folder.appending(path: "asterion.sqlite").path(percentEncoded: false)))
        let sotis = try #require(ProcessInfo.processInfo.environment["SOTIS_FOLDER"])
        model.takeProfiles(from: URL(filePath: sotis))
        model.sheet = nil
        let births = model.clients.filter { !$0.isFolder && $0.timeStatus.allowsChart }.compactMap { ClientDraft($0) }
        for (number, profile) in model.profiles.enumerated() {
            model.closeAll()
            model.openDraft(births[0])
            let tab = try #require(model.active)
            if profile.profile.chosenSlots.count(where: { $0.group == .natal }) > 1 {
                let orbs = model.engine.crossOrbs(kind: .natal)
                model.put(ChartLink(kind: .natal, bases: [], crossOrbs: orbs), births[1], in: tab)
            }
            let choices = model.fitting(profile.profile, in: tab).map { $0.map(SlotChoice.member) ?? .now }
            try model.apply(profile, profile.profile.usesOpenCharts ? [] : choices, in: tab)
            for index in profile.profile.screens.indices {
                model.showScreen(index, in: tab)
                try await shoot(
                    MainView(model: model), CGSize(width: 1440, height: 830), "profile-\(number)-\(index)", in: folder,
                    appearances: [("light", .aqua)])
            }
        }
    }

    /// A birth with a transit, a solar return and a direction, added one by one.
    private func shootSets(_ model: AppModel, in folder: URL) async throws {
        let source = try #require(model.tabs.first { $0.chart != nil }?.draft)
        model.openDraft(source)
        let tab = try #require(model.active)
        let now = try model.engine.timeAt(jdUt: 2_461_400, zone: "Europe/Moscow")
        for (kind, name) in [
            (ChartKind.transit, "transit"), (.return(planet: .sun, skip: 0), "solar"),
            (.direction(degrees: 1, period: .tropicalYear), "direction"), (.composite, "composite"),
        ] {
            var draft = source
            (draft.name, draft.time) = ("", now)
            draft.settings.orbs = model.engine.innerOrbs(kind: kind)
            let bases: [UInt32] = kind == .composite ? [1, 2] : [1]
            model.put(ChartLink(kind: kind, bases: bases, crossOrbs: model.engine.crossOrbs(kind: kind)), draft, in: tab)
            try await shoot(MainView(model: model), CGSize(width: 1440, height: 830), "set-\(name)", in: folder)
            try await shoot(EditorView(model: model, target: .chart(tab)), CGSize(width: 640, height: 700), "link-\(name)", in: folder)
        }
        try await shoot(EditorView(model: model, target: .addition(tab)), CGSize(width: 640, height: 700), "link-new", in: folder)
        try await shoot(DetailsForm(tab: tab), CGSize(width: 520, height: 820), "set-details", in: folder)
        guard let chart = tab.chart else { return }
        let report = ReportPages(engine: model.engine, tab: tab, chart: chart, events: [], equalHouses: true)
        try ReportRenderer.pdf(report).write(to: folder.appending(path: "report-set.pdf"))
        model.close(tab)
    }

    /// The editor and the wheel of the kinds that have fields or a look of their own.
    private func shootKinds(_ model: AppModel, _ tab: OpenChart, in folder: URL) async throws {
        let kinds: [(String, ChartKind)] = [
            ("thematic", .thematic(target: .sign(sign: 9), cusp: 10)), ("eclipse", .eclipse),
            ("node", .nodeReturn(number: 1)), ("arc", .arcProgression(degrees: 1, lifeAmount: 1, lifeUnit: .tropicalYear)),
            ("antiscia", .fixedDirection(way: .antiscia)), ("baresma", .baresma(way: .sign)),
        ]
        let draft = try #require(tab.draft)
        let base = tab.members[0].id
        for (name, kind) in kinds {
            let link = ChartLink(
                kind: kind, bases: kind.leastBases == 0 ? [] : [base], crossOrbs: model.engine.crossOrbs(kind: kind))
            model.put(link, draft, in: tab)
            try await shoot(
                EditorView(model: model, target: .chart(tab)), CGSize(width: 640, height: 700), "kind-\(name)", in: folder)
        }
        for id in tab.members.dropLast().map(\.id).reversed() { model.remove(id, from: tab) }
        // Charts others rest on stay; the question about them is not for the picture.
        model.removal = nil
        try await shoot(MainView(model: model), CGSize(width: 1440, height: 830), "kind-alone", in: folder)
        try await shoot(
            EclipsePicker(engine: model.engine, year: 2024) { _ in }, CGSize(width: 400, height: 460),
            "eclipses", in: folder)
    }

    private func shoot(
        _ view: some View, _ size: CGSize, _ name: String, in folder: URL,
        appearances: [(String, NSAppearance.Name)] = [("light", .aqua), ("dark", .darkAqua)]
    ) async throws {
        for (suffix, appearance) in appearances {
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
