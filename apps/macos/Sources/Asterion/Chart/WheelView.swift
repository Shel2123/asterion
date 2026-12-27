import EngineBindings
import SwiftUI

/// The chart wheel. Everything is vector, so the same view goes to the screen and to paper.
struct WheelView: View {
    /// The key of the choice in the user defaults.
    static let equalHousesKey = "equalHousesOnWheel"

    let chart: Chart
    @AppStorage(equalHousesKey) private var equalHouses = true

    var body: some View {
        Canvas { context, size in
            WheelPainter(chart: chart, size: size, equalHouses: equalHouses).draw(in: &context)
        }
        .aspectRatio(1, contentMode: .fit)
        .accessibilityLabel("Круг натальной карты")
        .accessibilityHint("Те же данные есть в таблицах рядом")
    }
}
