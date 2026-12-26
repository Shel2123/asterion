import EngineBindings
import Testing

@testable import Sotis

struct TextTests {
    @Test func secondsNeverReachSixty() {
        #expect(ZodiacDegree(29.999_99).text == "0°00′00″")
        #expect(ZodiacDegree(29.999_99).sign == 1)
        #expect(ZodiacDegree(359.999_99).sign == 0)
        #expect(ZodiacDegree(273.361_944).text == "3°21′43″")
    }

    @Test(arguments: [
        ("55.7522", 55.7522), ("55,7522", 55.7522), ("55°45′08″ N", 55.752_222), ("55n45'08", 55.752_222),
        ("55 45 08", 55.752_222), ("33s52", -33.866_667), ("-33.5", -33.5), ("33°30′00″ ю. ш.", -33.5),
        ("55°45′08″ с. ш.", 55.752_222),
    ])
    func latitudes(text: String, value: Double) throws {
        #expect(abs(try #require(Coordinate.parse(text, .latitude)) - value) < 1e-5)
    }

    @Test(arguments: ["", "91", "55 61", "abc", "55 e", "1 2 3 4"])
    func badLatitudes(text: String) {
        #expect(Coordinate.parse(text, .latitude) == nil)
    }

    @Test func coordinatesSurviveTheirOwnText() throws {
        for value in [-179.5, -0.25, 0, 37.615_556, 179.99] {
            let text = Coordinate.text(value, .longitude)
            #expect(abs(try #require(Coordinate.parse(text, .longitude)) - value) < 1.0 / 3600)
        }
    }

    @Test func offsets() {
        #expect(TimeText.parseOffset("+3") == 10_800)
        #expect(TimeText.parseOffset("-04:30") == -16_200)
        #expect(TimeText.parseOffset("−4:30") == -16_200)
        #expect(TimeText.parseOffset("+02:30:17") == 9_017)
        #expect(TimeText.parseOffset("25") == nil)
        #expect(TimeText.parseOffset("x") == nil)
        #expect(TimeText.offset(-16_200) == "−04:30")
        #expect(TimeText.offset(9_017) == "+02:30:17")
    }

    @Test func civilTimes() {
        let expected = Civil(year: 2026, month: 12, day: 25, hour: 6, minute: 54, second: 0)
        #expect(TimeText.civil(date: "25.12.2026", time: "6:54") == expected)
        #expect(TimeText.civil(date: "25.12.2026", time: "") == nil)
        #expect(TimeText.civil(date: "25.12", time: "6:54") == nil)
    }
}

struct WheelTests {
    @Test func crowdedMarksMoveApartAndKeepTheirOrder() {
        let crowded = [359.0, 0.5, 1, 1.2, 2, 180, 181]
        let placed = WheelLayout.spread(crowded, gap: 7)
        let sorted = placed.sorted()
        for (a, b) in zip(sorted, sorted.dropFirst() + [sorted[0] + 360]) { #expect(b - a > 6.9) }
        #expect(placed[1] < placed[2] && placed[2] < placed[3] && placed[3] < placed[4])
    }

    @Test func distantMarksStay() {
        #expect(WheelLayout.spread([10, 100, 200], gap: 7) == [10, 100, 200])
    }

    @Test func ascendantIsOnTheLeftAndSignsGoCounterclockwise() {
        let layout = WheelLayout(ascendant: 100)
        let asc = layout.point(100, radius: 1, center: .zero)
        #expect(abs(asc.x + 1) < 1e-9 && abs(asc.y) < 1e-9)
        // The first house is under the horizon: y grows downwards.
        #expect(layout.point(110, radius: 1, center: .zero).y > 0)
    }
}
