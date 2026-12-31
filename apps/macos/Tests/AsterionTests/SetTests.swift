import AppKit
import EngineBindings
import Foundation
import PDFKit
import SwiftUI
import Testing

@testable import Asterion

@MainActor
struct SetTests {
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

    private func draft(_ model: AppModel, _ name: String, _ date: String, _ time: String) throws -> ClientDraft {
        let local = try #require(TimeText.civil(date: date, time: time))
        guard case .unique(let moment) = try model.engine.resolveLocal(zone: "Europe/Moscow", local: local) else {
            throw CocoaError(.formatting)
        }
        return ClientDraft(
            name: name, sex: .unspecified, comment: "",
            time: TimeChoice(local: local, zone: "Europe/Moscow", offsetSeconds: moment.offsetSeconds),
            place: Place(name: "Москва", latitude: 55.752_22, longitude: 37.615_56),
            settings: try ChartSettings.standard)
    }

    @discardableResult
    private func add(
        _ model: AppModel, _ kind: ChartKind, on bases: [UInt32], _ name: String, _ date: String, to tab: OpenChart
    ) throws -> UInt32 {
        var data = try draft(model, name, date, "14:00")
        data.settings.orbs = model.engine.innerOrbs(kind: kind)
        model.put(ChartLink(kind: kind, bases: bases, crossOrbs: model.engine.crossOrbs(kind: kind)), data, in: tab)
        return tab.selectedID
    }

    /// Birth 1, solar return 2, progression 3 of the solar return.
    private func chain(_ model: AppModel) throws -> OpenChart {
        model.openDraft(try draft(model, "Рождение", "15.07.1984", "15:00"))
        let tab = try #require(model.active)
        try add(model, .return(planet: .sun, skip: 0), on: [1], "Соляр", "15.07.2024", to: tab)
        try add(model, .rudhyar, on: [2], "Прогрессия", "21.06.2006", to: tab)
        return tab
    }

    private func jd(_ tab: OpenChart, _ id: UInt32) throws -> Double {
        try #require(tab.member(id)?.chart).input.jdUt
    }

    @Test func anEditGoesThroughTheWholeChain() throws {
        let model = try model()
        let tab = try chain(model)
        #expect(tab.members.map(\.id) == [1, 2, 3] && tab.members.allSatisfy { $0.chart != nil })
        #expect(tab.pair == OpenChart.Pair(first: 3, second: 2))
        let before = try (jd(tab, 2), jd(tab, 3))
        model.select(1, in: tab)
        model.shiftUnit = .day
        model.shift(1)
        #expect(try abs(jd(tab, 2) - before.0) > 0.9)
        #expect(try jd(tab, 3) != before.1)

        // Before the first return there is no solar chart, and no old numbers either.
        model.select(2, in: tab)
        var early = try #require(tab.draft)
        early.time = try draft(model, "", "15.10.1984", "12:00").time
        model.change(tab, to: early)
        #expect(tab.member(2)?.chart == nil && tab.member(3)?.chart == nil && tab.member(1)?.chart != nil)
        guard case .failed(let text)? = tab.member(3)?.state else { throw CocoaError(.featureUnsupported) }
        #expect(text.contains("«Соляр»") && text.contains("1985"))
        #expect(tab.pairAspects.isEmpty)
    }

    @Test func ringsMoveWithoutChangingNumbers() throws {
        let model = try model()
        let tab = try chain(model)
        let (aspects, moment) = (tab.pairAspects, try jd(tab, 3))
        #expect(!aspects.isEmpty)
        model.moveRing(3, by: -1, in: tab)
        model.moveRing(3, by: -1, in: tab)
        model.moveRing(3, by: -1, in: tab)
        #expect(tab.members.map(\.id) == [3, 1, 2])
        model.calculate(tab)
        #expect(tab.pairAspects == aspects)
        #expect(try jd(tab, 3) == moment)
    }

    @Test func aBaseChartIsRemovedOnlyWithWhatRestsOnIt() throws {
        let model = try model()
        let tab = try chain(model)
        model.remove(1, from: tab)
        #expect(tab.members.count == 3)
        let names = [2, 3].compactMap { tab.member($0)?.listTitle }.map { "«\($0)»" }.joined(separator: ", ")
        let removal = try #require(model.removal)
        #expect(model.names(removal) == names && !removal.canStay)
        #expect(try model.engine.possibleBases(charts: model.drafts(of: tab), id: 2) == [1])
        #expect(try model.engine.possibleBases(charts: model.drafts(of: tab), id: 1).isEmpty)

        model.remove(3, from: tab)
        #expect(tab.members.map(\.id) == [1, 2])
        // The number of a removed chart is not given again.
        #expect(try add(model, .transit, on: [1], "", "15.07.2024", to: tab) == 4)
        model.remove(4, from: tab)
        model.remove(2, from: tab)
        #expect(!tab.isSet && tab.chart != nil)
    }

    @Test func unnamedChartsOfOneKindAreToldApart() throws {
        let model = try model()
        model.openDraft(try draft(model, "Рождение", "15.07.1984", "15:00"))
        let tab = try #require(model.active)
        try add(model, .transit, on: [1], "", "15.07.2024", to: tab)
        try add(model, .transit, on: [1], "", "16.07.2024", to: tab)
        #expect(Set(tab.members.map(\.listTitle)).count == 3)
        #expect(tab.members[0].listTitle == "Рождение")
        model.remove(1, from: tab)
        #expect(model.names(try #require(model.removal)).contains(tab.members[2].listTitle))
    }

    @Test func aCompositeFollowsBothCharts() throws {
        let model = try model()
        model.openDraft(try draft(model, "Первая", "15.07.1984", "15:00"))
        let tab = try #require(model.active)
        try add(model, .natal, on: [], "Вторая", "21.06.2006", to: tab)
        #expect(tab.pair == OpenChart.Pair(first: 2, second: 1))
        let composite = try add(model, .composite, on: [1, 2], "", "15.07.2024", to: tab)
        #expect(!tab.hasClock && tab.title == "Композит")
        for id: UInt32 in [1, 2] {
            let before = try #require(tab.member(composite)?.chart).positions[0].longitude
            model.select(id, in: tab)
            model.shiftUnit = .month
            model.shift(1)
            #expect(try #require(tab.member(composite)?.chart).positions[0].longitude != before)
        }
    }

    /// Moscow, 15.07.2024 14:00 is 11:00 UTC and 21.06.2006 14:00 is 10:00 UTC, whatever happens to the set.
    @Test func timeSurvivesTheFileAndTheNextLaunch() throws {
        let file = folder.appending(path: "Набор.asterion")
        func check(_ model: AppModel, _ tab: OpenChart) throws {
            for (id, offset, hour) in [(UInt32(2), Int32(3 * 3600), 11), (3, 4 * 3600, 10)] {
                let member = try #require(tab.member(id))
                let time = try #require(member.draft?.time)
                #expect(time.local.hour == 14 && time.offsetSeconds == offset)
                let moment = try model.engine.moment(local: time.local, offsetSeconds: time.offsetSeconds)
                #expect(try model.engine.civil(moment: Moment(jdUt: moment.jdUt, offsetSeconds: 0)).hour == hour)
            }
        }
        let first = try model()
        let tab = try chain(first)
        first.moveRing(3, by: -1, in: tab)
        try check(first, tab)
        first.saveSet(tab, to: file)
        #expect(first.errorText == nil && !tab.isLost)
        let charts = first.drafts(of: tab)
        let numbers = tab.members.map(\.chart)

        let second = try model()
        let restored = try #require(second.active)
        #expect(second.drafts(of: restored) == charts && restored.pair == tab.pair && restored.file == file)
        #expect(restored.selectedID == tab.selectedID && !restored.isLost)
        #expect(restored.members.map(\.chart) == numbers)
        try check(second, restored)
        second.closeAll()

        second.openSet(file)
        let opened = try #require(second.active)
        #expect(second.drafts(of: opened) == charts && opened.members.map(\.chart) == numbers)
        try check(second, opened)
        second.openSet(file)
        #expect(second.tabs.count == 1)
    }

    @Test func aRecordOfTheDatabaseStaysLinked() throws {
        let model = try model()
        let id = try model.engine.addClient(
            collectionId: model.collectionID, parentId: nil, draft: draft(model, "Запись", "15.07.1984", "15:00"))
        try model.reload()
        model.open(id)
        let tab = try #require(model.active)
        try add(model, .transit, on: [1], "", "15.07.2024", to: tab)
        #expect(!tab.canWrite)
        let before = tab.pairAspects
        model.select(1, in: tab)
        #expect(!tab.isUnsaved)
        try model.engine.updateClient(id: id, draft: draft(model, "Запись", "15.07.1985", "15:00"))
        try model.reload()
        #expect(tab.draft?.time.local.year == 1985 && tab.pairAspects != before)

        let next = try self.model()
        #expect(next.active?.member(1)?.client?.id == id && next.active?.member(1)?.isUnsaved == false)
        try next.engine.deleteClient(id: id)
        try next.reload()
        #expect(next.active?.members.count == 2 && next.active?.member(1)?.chart != nil)
    }

    @Test func anotherReturnCanBeChosen() throws {
        let model = try model()
        model.openDraft(try draft(model, "Рождение", "15.07.1984", "15:00"))
        let tab = try #require(model.active)
        let id = try add(model, .return(planet: .sun, skip: 0), on: [1], "", "01.03.2024", to: tab)
        let last = try jd(tab, id)
        let returns = tab.selected.returns
        #expect(returns.map(\.skip) == [-1, 0, 1, 2] && returns[1].number == 39)
        #expect(abs(returns[1].jdUt - last) < 1e-6)
        model.choose(returns[2], in: tab)
        #expect(try abs(jd(tab, id) - returns[2].jdUt) < 1e-6)
        #expect(tab.selected.moment?.contains("2024") == true)
    }

    @Test func aSetIsPrinted() throws {
        let model = try model()
        let tab = try chain(model)
        guard case .ready(let chart, let events) = tab.state else { throw CocoaError(.featureUnsupported) }
        let report = ReportPages(engine: model.engine, tab: tab, chart: chart, events: events, equalHouses: true)
        let document = try #require(PDFDocument(data: try ReportRenderer.pdf(report)))
        #expect(document.pageCount >= 5)
        // PDFKit reads the Cyrillic "к" of the system font as the letter kra.
        let text = try #require(document.string).replacing("\u{138}", with: "к").filter { !$0.isWhitespace }
        #expect(text.contains("Рождение") && text.contains("Опорнаякарта:Соляр"))
    }

    @Test func aChartKeepsItsOrbsInTheFile() throws {
        let model = try model()
        let tab = try chain(model)
        let member = try #require(tab.member(2))
        var orbs = try #require(member.crossOrbs)
        #expect(orbs.name == "Solar (maa)" && member.draft?.settings.orbs.name == "Natal (maa)")
        orbs.aspects[0].applying[0] = 3.5
        model.put(
            ChartLink(id: 2, kind: member.kind, bases: [1], crossOrbs: orbs), try #require(member.draft), in: tab)
        let file = folder.appending(path: "Орбисы.asterion")
        model.saveSet(tab, to: file)
        let saved = try model.engine.openSet(file: file.path(percentEncoded: false))
        #expect(saved.charts[1].crossOrbs == orbs)
    }
}
