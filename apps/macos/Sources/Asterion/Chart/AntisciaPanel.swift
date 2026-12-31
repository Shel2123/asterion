import EngineBindings
import SwiftUI

struct AntisciaPanel: View {
    let chart: Chart

    var body: some View {
        Panel(title: "Антисы") {
            // Ten planets in two columns, as many as Sotis shows.
            let planets = chart.positions.filter { !$0.body.isPoint }
            HStack(alignment: .top, spacing: 14) {
                column(planets.prefix((planets.count + 1) / 2))
                column(planets.suffix(planets.count / 2))
            }
            .textSelection(.enabled)
        }
    }

    private func column(_ positions: ArraySlice<Position>) -> some View {
        Grid(alignment: .trailing, horizontalSpacing: 4, verticalSpacing: 1) {
            ForEach(positions, id: \.body) { p in
                GridRow {
                    Glyph.planet(p.body, size: 16)
                    Text(ZodiacDegree(p.antiscion).short).monospacedDigit()
                    Glyph.sign(p.antiscion, size: 15)
                }
                .frame(height: 18)
                .help("\(p.body.title): антис \(ZodiacDegree(p.antiscion).text) \(ZodiacDegree(p.antiscion).name)")
            }
        }
    }
}
