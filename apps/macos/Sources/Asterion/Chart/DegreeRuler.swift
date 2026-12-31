import EngineBindings
import SwiftUI

/// "30 градусов": where every planet stands in its sign, whatever the sign is.
struct DegreeRuler: View {
    let chart: Chart

    private static let higher: [Planet] = [.uranus, .neptune, .pluto]

    var body: some View {
        Canvas { context, size in
            let inset = 16.0
            let width = size.width - 2 * inset
            let axis = 52.0
            let x = { (degree: Double) in inset + degree / 30 * width }
            var line = Path()
            line.move(to: CGPoint(x: x(0), y: axis))
            line.addLine(to: CGPoint(x: x(30), y: axis))
            for degree in 0...30 {
                line.move(to: CGPoint(x: x(Double(degree)), y: axis))
                line.addLine(to: CGPoint(x: x(Double(degree)), y: axis + (degree % 5 == 0 ? 7 : 4)))
            }
            context.stroke(line, with: .color(Palette.faint))
            for degree in stride(from: 0, through: 30, by: 5) {
                context.draw(
                    Text("\(degree)").font(.system(size: 9)).foregroundStyle(Palette.faint),
                    at: CGPoint(x: x(Double(degree)), y: axis + 13))
            }

            func row(_ positions: [Position], planetY: Double, signY: Double) {
                let places = positions.map { $0.longitude.truncatingRemainder(dividingBy: 30) / 30 * width }
                let shown = WheelLayout.spread(places, gap: 22, length: width)
                for (p, place) in zip(positions, shown) {
                    let mark = !p.motionMark.isEmpty ? Text(" \(p.motionMark)").font(.system(size: 8)).foregroundStyle(Palette.hard) : Text("")
                    context.draw(
                        Text("\(Glyph.planet(p.body, size: 20))\(mark)").foregroundStyle(Palette.ink),
                        at: CGPoint(x: inset + place, y: planetY))
                    let sign = ZodiacDegree(p.longitude).sign
                    context.draw(
                        Glyph.sign(p.longitude, size: 14).foregroundStyle(Palette.element(ofSign: sign)),
                        at: CGPoint(x: inset + place, y: signY))
                }
            }
            row(chart.positions.filter { !$0.body.isPoint && !Self.higher.contains($0.body) }, planetY: 12, signY: 34)
            row(chart.positions.filter { Self.higher.contains($0.body) }, planetY: axis + 29, signY: -100)
        }
        .accessibilityLabel("Планеты по градусам знака")
        .accessibilityHint("Те же данные есть в таблице координат")
    }
}
