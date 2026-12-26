import EngineBindings
import SwiftUI

/// The chart wheel. Everything is vector, so the same view goes to the screen and to paper.
struct WheelView: View {
    let chart: Chart

    var body: some View {
        Canvas { context, size in
            WheelPainter(chart: chart, size: size).draw(in: &context)
        }
        .aspectRatio(1, contentMode: .fit)
        .accessibilityLabel("Круг натальной карты")
        .accessibilityHint("Те же данные есть в таблицах рядом")
    }
}
