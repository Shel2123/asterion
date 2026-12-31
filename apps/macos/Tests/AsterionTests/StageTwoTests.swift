import AppKit
import EngineBindings
import Foundation
import PDFKit
import SwiftUI
import Testing

@testable import Asterion

@MainActor
struct StageTwoTests {
    private func file(_ ending: String) -> URL {
        FileManager.default.temporaryDirectory.appending(path: "\(UUID().uuidString).\(ending)")
    }

    private func model(_ database: URL? = nil) throws -> AppModel {
        let database = database ?? file("sqlite")
        return try AppModel(
            engine: Engine(
                dataDir: AppResources.dataDirectory.path(percentEncoded: false),
                database: database.path(percentEncoded: false)),
            pasteboard: NSPasteboard(name: .init(UUID().uuidString)))
    }

    /// A chart in Moscow, UTC+3 without summer time.
    private func draft(_ name: String, _ date: String, _ time: String, _ sex: Sex = .unspecified) throws -> ClientDraft {
        ClientDraft(
            name: name, sex: sex, comment: "",
            time: TimeChoice(
                local: try #require(TimeText.civil(date: date, time: time)), zone: "Europe/Moscow",
                offsetSeconds: 3 * 3600),
            place: Place(name: "Москва", latitude: 55.752_22, longitude: 37.615_56),
            settings: try ChartSettings.standard)
    }

    private func add(_ model: AppModel, _ draft: ClientDraft, to parent: Int64? = nil) throws -> Int64 {
        let id = try model.engine.addClient(collectionId: model.collectionID, parentId: parent, draft: draft)
        try model.reload()
        return id
    }

    // MARK: Database

    @Test func aMessageIsShownOnlyInTheWindowInUse() throws {
        let model = try model()
        model.messageWindow = .database
        // There is no such record.
        model.delete(-1)
        #expect(model.isShown(\.errorText, in: .database))
        #expect(!model.isShown(\.errorText, in: .main))
        model.messageWindow = .main
        #expect(model.isShown(\.errorText, in: .main))
        #expect(!model.isShown(\.errorText, in: .database))
    }

    @Test func cutLeavesTheRecordUntilItIsPasted() throws {
        let model = try model()
        let first = model.collectionID
        let folder = try model.engine.addFolder(collectionId: first, parentId: nil, name: "Папка")
        let id = try add(model, draft("Внутри", "25.12.2026", "06:54:28"), to: folder)
        model.addCollection(named: "Вторая")
        let second = model.collectionID
        #expect(second != first)

        model.cut(try #require(model.everything.first { $0.id == folder }))
        #expect(model.everything.filter { $0.collectionId == first }.count == 2)
        model.paste(into: nil)
        #expect(Set(model.clients.map(\.id)) == [folder, id])
        #expect(model.everything.count == 2)
        // The cut is used up: another paste changes nothing.
        model.paste(into: nil)
        #expect(model.everything.count == 2 && model.errorText == nil)

        model.copy(try #require(model.everything.first { $0.id == folder }))
        model.collectionID = first
        model.pasteAtSelection()
        #expect(model.clients.count == 2 && model.everything.count == 4)

        // Into itself: refused, nothing is lost.
        model.cut(try #require(model.everything.first { $0.id == folder }))
        model.collectionID = second
        model.paste(into: folder)
        #expect(model.errorText != nil && model.everything.count == 4)
    }

    @Test func everyLevelHasItsOwnOrder() throws {
        let model = try model()
        let folder = try model.engine.addFolder(collectionId: model.collectionID, parentId: nil, name: "Папка")
        for (parent, prefix) in [(Int64?.none, "снаружи"), (folder, "внутри")] {
            _ = try add(model, draft("Б \(prefix)", "01.01.2000", "12:00"), to: parent)
            _ = try add(model, draft("А \(prefix)", "01.01.2020", "12:00"), to: parent)
        }
        let names = { model.nodes.map(\.client.name) }
        let inside = { model.nodes.first?.children?.map(\.client.name) }
        #expect(names() == ["Папка", "А снаружи", "Б снаружи"])
        let member = try #require(model.clients.first { $0.name == "А внутри" })
        model.sortLevel(of: member, byDate: true)
        #expect(names() == ["Папка", "А снаружи", "Б снаружи"])
        #expect(inside() == ["Б внутри", "А внутри"])
        #expect(model.levelGoesByDate(member) && !model.levelGoesByDate(nil))
        model.sortLevel(of: nil, byDate: true)
        #expect(names() == ["Папка", "Б снаружи", "А снаружи"])
    }

    @Test func theSearchFieldLooksIntoEveryDatabase() throws {
        let model = try model()
        _ = try add(model, draft("Первая запись", "25.12.2026", "06:54:28"))
        model.addCollection(named: "Вторая")
        model.search = "первая"
        #expect(model.nodes.count == 1)
        model.search = "25.12.2026 06:54"
        #expect(model.nodes.count == 1)
        model.search = "26.12.2026"
        #expect(model.nodes.isEmpty)
    }

    @Test func aFolderBecomesADatabase() throws {
        let model = try model()
        let folder = try model.engine.addFolder(collectionId: model.collectionID, parentId: nil, name: "Раздел")
        let id = try add(model, draft("Карта", "25.12.2026", "06:54:28"), to: folder)
        model.makeDatabase(of: try #require(model.everything.first { $0.id == folder }))
        #expect(model.collection?.name == "Раздел")
        #expect(model.clients.map(\.id) == [id])
    }

    // MARK: Search

    /// The Sun changes signs on known days, so the answers do not depend on this program.
    @Test func criteriaFindTheExpectedRecords() async throws {
        let model = try model()
        _ = try add(model, draft("Козерог", "05.01.2020", "12:00", .female))
        _ = try add(model, draft("Рак", "05.07.2020", "12:00", .male))
        _ = try add(model, draft("Весы", "05.10.2020", "12:00"))
        _ = try model.engine.addFolder(collectionId: model.collectionID, parentId: nil, name: "Папка")
        let search = model.criteria
        func found(_ conditions: [Condition]) async -> [String] {
            search.request.conditions = conditions
            await search.run(in: model.collections)
            return search.results.map(\.name).sorted()
        }
        let sun = PairMember.body(.sun)
        #expect(await found([.inSign(object: sun, signs: Data([9]), absent: false)]) == ["Козерог"])
        #expect(await found([.inSign(object: sun, signs: Data([9]), absent: true)]) == ["Весы", "Рак"])
        // Mercury was retrograde from 18 June to 12 July 2020.
        let mercury = Condition.motion(object: .body(.mercury), retrograde: true)
        #expect(await found([mercury]) == ["Рак"])
        #expect(await found([mercury, .inSign(object: sun, signs: Data([9]), absent: false)]).isEmpty)
        #expect(search.summary?.checked == 3 && search.summary?.found == 0)
        let any = Condition.inSign(object: sun, signs: Data([3, 6, 9]), absent: false)
        search.request.male = false
        #expect(await found([any]) == ["Весы", "Козерог"])
        (search.request.female, search.request.events) = (false, false)
        #expect(await found([any]).count == 3)
        search.request.skipped = Set(model.collections.map(\.id))
        _ = await found([any])
        #expect(search.errorText != nil)
    }

    @Test func aRequestSurvivesAFile() throws {
        let model = try model()
        let request = file("json")
        let conditions: [Condition] = [
            .inSign(object: .body(.sun), signs: Data([0, 11]), absent: true),
            .inHouse(object: .body(.moon), houses: Data([1]), absent: false),
            .inDegree(object: .cusp(10), degree: 359),
            .motion(object: .body(.mars), retrograde: false),
            .aspect(first: .body(.sun), second: .cusp(1), angles: [0, 90], orb: 3, absent: false),
        ]
        model.criteria.request.conditions = conditions
        try model.criteria.write(request)
        #expect(try SearchModel.read(request).conditions == conditions)
        // The editor gives back exactly what it was given.
        for (index, condition) in conditions.enumerated() {
            #expect(ConditionDraft(condition, index: index).condition == condition)
        }
    }

    // MARK: Horary analysis

    @Test func significatorsAreNeverTheSame() {
        var chosen = Significators()
        chosen.chooseFirst(.mars)
        chosen.chooseSecond(.venus)
        #expect(chosen.pair?.0 == .mars && chosen.pair?.1 == .venus)
        #expect(Significators(rawValue: chosen.rawValue) == chosen)
        chosen.chooseSecond(.mars)
        #expect(chosen.first == nil && chosen.second == .mars)
        chosen.chooseSecond(.mars)
        #expect(chosen == Significators())
        #expect(Significators(rawValue: "99") == Significators())
    }

    @Test func analysisOfTheKnownChart() throws {
        let model = try model()
        model.openDraft(try draft("Снимок", "25.12.2026", "06:54:28"))
        let chart = try #require(model.active?.chart)
        let answer = try model.engine.horaryAnalysis(chart: chart, first: .mars, second: .saturn)
        #expect(!answer.longTerm)
        #expect(answer.lines.contains { if case .translation(.sun, _) = $0 { true } else { false } })
    }

    // MARK: Time and paper

    /// The clock and UTC must survive writing, a restart, an export and the paper.
    @Test(arguments: [
        ("25.12.2026", "06:54:28", "25.12.2026, 06:54:28", "25.12.2026, 03:54:28"),
        ("01.01.2026", "01:30:00", "01.01.2026, 01:30:00", "31.12.2025, 22:30:00"),
    ])
    func timeIsTheSameEverywhere(_ date: String, _ time: String, _ local: String, _ utc: String) async throws {
        let database = file("sqlite")
        var model: AppModel? = try self.model(database)
        let id = try add(model!, draft("Проверка времени", date, time))
        model = nil

        let again = try self.model(database)
        let sdb = file("sdb")
        await again.exportDatabases([again.collectionID], to: sdb)
        #expect(again.errorText == nil)
        let other = try self.model()
        await other.importSotis(sdb)

        for (model, id) in [(again, id), (other, try #require(other.everything.first).id)] {
            model.open(id)
            let tab = try #require(model.active)
            guard case .ready(let chart, let events) = tab.state else {
                Issue.record("no chart")
                return
            }
            #expect(tab.client?.local.map(TimeText.full) == local)
            #expect(tab.client?.offsetSeconds == Int32(10_800))
            let civil = try model.engine.civil(moment: Moment(jdUt: chart.input.jdUt, offsetSeconds: 0))
            #expect(TimeText.full(civil) == utc)
            let report = ReportPages(engine: model.engine, tab: tab, chart: chart, events: events, equalHouses: true)
            let text = try pdfText(report)
            #expect(text.contains(flat("\(local) [+03:00")) && text.contains(flat(utc)))
        }
    }

    /// PDFKit reads the Cyrillic "к" of the system font as the letter kra.
    private func flat(_ text: String) -> String {
        text.replacing("\u{138}", with: "к").filter { !$0.isWhitespace && $0 != "\u{FE0E}" }
    }

    private func pdfText(_ report: ReportPages) throws -> String {
        flat(try #require(PDFDocument(data: ReportRenderer.pdf(report))?.string))
    }

    @Test func paperHoldsEveryValueOfTheScreen() throws {
        let model = try model()
        var draft = try draft("Полярный пример", "21.06.2020", "12:00")
        draft.place = Place(name: "Мурманск", latitude: 68.98, longitude: 33.09)
        draft.settings.houseSystem = .placidus
        draft.comment = "Слова клиента"
        model.openDraft(draft)
        let tab = try #require(model.active)
        guard case .ready(let chart, let events) = tab.state else {
            Issue.record("no chart")
            return
        }
        let report = ReportPages(engine: model.engine, tab: tab, chart: chart, events: events, equalHouses: true)
        let text = try pdfText(report)
        var expected = chart.positions.map { ZodiacDegree($0.longitude).text }
        expected += chart.houses.cusps.map { ZodiacDegree($0).text }
        expected += chart.positions.prefix(10).map { ZodiacDegree($0.antiscion).short }
        expected += chart.parts.map { $0.kind.title + ZodiacDegree($0.longitude).short }
        expected += chart.stars.map { $0.name + ZodiacDegree($0.longitude).short }
        expected += chart.aspects.map { Degrees.short($0.orb) }
        let clock = EventClock(model.engine, tab.selected, chart)
        expected += events.map(clock.text)
        expected += events.compactMap { $0.distance.map(Degrees.way) }
        expected += ["Мурманск", "Порфирий", "здесь система не определена", "Слова клиента", chart.ephemerisVersion]
        expected += [chart.settings.summary, Coordinate.text(68.98, .latitude), "Время введено"]
        let missing = expected.filter { !text.contains(flat($0)) }
        #expect(missing.isEmpty)

        let lines = text.components(separatedBy: "сходится").count - 1
        #expect(lines == chart.aspects.count, "every aspect has its line")
        #expect(!text.contains("…"), "something is cut off")
        for (index, content) in report.contents.enumerated() {
            let renderer = ImageRenderer(content: content)
            renderer.proposedSize = ProposedViewSize(width: PaperSize.contentWidth, height: nil)
            let size = try #require(renderer.nsImage).size
            // The wheel on the first page takes whatever height is left.
            if index > 0 { #expect(size.height <= PaperSize.contentHeight, "page \(index + 1)") }
            #expect(size.width <= PaperSize.contentWidth, "page \(index + 1)")
        }
        #expect(try !ReportRenderer.picture(report).isEmpty)
    }
}

extension ChartSettings {
    /// The program as installed.
    static var standard: ChartSettings {
        get throws {
            let file = FileManager.default.temporaryDirectory.appending(path: "\(UUID().uuidString).sqlite")
            return try Engine(
                dataDir: AppResources.dataDirectory.path(percentEncoded: false),
                database: file.path(percentEncoded: false)
            ).factorySettings()
        }
    }
}
