import AppKit
import EngineBindings
import Foundation
import Testing

@testable import Asterion

/// Hiding planets and charts in the running program.
@MainActor
struct HidingTests {
    private let folder = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)

    init() throws { try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true) }

    private func model() throws -> AppModel {
        try AppModel(
            engine: Engine(
                dataDir: AppResources.dataDirectory.path(percentEncoded: false),
                database: folder.appending(path: "asterion.sqlite").path(percentEncoded: false)),
            tabsFile: folder.appending(path: "Открытые карты.json"),
            pasteboard: NSPasteboard(name: .init(UUID().uuidString)))
    }

    private func shown(_ model: AppModel, _ tab: OpenChart, where fits: (PanelContent) -> Bool) throws -> Chart {
        let panel = try #require(tab.profile.current.panels.first { fits($0.content) })
        return try #require(model.charts(of: panel, in: tab).first?.chart)
    }

    private func has(_ chart: Chart, _ body: Planet) -> Bool {
        chart.positions.contains { $0.body == body }
            || chart.aspects.contains { $0.first == .body(body) || $0.second == .body(body) }
    }

    @Test func hiddenPlanetLeavesPanelsButNotTheChart() throws {
        let model = try model()
        model.openNow()
        let tab = try #require(model.active)
        let whole = try #require(tab.chart)
        model.toggle(.pluto, inAspects: false, in: tab)
        #expect(!has(try shown(model, tab) { $0.isWheel }, .pluto))
        #expect(!has(try shown(model, tab) { $0.isAspects }, .pluto))
        #expect(tab.chart == whole)

        // The table of aspects gets a choice of its own.
        tab.hiding.inAspects = tab.hiding.objects
        model.toggle(.pluto, inAspects: true, in: tab)
        model.toggle(.sun, inAspects: true, in: tab)
        #expect(!has(try shown(model, tab) { $0.isWheel }, .pluto))
        #expect(has(try shown(model, tab) { $0.isWheel }, .sun))
        #expect(has(try shown(model, tab) { $0.isAspects }, .pluto))
        #expect(!has(try shown(model, tab) { $0.isAspects }, .sun))
        #expect(!tab.isSetChanged)
    }

    @Test func whatIsHiddenLastsUntilTheNextLaunch() throws {
        let first = try model()
        first.openNow()
        let tab = try #require(first.active)
        first.toggle(.lilith, inAspects: false, in: tab)
        var hiding = tab.hiding
        hiding.rings["0/1"] = [1]
        first.hide(hiding, in: tab)
        #expect(try model().active?.hiding == hiding)
    }

    @Test func setsOfPlanets() throws {
        let first = try model()
        first.openNow()
        let tab = try #require(first.active)
        first.hide(Hiding(objects: Set(Planet.all).subtracting([.mars, .saturn])), in: tab)
        first.savePlanetSet(" Развод ", from: tab)
        first.hide(Hiding(), in: tab)

        let next = try model()
        let restored = try #require(next.active)
        let set = try #require(next.planetSets.first)
        #expect(set.name == "Развод")
        next.show(set, in: restored)
        let chart = try shown(next, restored) { $0.isWheel }
        #expect(chart.positions.map(\.body) == [.mars, .saturn])
        next.deletePlanetSet("Развод")
        #expect(try model().planetSets.isEmpty)
    }

    @Test func theWhiteMoonIsShownWhenATableNamesIt() throws {
        let model = try model()
        model.openNow()
        let tab = try #require(model.active)
        let table = { (rows: [PairMember]) in
            ProfilePanel(
                id: 99, content: .aspects(fromCusps: false, toCusps: false, from: [], to: rows), charts: .all,
                frame: PanelFrame(side: .whole, x: 0, y: 0, width: 1, height: 1), leadsTo: nil)
        }
        let chart = { (rows: [PairMember]) in model.charts(of: table(rows), in: tab).first?.chart }
        let usual = try #require(chart([.body(.lilith)]))
        #expect(!has(usual, .selena))
        #expect(has(try #require(chart([.body(.selena)])), .selena))
    }
}
