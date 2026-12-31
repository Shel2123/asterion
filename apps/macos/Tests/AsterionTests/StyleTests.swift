import AppKit
import EngineBindings
import Foundation
import Testing

@testable import Asterion

/// Styles of the schools in the running program. The folder of Sotis here is made up.
@MainActor
struct StyleTests {
    private let folder = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
    private var sotis: URL { folder.appending(path: "Sotis") }

    init() throws {
        for part in ["style", "scr"] {
            try FileManager.default.createDirectory(at: sotis.appending(path: part), withIntermediateDirectories: true)
        }
        try write("scr/Пустой.scr", "[SCR]\ncrds=0\nCOUNT=1\n")
        try style("Школа", houses: 3, center: 0, orb: 3, types: "0;Натал;NATAL\n1;Транзит;TRANSIT\n4;Соляр;0\n")
        try style("Другая", houses: 11, center: 1, orb: 9, types: "0;Натал;NATAL\n2;Дейна Радьяра;PR_RADIAR\n")
    }

    private func write(_ name: String, _ text: String) throws {
        try text.write(to: sotis.appending(path: name), atomically: true, encoding: .utf8)
    }

    private func style(_ name: String, houses: Int, center: Int, orb: Int, types: String) throws {
        let files = (0..<7).map { "\($0)=\(name).arb" }.joined(separator: "\n")
        try write(
            "style/\(name).prf",
            "[MAIN]\nhsys=\(houses)\ncf_center=\(center)\norbis_type=2\nMainObj=SUN;MON;\n[ASP]\n\(files)\n")
        try write("style/\(name).prf.types", types)
        let row = String(repeating: ";\(orb)", count: 16)
        try write("\(name).arb", "[SET]\nVers=1\n0=*\(row)\n60=*\(row)\n90=*\(row)\n120=*\(row)\n180=*\(row)\n")
    }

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

    private func link(_ kind: ChartKind, _ bases: [UInt32], _ model: AppModel) -> ChartLink {
        ChartLink(kind: kind, bases: bases, crossOrbs: model.engine.crossOrbs(kind: kind))
    }

    /// One tab with a chart of every family and one with a single birth.
    private func openTabs(_ model: AppModel) throws {
        model.openDraft(try draft("Одна", day: 3))
        model.openDraft(try draft("Рождение", day: 15))
        let tab = try #require(model.active)
        let kinds: [ChartKind] = [
            .transit, .rudhyar, .direction(degrees: 1, period: .tropicalYear), .return(planet: .sun, skip: 0),
        ]
        for (day, kind) in kinds.enumerated() {
            var event = try draft("", day: Int8(day + 1), year: 2020)
            event.settings.orbs = model.engine.innerOrbs(kind: kind)
            model.put(link(kind, [1], model), event, in: tab)
        }
        model.put(link(.natal, [], model), try draft("Второй", day: 20, year: 1980), in: tab)
        model.put(link(.composite, [1, 6], model), try draft("", day: 1), in: tab)
        model.showPair(2, 1, in: tab)
    }

    private struct Numbers: Equatable {
        let charts: [Chart?]
        let aspects: [Aspect]
    }

    private func numbers(_ model: AppModel) -> [Numbers] {
        model.tabs.map { Numbers(charts: $0.members.map(\.chart), aspects: $0.pairAspects) }
    }

    @Test func everythingIsAsBeforeWhenTheStyleIsTakenOff() throws {
        let model = try model()
        model.takeProfiles(from: sotis)
        #expect(model.errorText == nil && model.styles.map(\.name) == ["Другая", "Школа"])
        try openTabs(model)
        let before = numbers(model)
        let drafts = model.tabs.map { $0.members.map(\.draft) }
        #expect(before.flatMap(\.charts).allSatisfy { $0 != nil })

        for name in ["Школа", "Другая"] {
            model.choose(style: name)
            let under = numbers(model)
            #expect(zip(under, before).allSatisfy { $0 != $1 })
            #expect(under.flatMap(\.charts).allSatisfy { $0 != nil })
        }
        let house = model.tabs[0].chart?.houses.used
        #expect(house == .equalMidheaven)

        // The charts themselves have not changed, so there is nothing to save.
        #expect(model.tabs.map { $0.members.map(\.draft) } == drafts)
        model.choose(style: nil)
        #expect(numbers(model) == before)
        model.openDraft(try draft("Одна", day: 3))
        #expect(model.active?.chart == before[0].charts[0])
    }

    @Test func aStyleStaysAfterARestart() throws {
        var before: [Numbers] = []
        var under: [Numbers] = []
        do {
            let model = try model()
            model.takeProfiles(from: sotis)
            try openTabs(model)
            before = numbers(model)
            model.choose(style: "Школа")
            under = numbers(model)
        }
        let next = try model()
        #expect(next.style?.name == "Школа")
        #expect(numbers(next) == under)
        next.choose(style: nil)
        #expect(numbers(next) == before)
    }

    @Test func whatTheUserHasSetIsStrongerThanTheStyle() throws {
        let model = try model()
        model.takeProfiles(from: sotis)
        model.openDraft(try draft("Одна", day: 3))
        let tab = try #require(model.active)
        model.choose(style: "Школа")
        #expect(tab.chart?.settings.houseSystem == .regiomontanus && tab.chart?.settings.topocentric == false)

        // The editor shows the style; one field is changed, to what the general settings have.
        let edit = try #require(try model.edit(of: tab))
        var form = edit.shown.draft
        #expect(form.settings.houseSystem == .regiomontanus)
        form.settings.houseSystem = .placidus
        let edited = try edit.finish(form, nil, model.engine)
        #expect(edited.own == [.houseSystem])
        model.change(tab, to: edited.chart.draft, own: edited.own)
        #expect(tab.chart?.settings.houseSystem == .placidus && tab.chart?.settings.topocentric == false)

        let next = try self.model()
        #expect(next.active?.chart?.settings.houseSystem == .placidus)
        next.choose(style: nil)
        #expect(next.active?.chart?.settings == (try ChartSettings.standard))
    }

    @Test func aKindOutsideTheStyleIsMarkedAndNotOffered() throws {
        let model = try model()
        model.takeProfiles(from: sotis)
        try openTabs(model)
        model.choose(style: "Школа")
        let tab = model.tabs[1]
        #expect(tab.members.map { $0.calculated?.isInStyle } == [true, true, false, false, true, true, true])
        let progression = try #require(tab.member(3))
        #expect(progression.chart?.settings.orbs == model.engine.innerOrbs(kind: .rudhyar))
        #expect(progression.chart?.settings.houseSystem == .regiomontanus)

        let offered = { (own: ChartKind) in
            KindChoice.groups(bases: 2, in: model.style, with: own).flatMap(\.choices).map(\.kind)
        }
        #expect(offered(.natal) == [.natal, .transit, .return(planet: .sun, skip: 0), .composite, .average])
        #expect(offered(.rudhyar).contains(.rudhyar))
    }

    @Test func aStyleChoosesThePlanets() throws {
        let model = try model()
        model.takeProfiles(from: sotis)
        model.openDraft(try draft("Одна", day: 3))
        let tab = try #require(model.active)
        let table = try #require(tab.profile.current.panels.first { $0.content == .positions })
        let shown = { model.charts(of: table, in: tab).first?.chart?.positions.map(\.body) ?? [] }
        #expect(shown().count > 2)
        model.choose(style: "Школа")
        #expect(shown() == [.sun, .moon])
        // The numbers behind the panels are whole, for the horary and the report.
        #expect((tab.chart?.positions.count ?? 0) > 2)
    }

    @Test func theDatabaseKeepsTheSettingsOfTheRecord() throws {
        let model = try model()
        model.takeProfiles(from: sotis)
        model.choose(style: "Школа")
        model.openDraft(try draft("Запись", day: 3))
        let tab = try #require(model.active)
        model.writeToDatabase(tab)
        #expect(model.errorText == nil && !tab.isUnsaved)
        #expect(tab.client?.settings == (try ChartSettings.standard))
        #expect(tab.chart?.settings.houseSystem == .regiomontanus)
    }
}
