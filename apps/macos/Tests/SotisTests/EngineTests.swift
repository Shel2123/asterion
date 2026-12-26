import EngineBindings
import Testing

@testable import Sotis

@Test func sunComesFromRust() throws {
    let engine = try Engine(ephemerisDir: AppResources.ephemerisDirectory.path)
    let sun = try engine.sunLongitude(jdUt: 2_461_399.787_824_1 - 0.125, latitude: 55.752_222, longitude: 37.615_556)
    // 3°21'43 Capricorn on the photo of the Sotis screen.
    #expect(abs(sun - (270 + 3 + 21.0 / 60 + 43.0 / 3600)) < 1.0 / 60)
}
