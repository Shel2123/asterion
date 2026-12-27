import EngineBindings
import Foundation
import Testing

@testable import Asterion

@MainActor
struct EngineTests {
    private let winter: Int32 = -5 * 3600

    private func engine() throws -> Engine {
        let file = FileManager.default.temporaryDirectory.appending(path: "\(UUID().uuidString).sqlite")
        return try Engine(
            dataDir: AppResources.dataDirectory.path(percentEncoded: false),
            database: file.path(percentEncoded: false))
    }

    private func form(_ engine: Engine, city: String, _ date: String, _ time: String) throws -> RecordForm {
        let form = try RecordForm(engine: engine, client: nil)
        let place = try #require(try engine.searchCities(query: city, limit: 1).first)
        form.setPlace(name: place.name, latitude: place.latitude, longitude: place.longitude)
        form.date = date
        form.time = time
        form.refresh()
        return form
    }

    @Test func enteredRecordGivesTheKnownChart() throws {
        let model = try AppModel(engine: engine())
        let form = try form(model.engine, city: "Москва", "25.12.2026", "06:54:28")
        #expect(form.zone == "Europe/Moscow")
        #expect(form.utc.map(TimeText.full) == "25.12.2026, 03:54:28")
        #expect(model.save(try #require(form.draft), replacing: nil))
        let chart = try #require(model.active?.chart)
        // 3°21'43 Capricorn on the photo of the Sotis screen.
        let sun = try #require(chart.positions.first { $0.body == .sun })
        #expect(abs(sun.longitude - (273 + 21.0 / 60 + 43.0 / 3600)) < 1.0 / 60)
    }

    @Test func repeatedHourWaitsForAChoice() throws {
        let form = try form(engine(), city: "New York", "01.11.2026", "1:30")
        #expect(form.resolution == .repeated(first: -4 * 3600, second: winter))
        #expect(form.draft == nil)
        form.offset = winter
        #expect(form.utc.map(TimeText.full) == "01.11.2026, 06:30:00")
        #expect(form.draft?.time.offsetSeconds == winter)
    }

    @Test func skippedHourCannotBeSaved() throws {
        let form = try form(engine(), city: "New York", "08.03.2026", "02:30")
        #expect(form.resolution == .skipped)
        #expect(form.draft == nil)
    }

    @Test func openingAndSavingChangesNothing() throws {
        let model = try AppModel(engine: engine())
        let new = try form(model.engine, city: "New York", "01.11.2026", "01:30")
        new.offset = winter
        #expect(model.save(try #require(new.draft), replacing: nil))
        let before = try #require(model.selected)
        let again = try RecordForm(engine: model.engine, client: before)
        #expect(again.mode == .byPlace)
        #expect(model.save(try #require(again.draft), replacing: before.id))
        #expect(model.selected == before)
        // The second of the two hours stays chosen after another field is touched.
        again.time = "01:31"
        again.refresh()
        #expect(again.offset == winter)
    }

    @Test func openChartsChangeWithoutTheDatabase() throws {
        let model = try AppModel(engine: engine())
        let form = try form(model.engine, city: "Москва", "25.12.2026", "06:54:28")
        model.openDraft(try #require(form.draft))
        let tab = try #require(model.active)
        #expect(tab.isUnsaved && model.clients.isEmpty)
        guard case .ready(let chart, let events) = tab.state else {
            Issue.record("no chart")
            return
        }
        #expect(events.filter { $0.jdUt < chart.input.jdUt }.count == 19)

        model.writeToDatabase(tab)
        #expect(!tab.isUnsaved && model.clients.count == 1)
        model.shiftUnit = .hour
        model.shiftAmount = 2
        model.shift(1)
        #expect(tab.isUnsaved)
        #expect(tab.draft.map { TimeText.full($0.time.local) } == "25.12.2026, 08:54:28")
        #expect(model.clients.first?.local.map(TimeText.full) == "25.12.2026, 06:54:28")
        model.revert(tab)
        #expect(tab.chart == chart)

        // Opening the same record goes to its tab.
        model.open(try #require(tab.client).id)
        #expect(model.tabs.count == 1)
        model.delete(try #require(tab.client).id)
        #expect(model.tabs.count == 1 && tab.isUnsaved)
    }

    @Test func openChartsReturnAfterARestart() throws {
        let file = FileManager.default.temporaryDirectory.appending(path: "\(UUID().uuidString).json")
        let engine = try engine()
        let first = try AppModel(engine: engine, tabsFile: file)
        let form = try form(engine, city: "Москва", "25.12.2026", "06:54:28")
        form.settings.houseSystem = .koch
        let draft = try #require(form.draft)
        #expect(first.save(draft, replacing: nil))
        first.openDraft(draft)
        first.shift(1)
        first.activeID = first.tabs[0].id

        let second = try AppModel(engine: engine, tabsFile: file)
        #expect(second.tabs.map(\.isUnsaved) == [false, true])
        #expect(second.tabs.map(\.draft) == first.tabs.map(\.draft))
        #expect(second.tabs.map(\.chart) == first.tabs.map(\.chart))
        #expect(second.active?.client?.id == first.active?.client?.id)
    }
}
