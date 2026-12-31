import AppKit
import EngineBindings
import Foundation
import Testing

@testable import Asterion

@MainActor
struct KindTests {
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

    private func draft(_ model: AppModel, _ name: String, _ date: String) throws -> ClientDraft {
        let local = try #require(TimeText.civil(date: date, time: "14:00"))
        return ClientDraft(
            name: name, sex: .unspecified, comment: "",
            time: TimeChoice(local: local, zone: nil, offsetSeconds: 3 * 3600),
            place: Place(name: "Москва", latitude: 55.752_22, longitude: 37.615_56),
            settings: try ChartSettings.standard)
    }

    private func put(_ model: AppModel, _ kind: ChartKind, in tab: OpenChart) throws {
        let link = ChartLink(
            kind: kind, bases: kind.leastBases == 0 ? [] : [1], crossOrbs: model.engine.crossOrbs(kind: kind))
        #expect(link.isComplete || kind.isMean)
        model.put(link, try draft(model, kind.title, "15.07.2024"), in: tab)
    }

    private var kinds: [ChartKind] { KindChoice.groups.flatMap(\.choices).map(\.kind) }

    @Test func everyKindOfTheListIsCalculatedSavedAndOpened() throws {
        let model = try model()
        model.openDraft(try draft(model, "Рождение", "15.07.1984"))
        let tab = try #require(model.active)
        #expect(Set(kinds).count == kinds.count)
        let single = kinds.filter { !$0.isMean && $0 != .natal }
        for kind in single {
            #expect(KindChoice.line(of: kind) == kind)
            try put(model, kind, in: tab)
        }
        for member in tab.members {
            guard case .ready(let chart, _) = member.state else {
                Issue.record("\(member.kind.title): \(member.state)")
                continue
            }
            if case .baresma = member.kind { #expect(!chart.houses.exist) } else { #expect(chart.houses.exist) }
            #expect((member.moment != nil) == member.kind.hasOwnMoment)
        }
        let file = folder.appending(path: "Набор.asterion")
        model.saveSet(tab, to: file)
        #expect(model.errorText == nil)
        model.close(tab)
        model.openSet(file)
        let again = try #require(model.active)
        #expect(again.members.map(\.kind) == [.natal] + single)
        #expect(again.members.map(\.chart) == tab.members.map(\.chart))
    }

    @Test func theListFitsTheNumberOfBaseCharts() {
        let offered = { (bases: Int) in KindChoice.groups(bases: bases, in: nil, with: .natal).flatMap(\.choices).map(\.kind) }
        #expect(offered(0).allSatisfy { $0.leastBases == 0 } && offered(0).contains(.eclipse))
        #expect(!offered(1).contains(.composite) && offered(1).contains(.transit))
        #expect(offered(2).count == kinds.count)
    }

    @Test func oneChartMayStandWithoutTheBirth() throws {
        let first = try model()
        first.openDraft(try draft(first, "Рождение", "15.07.1984"))
        let tab = try #require(first.active)
        try put(first, .eclipse, in: tab)
        first.remove(1, from: tab)
        #expect(tab.members.count == 1 && tab.isSet)
        let eclipse = try #require(tab.chart)
        // The last one before 15.07.2024 is that of 8 April, 18:21 UTC.
        #expect(abs(eclipse.input.jdUt - 2_460_409.26) < 0.05)
        let restored = try #require(try model().active)
        #expect(restored.selected.kind == .eclipse && restored.chart == eclipse)
    }

    @Test func aChosenEclipseIsTheOneOfTheChart() throws {
        let model = try model()
        let found = try model.engine.eclipses(from: 2_459_000, to: 2_461_000)
        #expect(found.count > 20 && found.contains(where: \.isSolar) && found.contains { !$0.isSolar })
        model.openDraft(try draft(model, "Рождение", "15.07.1984"))
        let tab = try #require(model.active)
        for eclipse in found {
            let form = RecordForm(engine: model.engine, draft: try draft(model, "", "15.07.2024"))
            form.show(eclipse: eclipse)
            let link = ChartLink(kind: .eclipse, bases: [], crossOrbs: model.engine.crossOrbs(kind: .eclipse))
            model.put(link, try #require(form.draft), in: tab)
            let chart = try #require(tab.chart)
            #expect(abs(chart.input.jdUt - eclipse.jdUt) < 0.15)
        }
    }

    @Test func anOldFileIsReplacedOnlyAfterAQuestion() throws {
        let sample = URL(filePath: #filePath).deletingLastPathComponent()
            .appending(path: "../../../../crates/storage/tests/data/set-v1.json").standardizedFileURL
        let file = folder.appending(path: "Старый.asterion")
        try FileManager.default.copyItem(at: sample, to: file)
        let before = try Data(contentsOf: file)
        let model = try model()
        model.openSet(file)
        let tab = try #require(model.active)
        #expect(tab.members.count == 12)
        model.saveSet(tab)
        #expect(try Data(contentsOf: file) == before)
        let old = try #require(model.oldFile)
        model.saveSet(old.tab, to: old.file)
        #expect(try Data(contentsOf: file) != before)
        model.oldFile = nil
        model.saveSet(tab)
        #expect(model.oldFile == nil && model.errorText == nil)
    }
}
