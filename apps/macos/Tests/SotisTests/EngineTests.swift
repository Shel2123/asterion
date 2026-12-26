import EngineBindings
import Foundation
import Testing

@testable import Sotis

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
        guard case .ready(let chart) = model.chart else {
            Issue.record("no chart")
            return
        }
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
}
