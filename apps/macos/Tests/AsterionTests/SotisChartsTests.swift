import AppKit
import EngineBindings
import Foundation
import Testing

@testable import Asterion

/// Files `.smh` of Sotis. The charts here are made up.
@MainActor
struct SotisChartsTests {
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

    /// Moscow, 15.07.1984 15:00 [+04:00] and 15.07.2024 14:00 [+03:00], both 11:00 UTC.
    private let birth = """
        CD.JD=2445896.95833333
        CD.Lat=55.7522222222222
        CD.Lon=37.6155555555556
        CD.Grinv=0.16666667163372
        GMTAuto=1
        Mesto=Москва
        Name=Рождение
        InitStr=0;Натал;NATAL
        """
    private let transit = """
        CD.JD=2460506.95833333
        CD.Lat=55.7522222222222
        CD.Lon=37.6155555555556
        CD.Grinv=0.125
        GMTAuto=1
        Mesto=Москва
        InitStr=1;Транзит;TRANSIT
        Opor=0
        """

    private func file(_ charts: [String]) throws -> URL {
        let parts = charts.enumerated().map { "[KOL\($0.offset)]\n\($0.element)\n" }
        let url = folder.appending(path: "Проба.SMH")
        try "[MAIN]\nKolCount=\(charts.count)\nVers=3\n\(parts.joined())".write(to: url, atomically: true, encoding: .utf8)
        return url
    }

    private func clocks(_ tab: OpenChart) -> [String] { tab.members.map { String($0.details.prefix(29)) } }

    @Test(arguments: [1, 2]) func theClockStaysThroughTheFileAndTheNextLaunch(_ count: Int) throws {
        let source = try file(Array([birth, transit].prefix(count)))
        let before = try Data(contentsOf: source)
        let expected = Array(["15.07.1984, 15:00:00 [+04:00]", "15.07.2024, 14:00:00 [+03:00]"].prefix(count))
        let first = try model()
        first.openFile(source)
        let tab = try #require(first.active)
        #expect(first.sheet == nil && first.errorText == nil)
        #expect(clocks(tab) == expected && tab.members.allSatisfy { $0.chart != nil })
        // A file of Sotis is never the place to save to.
        #expect(tab.file == nil && tab.isLost)
        #expect(try clocks(#require(model().active)) == expected)

        let saved = folder.appending(path: "Набор.asterion")
        first.saveSet(tab, to: saved)
        #expect(!tab.isLost)
        first.closeAll()
        let second = try model()
        #expect(second.tabs.isEmpty)
        second.openFile(saved)
        let again = try #require(second.active)
        #expect(clocks(again) == expected)
        #expect(again.members.map(\.bases) == tab.members.map(\.bases))
        for (a, b) in zip(again.members, tab.members) {
            #expect(try #require(a.savedMoment) == #require(b.savedMoment))
        }
        second.shift(1)
        #expect(again.isLost && again.file == saved)
        #expect(try Data(contentsOf: source) == before)
    }

    @Test func whatDidNotComeOverIsNamed() throws {
        let model = try model()
        let odd = transit.replacing("1;Транзит;TRANSIT", with: "2;Особая;PR_NEW")
        let onOdd = transit.replacing("Opor=0", with: "Opor=1")
        model.openFile(try file([birth, odd, onOdd, transit]))
        #expect(model.active?.members.map(\.id) == [1, 4])
        guard case .importNotes(let notes)? = model.sheet else { throw CocoaError(.featureUnsupported) }
        #expect(notes.map(\.number) == [2, 3] && notes.allSatisfy(\.reason.isSkipped))
        #expect(notes[0].text.contains("Карта 2") && notes[0].text.contains("«Особая»"))
    }

    @Test func aDamagedFileOpensNothing() throws {
        let model = try model()
        let url = folder.appending(path: "Проба.smh")
        try Data([1, 2, 3]).write(to: url)
        model.openFile(url)
        #expect(model.tabs.isEmpty)
        #expect(model.errorText?.contains("Sotis") == true)
    }

    // MARK: The user's own files

    private struct Expected: Decodable {
        struct Chart: Decodable {
            let id: UInt32
            let bases: [UInt32]
            let clock: String
            let offset: Int32
        }
        let file: String
        let charts: [Chart]
    }

    private nonisolated static let list = ProcessInfo.processInfo.environment["SOTIS_CHARTS"]

    /// The list is made by a script that reads the files on its own. Failures name only numbers.
    @Test(.enabled(if: list != nil)) func realFilesShowTheSameClock() throws {
        let data = try Data(contentsOf: URL(filePath: #require(Self.list)))
        for (index, expected) in try JSONDecoder().decode([Expected].self, from: data).enumerated() {
            let model = try model()
            model.closeAll()
            model.openFile(URL(filePath: expected.file))
            let saved = folder.appending(path: "\(index).asterion")
            model.saveSet(try #require(model.active, "file \(index)"), to: saved)
            model.closeAll()
            model.openFile(saved)
            let tab = try #require(model.active, "file \(index)")
            #expect(tab.members.map(\.id) == expected.charts.map(\.id), "file \(index)")
            #expect(tab.members.map(\.bases) == expected.charts.map(\.bases), "file \(index)")
            for (member, chart) in zip(tab.members, expected.charts) {
                // 2024-07-15 14:00:00
                let parts = chart.clock.split(separator: " ")
                let day = parts[0].split(separator: "-").reversed().joined(separator: ".")
                let text = "\(day), \(parts[1]) [\(TimeText.offset(chart.offset))]"
                let isSame = member.kind.isMean || member.details.hasPrefix(text)
                #expect(isSame, "file \(index), chart \(chart.id): the clock differs")
                #expect(member.chart != nil, "file \(index), chart \(chart.id) is not calculated")
            }
        }
    }
}
