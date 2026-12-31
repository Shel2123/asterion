import AppKit
import EngineBindings
import Foundation
import Testing

@testable import Asterion

/// Making a profile of the user's own.
@MainActor
struct DesignTests {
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

    private func design(_ model: AppModel) throws -> ProfileDesign {
        guard case .design(let design) = model.sheet else { throw EngineError.BadProfile }
        return design
    }

    private func started() throws -> AppModel {
        let model = try model()
        model.openNow()
        return model
    }

    @Test func aReadyProfileIsChangedOnlyInACopy() throws {
        let model = try started()
        let tab = try #require(model.active)
        let old = model.usualProfile
        model.design(tab.profile)
        let design = try design(model)
        let panel = try #require(design.current.panels.first)
        design.panelID = panel.id
        try design.removePanel()
        #expect(design.panelID == nil)
        #expect(model.save(design))
        #expect(model.usualProfile == old)
        #expect(tab.profile.origin == .own)
        #expect(tab.profile.profile.name == "\(old.profile.name), свой")
        #expect(tab.profile.current.panels.count == old.current.panels.count - 1)

        // A second copy gets a name of its own, and another profile's name is refused.
        model.design(old)
        let second = try self.design(model)
        #expect(second.profile.name == "\(old.profile.name), свой 2")
        second.change { $0.name = tab.profile.profile.name.uppercased() }
        #expect(!model.save(second))
        #expect(model.errorText != nil)
    }

    @Test func undoAndRedo() throws {
        let model = try started()
        model.designNew()
        let design = try design(model)
        let empty = design.profile
        try design.add(.positions)
        try design.addScreen()
        #expect(design.screen == 1)
        let full = design.profile
        design.undo()
        #expect(design.screen == 0)
        design.undo()
        #expect(design.profile == empty)
        #expect(design.panelID == nil)
        design.redo()
        design.redo()
        #expect(design.profile == full)
    }

    @Test func aNewScreenGetsAFreeName() throws {
        let model = try started()
        model.designNew()
        let design = try design(model)
        try design.addScreen()
        try design.moveScreen(by: -1)
        #expect(design.profile.screens.map(\.title) == ["Экран 2", "Экран 1"])
        design.show(1)
        try design.removeScreen()
        try design.addScreen()
        let titles = design.profile.screens.indices.map(design.profile.screenTitle)
        #expect(Set(titles).count == titles.count)
    }

    @Test func aProfileWithChartsOfItsOwnShowsThem() throws {
        let model = try started()
        let tab = try #require(model.active)
        model.designNew()
        let design = try design(model)
        design.change { $0.usesOpenCharts = false }
        let direction = ChartKind.direction(degrees: 1, period: .tropicalYear)
        let slot = ProfileSlot(
            group: .direction, kind: direction, madeFrom: .source(base: 0, source: 0, skip: 0), objects: .none)
        try design.apply(.addSlot(slot: slot))
        try design.add(PanelContent.choices[0])
        #expect(design.panel?.charts == .own(slots: [0, 1]))
        #expect(model.save(design))
        #expect(tab.members.map(\.kind) == [.natal, direction])
        let panel = try #require(tab.profile.current.panels.first)
        #expect(model.charts(of: panel, in: tab).count == 2)

        // Renaming moves the file and the tab goes along.
        model.design(tab.profile)
        let renamed = try self.design(model)
        renamed.change { $0.name = "Дирекции" }
        #expect(model.save(renamed))
        #expect(model.profiles.filter { $0.origin == .own }.map(\.profile.name) == ["Дирекции"])
        #expect(tab.profile.profile.name == "Дирекции")
        #expect(tab.members.count == 2)
        #expect(try self.model().active?.profile.profile.name == "Дирекции")

        model.delete(tab.profile)
        #expect(tab.profile == model.usualProfile)
        #expect(!model.profiles.contains { $0.origin == .own })
    }

    @Test func panelsStickToEachOther() {
        let lines = [CGRect(x: 0, y: 0, width: 500, height: 300), CGRect(x: 100, y: 100, width: 100, height: 100)]
        let moved = CGRect(x: 204, y: 160, width: 50, height: 43).moved(to: lines)
        #expect(moved == CGRect(x: 200, y: 157, width: 50, height: 43))
        let far = CGRect(x: 230, y: 230, width: 50, height: 30)
        #expect(far.moved(to: lines) == far)
        let stretched = CGRect(x: 230, y: 230, width: 266, height: 60).stretched(to: lines)
        #expect(stretched == CGRect(x: 230, y: 230, width: 270, height: 60))
    }

    @Test func placesOnTheCanvasBecomeFrames() throws {
        let screen = try #require(model().usualProfile.profile.screens.first)
        let placement = PanelPlacement(screen: screen, size: CGSize(width: 675, height: 380))
        for panel in screen.panels {
            let frame = placement.frame(at: placement.frame(panel))
            #expect(abs(frame.x - panel.frame.x) < 1e-9 && abs(frame.width - panel.frame.width) < 1e-9)
            #expect(abs(frame.y - panel.frame.y) < 1e-9 && abs(frame.height - panel.frame.height) < 1e-9)
        }
    }
}
