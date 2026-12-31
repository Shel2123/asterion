import AppKit
import EngineBindings
import Foundation
import Testing

@testable import Asterion

/// What the mouse finds on the wheel and what it tells.
@MainActor
struct HintTests {
    private let size = CGSize(width: 600, height: 600)

    private func model() throws -> AppModel {
        let folder = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let model = try AppModel(
            engine: Engine(
                dataDir: AppResources.dataDirectory.path(percentEncoded: false),
                database: folder.appending(path: "asterion.sqlite").path(percentEncoded: false)),
            pasteboard: NSPasteboard(name: .init(UUID().uuidString)))
        model.openNow()
        return model
    }

    @Test(arguments: [true, false])
    func everythingOnTheWheelIsFound(equalHouses: Bool) throws {
        let chart = try #require(model().active?.chart)
        let targets = WheelPainter(chart: chart, size: size, equalHouses: equalHouses).targets
        for target in targets {
            guard case .spot(let center, _) = target.area, case .body(let position, _) = target.thing else { continue }
            guard case .body(let found, _) = targets.at(center)?.thing else {
                Issue.record("\(position.body) is not found")
                continue
            }
            #expect(found.body == position.body)
        }
        // The ring of signs is covered once at every degree of the wheel.
        let signs = targets.filter { if case .sign = $0.thing { true } else { false } }
        for degree in 0..<360 {
            let angle = (Double(degree) + 0.37) * .pi / 180
            let point = CGPoint(x: 300 + 300 * 0.82 * cos(angle), y: 300 - 300 * 0.82 * sin(angle))
            #expect(signs.filter { $0.contains(point) }.count == 1)
        }
        #expect(targets.at(CGPoint(x: 1, y: 1)) == nil)
    }

    @Test func theSignUnderTheMouseIsTheOneDrawnThere() throws {
        let chart = try #require(model().active?.chart)
        let painter = WheelPainter(chart: chart, size: size, equalHouses: true)
        for sign in 0..<12 {
            let point = painter.at(Double(sign) * 30 + 11, 0.82)
            guard case .sign(let found) = painter.targets.at(point)?.thing else { throw EngineError.BadProfile }
            #expect(found == sign)
        }
    }

    @Test func texts() {
        let mars = Position(
            body: .mars, longitude: 100.5, latitude: 0, speed: -0.25, house: 4, antiscion: 0, stationary: false)
        let thing = WheelTarget.Thing.body(mars, ring: 0)
        #expect(thing.hint(.name, aspects: []) == "Марс")
        #expect(thing.hint(.degree, aspects: []) == "10°30′00″")
        #expect(thing.hint(.absolute, aspects: []) == "100°30′00″")
        #expect(thing.hint(.features, aspects: [])?.contains("10°30′00″ Рака\nДом IV") == true)
        #expect(thing.hint(.features, aspects: [])?.contains("ретроградная") == true)
        #expect(thing.hint(.aspects, aspects: []) == "Аспектов нет")
        #expect(thing.hint(.nothing, aspects: []) == nil)
        #expect(WheelTarget.Thing.sign(3).hint(.name, aspects: []) == "Рак")
    }

    @Test func choicesAreKept() {
        var hints = WheelHints(stored: Data())
        #expect(hints == .usual)
        hints.texts[.sign, default: [:]][.shift] = .name
        hints.clicks[.none] = .nothing
        #expect(WheelHints(stored: hints.stored) == hints)
        #expect(WheelHints(stored: Data("?".utf8)) == .usual)
    }
}
