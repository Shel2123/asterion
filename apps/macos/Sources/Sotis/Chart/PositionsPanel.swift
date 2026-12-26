import EngineBindings
import SwiftUI

/// "Координаты": bodies on the left, cusps on the right.
struct PositionsPanel: View {
    let chart: Chart

    var body: some View {
        Panel(title: "Координаты") {
            HStack(alignment: .top, spacing: 14) {
                Grid(alignment: .trailing, horizontalSpacing: 5, verticalSpacing: 2) {
                    ForEach(chart.positions, id: \.body) { position in
                        GridRow {
                            Glyph.planet(position.body, size: 18)
                            Text(position.motionMark)
                                .font(.system(size: 10, weight: .bold)).foregroundStyle(Palette.hard)
                            degree(position.longitude)
                        }
                        .frame(height: 19)
                        .help(help(position))
                        .accessibilityElement(children: .ignore)
                        .accessibilityLabel(help(position))
                    }
                }
                Divider()
                Grid(alignment: .trailing, horizontalSpacing: 7, verticalSpacing: 2) {
                    ForEach(0..<12, id: \.self) { index in
                        GridRow {
                            Text(cuspTitle(UInt8(index + 1)))
                                .font(.system(size: 12, weight: index % 3 == 0 ? .bold : .regular))
                                .gridColumnAlignment(.leading)
                            degree(chart.houses.cusps[index])
                        }
                        .frame(height: 19)
                    }
                    GridRow {
                        Text(chart.houses.used.title).font(.system(size: 11)).foregroundStyle(.secondary)
                            .gridCellColumns(2)
                    }
                }
            }
            .textSelection(.enabled)
        }
    }

    @ViewBuilder
    private func degree(_ longitude: Double) -> some View {
        Text(ZodiacDegree(longitude).text).monospacedDigit().fixedSize()
        Glyph.sign(longitude, size: 17)
    }

    private func help(_ p: Position) -> String {
        var lines = ["\(p.body.title), \(ZodiacDegree(p.longitude).text) \(ZodiacDegree(p.longitude).name)"]
        lines.append("Дом \(roman(p.house))")
        if p.body != .fortune {
            lines.append("Скорость \(Degrees.signed(p.speed)) в сутки")
            lines.append("Широта \(Degrees.signed(p.latitude))")
        }
        if p.stationary { lines.append("Стоит: до места разворота меньше 3′") }
        return lines.joined(separator: "\n")
    }
}

extension Position {
    /// "R" for a retrograde planet and "S" for one near its turn, as in Sotis.
    var motionMark: String { (isRetrograde ? "R" : "") + (stationary ? "S" : "") }
}
