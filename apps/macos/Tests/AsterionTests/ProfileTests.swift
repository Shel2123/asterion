import AppKit
import EngineBindings
import Foundation
import Testing

@testable import Asterion

/// Screen profiles and charts that follow the clock of others, in the running program.
@MainActor
struct ProfileTests {
    private let folder = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)

    init() throws { try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true) }

    /// The same folder again is the next launch of the program.
    private func model() throws -> AppModel {
        try AppModel(
            engine: Engine(
                dataDir: AppResources.dataDirectory.path(percentEncoded: false),
                database: folder.appending(path: "asterion.sqlite").path(percentEncoded: false)),
            tabsFile: folder.appending(path: "Открытые карты.json"),
            pasteboard: NSPasteboard(name: .init(UUID().uuidString)))
    }

    private func draft(_ name: String, day: Int8, year: Int16 = 1984) throws -> ClientDraft {
        ClientDraft(
            name: name, sex: .unspecified, comment: "",
            time: TimeChoice(
                local: Civil(year: year, month: 7, day: day, hour: 15, minute: 0, second: 0),
                zone: nil, offsetSeconds: 3 * 3600),
            place: Place(name: "Точка", latitude: 55, longitude: 37), settings: try ChartSettings.standard)
    }

    private func slot(_ group: ChartGroup, _ from: MadeFrom? = nil, _ rules: ObjectRules = .none) -> ProfileSlot {
        ProfileSlot(group: group, kind: nil, madeFrom: from, objects: rules)
    }

    private func panel(_ id: UInt32, _ content: PanelContent, _ charts: PanelCharts, leadsTo: UInt32? = nil) -> ProfilePanel {
        ProfilePanel(
            id: id, content: content, charts: charts,
            frame: PanelFrame(side: .free, x: 0, y: 0, width: 100, height: 100), leadsTo: leadsTo)
    }

    /// Birth and transit chosen by the user; a progression, a progression of it and a mean made here.
    private func profile(_ model: AppModel) throws -> OpenProfile {
        let hidesPluto = ObjectRules(
            only: [], hidden: [.body(.pluto)], noAspectsFrom: [], noAspectsTo: [], houseSystem: nil)
        let table = PanelContent.aspects(fromCusps: false, toCusps: false, from: [], to: [])
        let first = ProfileScreen(
            title: "Первый", width: 200, height: 100,
            panels: [
                panel(1, table, .own(slots: [1, 0]), leadsTo: 1), panel(2, .positions, .of(panel: 1)),
                panel(3, .title, .all), panel(4, .positions, .own(slots: [])),
            ])
        let second = ProfileScreen(
            title: "", width: 200, height: 100, panels: [panel(1, .positions, .own(slots: [3]))])
        let made = Profile(
            name: "Проба", description: "", usesOpenCharts: false,
            slots: [
                slot(.natal, nil, hidesPluto), slot(.transit),
                slot(.progression, .source(base: 0, source: 1, skip: 0)),
                slot(.progression, .source(base: 0, source: 2, skip: 0)), slot(.mean, .members(slots: [0, 1])),
            ],
            screens: [first, second])
        try model.engine.saveProfile(profile: made)
        model.reloadProfiles()
        return try #require(model.profiles.first { $0.origin == .own })
    }

    private func openTab(_ model: AppModel) throws -> OpenChart {
        model.openDraft(try draft("Рождение", day: 15))
        let tab = try #require(model.active)
        let orbs = model.engine.crossOrbs(kind: .transit)
        model.put(ChartLink(kind: .transit, bases: [1], crossOrbs: orbs), try draft("Событие", day: 1, year: 2020), in: tab)
        return tab
    }

    @Test func aTabStartsWithTheUsualProfile() throws {
        let model = try model()
        let tab = try openTab(model)
        #expect(tab.profile.profile.name == "Хорар" && tab.profile.profile.usesOpenCharts)
        let table = try #require(tab.profile.current.panels.first { $0.content == .positions })
        #expect(model.charts(of: table, in: tab).map(\.id) == [2, 1])
        model.select(1, in: tab)
        #expect(model.charts(of: table, in: tab).map(\.id) == [1, 2])
    }

    @Test func everyPanelShowsTheChartsOfTheProfile() throws {
        let model = try model()
        let tab = try openTab(model)
        model.choose(try profile(model), in: tab)
        #expect(model.errorText == nil && model.sheet == nil)
        #expect(tab.profile.slots == [1, 2, 3, 4, 5] && tab.profile.made == [3, 4, 5])
        #expect(tab.members.allSatisfy { $0.chart != nil })
        let ids = { (index: Int) in model.charts(of: tab.profile.current.panels[index], in: tab).map(\.id) }
        #expect(ids(0) == [2, 1] && ids(1) == [2, 1] && ids(2) == [1, 2, 3, 4, 5] && ids(3).isEmpty)

        // The birth hides Pluto, the transit does not.
        let shown = model.charts(of: tab.profile.current.panels[0], in: tab)
        let hasPluto = shown.map { $0.chart?.positions.contains { $0.body == .pluto } }
        #expect(hasPluto == [true, false])
        #expect(!model.aspects(from: shown[0], to: shown[1]).contains { $0.second == .body(.pluto) })

        model.showScreen(1, in: tab)
        #expect(ids(0) == [4])
        model.showScreen(7, in: tab)
        #expect(tab.profile.screen == 1 && tab.profile.profile.screenTitle(1) == "Экран 2")
    }

    @Test func madeChartsLeaveWithTheirProfile() throws {
        let model = try model()
        let tab = try openTab(model)
        let profile = try profile(model)
        model.choose(profile, in: tab)
        model.choose(model.usualProfile, in: tab)
        #expect(tab.members.map(\.id) == [1, 2] && tab.profile.made.isEmpty)
        // The numbers of the charts that are gone are not given again.
        model.choose(profile, in: tab)
        #expect(tab.profile.made == [6, 7, 8])
        // The user's chart rests on a made one, so that one stays, with the chart it follows.
        let orbs = model.engine.crossOrbs(kind: .rudhyar)
        model.put(ChartLink(kind: .rudhyar, bases: [7], crossOrbs: orbs), try draft("Моя", day: 2, year: 2021), in: tab)
        model.choose(model.usualProfile, in: tab)
        #expect(tab.members.map(\.id) == [1, 2, 6, 7, 9])
        #expect(tab.members.allSatisfy { $0.chart != nil })
    }

    @Test func missingChartsAreAskedFor() throws {
        let model = try model()
        model.openDraft(try draft("Рождение", day: 15))
        let tab = try #require(model.active)
        let profile = try profile(model)
        model.choose(profile, in: tab)
        guard case .profileCharts(let request)? = model.sheet else { throw CocoaError(.featureUnsupported) }
        #expect(tab.members.count == 1 && tab.profile.profile.usesOpenCharts)
        #expect(model.fitting(profile.profile, in: tab) == [1, nil])
        try model.apply(request.profile, [.member(1), .now], in: tab)
        #expect(tab.members.map(\.kind).prefix(2) == [.natal, .transit])
        #expect(tab.member(tab.profile.slots[1])?.bases == [1] && tab.members.count == 5)
        // Closing would lose the birth that was never written.
        #expect(tab.isLost)
    }

    @Test func aProfileAndItsScreenSurviveTheNextLaunch() throws {
        let first = try model()
        let tab = try openTab(first)
        first.choose(try profile(first), in: tab)
        first.showScreen(1, in: tab)
        let numbers = tab.members.map(\.chart)

        let second = try model()
        let restored = try #require(second.active)
        #expect(restored.profile == tab.profile && restored.panelSlots == tab.panelSlots)
        #expect(restored.members.map(\.chart) == numbers)

        // Without its file the tab opens as usual and loses no chart.
        try second.engine.deleteProfile(name: "Проба")
        let third = try model()
        #expect(third.active?.profile.profile.name == "Хорар" && third.active?.members.count == 5)
    }

    // MARK: Charts that follow a clock

    /// The transit is the source of the first progression, which is the source of the second.
    @Test func aChainFollowsItsFirstChartThroughTheFileAndTheNextLaunch() throws {
        let first = try model()
        let tab = try openTab(first)
        first.choose(try profile(first), in: tab)
        #expect(tab.member(3)?.source == 2 && tab.member(4)?.source == 3)
        let file = folder.appending(path: "Цепочка.asterion")
        first.saveSet(tab, to: file)
        first.closeAll()
        first.openSet(file)
        let opened = try #require(first.active)
        #expect(opened.member(4)?.source == 3)

        let before = try #require(opened.member(4)?.chart)
        first.select(2, in: opened)
        first.shiftUnit = .month
        first.shift(1)
        #expect([2, 3, 4].allSatisfy { opened.member($0)?.draft?.time.local.month == 8 })
        #expect(opened.member(1)?.draft?.time.local.month == 7 && opened.member(4)?.chart != before)

        // Moving the last one moves the clock they share; the order of the rings changes nothing.
        first.select(4, in: opened)
        first.moveRing(4, by: -1, in: opened)
        first.shift(1)
        #expect([2, 3, 4].allSatisfy { opened.member($0)?.draft?.time.local.month == 9 })
        first.openNow()
        first.close(try #require(first.active))
        let numbers = opened.members.map(\.chart)

        let second = try model()
        let restored = try #require(second.active)
        #expect(restored.members.map(\.chart) == numbers && restored.member(4)?.source == 3)
    }

    @Test func timeEnteredByHandCutsTheLink() throws {
        let model = try model()
        let tab = try openTab(model)
        model.choose(try profile(model), in: tab)
        let member = try #require(tab.member(3))
        var link = ChartLink(id: 3, kind: member.kind, bases: member.bases, crossOrbs: try #require(member.crossOrbs))
        // Another place keeps the clock and the link.
        var data = try #require(member.draft)
        data.place = Place(name: "Другая", latitude: 10, longitude: 20)
        model.put(link, data, in: tab)
        #expect(tab.member(3)?.source == 2 && tab.member(3)?.draft?.place.name == "Другая")
        link.kind = .rudhyar
        data.time.local.day = 9
        model.put(link, data, in: tab)
        #expect(tab.member(3)?.source == nil && tab.member(4)?.draft?.time.local.day == 9)
        #expect(tab.member(2)?.draft?.time.local.day == 1)
    }

    @Test func theSourceAsksBeforeItLeaves() throws {
        let model = try model()
        let tab = try openTab(model)
        model.choose(try profile(model), in: tab)
        // The mean is based on the transit, so the only way is to remove both.
        model.remove(2, from: tab)
        #expect(model.removal?.canStay == false && tab.members.count == 5)

        model.remove(3, from: tab)
        let removal = try #require(model.removal)
        #expect(removal.canStay && removal.dependents == [4])
        model.finishRemoval(removal, keepingDependents: true)
        #expect(tab.member(3) == nil && tab.member(4)?.source == nil && tab.member(4)?.chart != nil)

        model.remove(2, from: tab)
        model.finishRemoval(try #require(model.removal), keepingDependents: false)
        #expect(tab.members.map(\.id) == [1, 4])
    }

    /// A set may come with broken links from a file. The rest of it opens.
    @Test func brokenLinksStopOnlyTheirCharts() throws {
        let model = try model()
        let tab = try openTab(model)
        model.choose(try profile(model), in: tab)
        var charts = model.drafts(of: tab)
        charts[2].source = 4
        charts[4].bases = [1, 77]
        let file = folder.appending(path: "Битый.asterion")
        try model.engine.saveSet(set: ChartSet(charts: charts), file: file.path(percentEncoded: false))
        model.openSet(file)
        let opened = try #require(model.active)
        #expect(opened.members.map { $0.chart != nil } == [true, true, false, false, false])
        guard case .failed(let circle)? = opened.member(3)?.state, case .failed(let missing)? = opened.member(5)?.state
        else { throw CocoaError(.featureUnsupported) }
        #expect(circle.contains("по кругу") && missing.contains("нет карты"))
        #expect(model.drafts(of: opened) == charts)
    }

    @Test func panelsStretchWithTheWindow() {
        let screen = ProfileScreen(title: "", width: 200, height: 100, panels: [])
        let placement = PanelPlacement(screen: screen, size: CGSize(width: 400, height: 300))
        let frame = { (side: PanelSide) in
            placement.frame(
                ProfilePanel(
                    id: 1, content: .positions, charts: .all,
                    frame: PanelFrame(side: side, x: 10, y: 20, width: 50, height: 30), leadsTo: nil))
        }
        #expect(frame(.free) == CGRect(x: 20, y: 60, width: 100, height: 90))
        #expect(frame(.right) == CGRect(x: 300, y: 0, width: 100, height: 300))
        // A panel past the edge of the screen shrinks everything until it is seen.
        let far = panel(1, .positions, .all)
        var wide = far
        wide.frame.width = 400
        let shrunk = PanelPlacement(
            screen: ProfileScreen(title: "", width: 200, height: 100, panels: [far, wide]), size: CGSize(width: 400, height: 300))
        #expect(shrunk.frame(wide).maxX == 400 && shrunk.frame(far).width == 100)
        #expect(frame(.whole) == CGRect(x: 0, y: 0, width: 400, height: 300))
    }
}
