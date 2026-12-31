import EngineBindings
import SwiftUI

/// The chart wheel. Everything is vector, so the same view goes to the screen and to paper.
struct WheelView: View {
    /// The key of the choice in the user defaults.
    static let equalHousesKey = "equalHousesOnWheel"

    let chart: Chart
    @AppStorage(equalHousesKey) private var equalHouses = true

    var body: some View {
        LiveWheel(of: chart, aspects: chart.aspects, equalHouses: equalHouses)
        .accessibilityLabel("Круг натальной карты")
        .accessibilityHint("Те же данные есть в таблицах рядом")
    }
}

extension LiveWheel {
    /// A wheel with one chart.
    init(of chart: Chart, aspects: [Aspect], equalHouses: Bool, start: Double? = nil) {
        let ring = WheelPainter.onlyRing
        self.init(aspects: aspects, pair: OpenChart.Pair(first: ring, second: ring)) { size, aspects in
            var chart = chart
            chart.aspects = aspects
            return WheelPainter(chart: chart, size: size, equalHouses: equalHouses, start: start)
        }
    }
}
