import EngineBindings
import SwiftUI

/// Follows the Sotis wheel: a coloured ring of signs, planets at the circle of aspects, houses
/// with their degrees outside.
struct WheelPainter: WheelDrawing {
    /// The only chart of a wheel has no number among others.
    static let onlyRing: UInt32 = 0

    let chart: Chart
    let center: CGPoint
    let radius: Double
    let layout: WheelLayout

    // Parts of the whole radius.
    private let label = 0.95
    private let ringOuter = 0.875
    static let ringInner = 0.765
    private let glyphAt = 0.635
    private let aspectCircle = 0.535

    init(chart: Chart, size: CGSize, equalHouses: Bool, start: Double? = nil) {
        self.chart = chart
        center = CGPoint(x: size.width / 2, y: size.height / 2)
        radius = min(size.width, size.height) / 2
        layout = WheelLayout(cusps: chart.houses.cusps, equalHouses: equalHouses, start: start)
    }

    func draw(in context: inout GraphicsContext) {
        drawSigns(&context)
        drawHouses(&context, from: aspectCircle)
        drawAspects(&context, chart.aspects, from: chart, to: chart, at: aspectCircle)
        drawBodies(&context)
    }

    func at(_ longitude: Double, _ part: Double) -> CGPoint {
        layout.point(longitude, radius: radius * part, center: center)
    }

    func at(turn: Double, _ part: Double) -> CGPoint {
        layout.point(turn: turn, radius: radius * part, center: center)
    }

    func circle(_ part: Double) -> Path {
        let r = radius * part
        return Path(ellipseIn: CGRect(x: center.x - r, y: center.y - r, width: 2 * r, height: 2 * r))
    }

    func disc(_ point: CGPoint, _ part: Double) -> Path {
        let r = radius * part
        return Path(ellipseIn: CGRect(x: point.x - r, y: point.y - r, width: 2 * r, height: 2 * r))
    }

    func line(_ longitude: Double, from: Double, to: Double) -> Path {
        Path { $0.move(to: at(longitude, from)); $0.addLine(to: at(longitude, to)) }
    }

    private func sector(from start: Double) -> Path {
        Path { path in
            let steps = stride(from: start, through: start + 30, by: 1)
            path.addLines(steps.map { at($0, ringOuter) } + steps.reversed().map { at($0, Self.ringInner) })
            path.closeSubpath()
        }
    }

    func symbol(_ text: String, _ size: Double) -> Text {
        Text(text).font(.custom("Apple Symbols", fixedSize: radius * size))
    }

    func number(_ text: String, _ size: Double, _ weight: Font.Weight = .medium) -> Text {
        Text(text).font(.system(size: radius * size, weight: weight)).monospacedDigit()
    }

    func drawSigns(_ context: inout GraphicsContext) {
        context.fill(circle(Self.ringInner), with: .color(Palette.paper))
        for sign in 0..<12 {
            let start = Double(sign) * 30
            let path = sector(from: start)
            context.fill(path, with: .color(Palette.element(ofSign: sign)))
            context.stroke(path, with: .color(Palette.paper), lineWidth: 1.5)
            context.draw(
                symbol(ZodiacDegree.glyphs[sign], 0.105).foregroundStyle(.white),
                at: at(turn: middle(start), (ringOuter + Self.ringInner) / 2))
        }
    }

    /// The middle of the drawn sector, which differs from 15° when the sign is stretched.
    private func middle(_ start: Double) -> Double {
        let from = layout.turn(start)
        let to = layout.turn(start + 30)
        return (from + (to < from ? to + 360 : to)) / 2
    }

    func drawHouses(_ context: inout GraphicsContext, from inside: Double) {
        guard chart.houses.exist else { return }
        for (index, cusp) in chart.houses.cusps.enumerated() {
            let color =
                switch index {
                case 0: Palette.ascendant
                case 9: Palette.midheaven
                default: Palette.faint
                }
            let isAngle = index % 3 == 0
            for (from, to) in [(inside, Self.ringInner), (ringOuter, ringOuter + 0.025)] {
                context.stroke(
                    line(cusp, from: from, to: to), with: .color(color), lineWidth: isAngle ? 2.2 : 0.9)
            }
            let name = number(cuspTitle(UInt8(index + 1)), 0.048, isAngle ? .bold : .medium)
            let degree = number("\(ZodiacDegree(cusp).ordinal)", 0.034).baselineOffset(radius * 0.022)
            context.draw(Text("\(name)\(degree)").foregroundStyle(Palette.ink), at: at(cusp, label))
        }
    }

    /// Sotis draws lines between the planets and Lilith; the rest is in the table.
    private func hasLine(_ aspect: Aspect) -> Bool {
        guard case .body(let a) = aspect.first, case .body(let b) = aspect.second else { return false }
        return !a.isPoint && (!b.isPoint || b == .lilith)
    }

    /// Lines from the objects of one chart to those of the other, or inside one chart.
    func drawAspects(
        _ context: inout GraphicsContext, _ aspects: [Aspect], from first: Chart, to second: Chart,
        at aspectCircle: Double
    ) {
        context.stroke(circle(aspectCircle), with: .color(Palette.faint))
        let unit = max(radius / 330, 0.6)
        let lines = lines(aspects, from: first, to: second, at: aspectCircle)
        for line in lines {
            let style = AspectStyle(angle: line.aspect.angle)
            context.stroke(
                Path { $0.move(to: line.start); $0.addLine(to: line.end) }, with: .color(style.color.opacity(0.85)),
                style: StrokeStyle(lineWidth: (line.aspect.exact ? 1.7 : 1) * unit, dash: style.dash.map { $0 * unit }))
        }
        for line in lines {
            let (style, point) = (AspectStyle(angle: line.aspect.angle), line.mark)
            let r = radius * 0.026
            context.fill(
                Path(ellipseIn: CGRect(x: point.x - r, y: point.y - r, width: 2 * r, height: 2 * r)),
                with: .color(Palette.paper))
            context.draw(
                Text(style.symbol).font(style.font(size: radius * 0.062)).foregroundStyle(style.color), at: point)
        }
    }

    struct AspectLine {
        let aspect: Aspect
        let start, end: CGPoint
        /// Where the sign of the aspect stands.
        let mark: CGPoint
    }

    private func lines(
        _ aspects: [Aspect], from first: Chart, to second: Chart, at aspectCircle: Double
    ) -> [AspectLine] {
        var lines: [AspectLine] = []
        for aspect in aspects where hasLine(aspect) {
            guard case .body(let a) = aspect.first, case .body(let b) = aspect.second,
                let from = longitude(a, in: first), let to = longitude(b, in: second), aspect.angle > 0
            else { continue }
            let (start, end) = (at(from, aspectCircle), at(to, aspectCircle))
            let mark = free(from: start, to: end, among: lines.map(\.mark))
            lines.append(AspectLine(aspect: aspect, start: start, end: end, mark: mark))
        }
        return lines
    }

    // MARK: What lies under the mouse

    var targets: [WheelTarget] {
        let bodies = zip(chart.positions, bodyPlaces).map { position, place in
            WheelTarget(
                thing: .body(position, ring: Self.onlyRing),
                area: .spot(at(turn: place, glyphAt), reach: radius * 0.055))
        }
        return bodies + cuspTargets + aspectTargets(chart.aspects, from: chart, to: chart, at: aspectCircle) + signTargets
    }

    var cuspTargets: [WheelTarget] {
        guard chart.houses.exist else { return [] }
        return chart.houses.cusps.enumerated().map { index, cusp in
            WheelTarget(
                thing: .cusp(UInt8(index + 1), longitude: cusp), area: .spot(at(cusp, label), reach: radius * 0.055))
        }
    }

    var signTargets: [WheelTarget] {
        (0..<12).map { sign in
            let from = layout.turn(Double(sign) * 30)
            let to = layout.turn(Double(sign + 1) * 30)
            return WheelTarget(
                thing: .sign(sign),
                area: .sector(
                    center: center, radii: radius * Self.ringInner...radius * ringOuter, turn: from,
                    width: to < from ? to + 360 - from : to - from))
        }
    }

    /// The signs of the aspects first: they lie over the lines.
    func aspectTargets(
        _ aspects: [Aspect], from first: Chart, to second: Chart, at aspectCircle: Double
    ) -> [WheelTarget] {
        let lines = lines(aspects, from: first, to: second, at: aspectCircle)
        return lines.map { WheelTarget(thing: .aspect($0.aspect), area: .spot($0.mark, reach: radius * 0.03)) }
            + lines.map { WheelTarget(thing: .aspect($0.aspect), area: .line($0.start, $0.end)) }
    }

    /// Degrees of the wheel where the signs of the planets stand.
    private var bodyPlaces: [Double] {
        WheelLayout.spread(chart.positions.map { layout.turn($0.longitude) }, gap: 11.5)
    }

    /// A place for the sign of the aspect near the middle of its line, clear of the other signs.
    private func free(from a: CGPoint, to b: CGPoint, among taken: [CGPoint]) -> CGPoint {
        let point = { (t: Double) in CGPoint(x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t) }
        let isFree = { (p: CGPoint) in taken.allSatisfy { hypot($0.x - p.x, $0.y - p.y) > radius * 0.065 } }
        return [0.5, 0.42, 0.58, 0.34, 0.66, 0.26, 0.74].map(point).first(where: isFree) ?? point(0.5)
    }

    private func drawBodies(_ context: inout GraphicsContext) {
        for (position, place) in zip(chart.positions, bodyPlaces) {
            let dot = at(position.longitude, aspectCircle)
            let r = radius * 0.009
            let spot = at(turn: place, glyphAt)
            context.stroke(
                Path { $0.move(to: dot); $0.addLine(to: at(turn: place, glyphAt - 0.05)) },
                with: .color(Palette.faint.opacity(0.6)), lineWidth: 0.7)
            context.fill(
                Path(ellipseIn: CGRect(x: dot.x - r, y: dot.y - r, width: 2 * r, height: 2 * r)),
                with: .color(Palette.ink))
            // Cusp lines pass under the text, not through it.
            let clear = radius * 0.05
            context.fill(
                Path(ellipseIn: CGRect(x: spot.x - clear, y: spot.y - clear, width: 2 * clear, height: 2 * clear)),
                with: .color(Palette.paper))
            context.draw(
                symbol(position.body.glyph + "\u{FE0E}", 0.105).foregroundStyle(Palette.ink),
                at: CGPoint(x: spot.x - radius * 0.015, y: spot.y))
            let side = spot.x + radius * 0.048
            context.draw(
                number("\(ZodiacDegree(position.longitude).ordinal)", 0.038).foregroundStyle(Palette.ink),
                at: CGPoint(x: side, y: spot.y - radius * 0.03))
            if !position.motionMark.isEmpty {
                context.draw(
                    number(position.motionMark, 0.032, .bold).foregroundStyle(Palette.hard),
                    at: CGPoint(x: side, y: spot.y + radius * 0.022))
            }
        }
    }

    private func longitude(_ body: Body, in chart: Chart) -> Double? {
        chart.positions.first { $0.body == body }?.longitude
    }
}

extension Body {
    /// Not a planet: nodes, both Moons and the wheel of Fortune.
    var isPoint: Bool { [.northNode, .southNode, .lilith, .selena, .fortune].contains(self) }
}

extension Position {
    var isRetrograde: Bool { speed < 0 && body.showsRetrograde }
}
