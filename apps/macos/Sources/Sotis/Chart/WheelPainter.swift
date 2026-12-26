import EngineBindings
import SwiftUI

struct WheelPainter {
    let chart: Chart
    let center: CGPoint
    let radius: Double
    let layout: WheelLayout

    // Parts of the outer radius.
    private let signInner = 0.86
    private let glyphAt = 0.77
    private let degreeAt = 0.68
    private let minuteAt = 0.605
    private let houseOuter = 0.55
    private let aspectCircle = 0.485

    init(chart: Chart, size: CGSize) {
        self.chart = chart
        center = CGPoint(x: size.width / 2, y: size.height / 2)
        radius = min(size.width, size.height) / 2 * 0.92
        layout = WheelLayout(ascendant: chart.houses.ascendant)
    }

    func draw(in context: inout GraphicsContext) {
        drawSigns(&context)
        drawHouses(&context)
        drawAspects(&context)
        drawBodies(&context)
    }

    private func at(_ longitude: Double, _ part: Double) -> CGPoint {
        layout.point(longitude, radius: radius * part, center: center)
    }

    private func circle(_ part: Double) -> Path {
        let r = radius * part
        return Path(ellipseIn: CGRect(x: center.x - r, y: center.y - r, width: 2 * r, height: 2 * r))
    }

    private func line(_ longitude: Double, from: Double, to: Double) -> Path {
        Path { $0.move(to: at(longitude, from)); $0.addLine(to: at(longitude, to)) }
    }

    private func sector(from start: Double, to end: Double, inner: Double) -> Path {
        Path { path in
            let steps = stride(from: start, through: end, by: 1)
            path.addLines(steps.map { at($0, 1) } + steps.reversed().map { at($0, inner) })
            path.closeSubpath()
        }
    }

    private func write(
        _ text: String, at point: CGPoint, size: Double, color: Color, symbol: Bool = false,
        weight: Font.Weight = .regular, _ context: inout GraphicsContext
    ) {
        let font: Font =
            symbol
            ? .custom("Apple Symbols", fixedSize: radius * size)
            : .system(size: radius * size, weight: weight).monospacedDigit()
        context.draw(Text(text).font(font).foregroundStyle(color), at: point)
    }

    private func drawSigns(_ context: inout GraphicsContext) {
        context.fill(circle(1), with: .color(Palette.paper))
        for sign in 0..<12 {
            let start = Double(sign) * 30
            let color = Palette.element(ofSign: sign)
            context.fill(sector(from: start, to: start + 30, inner: signInner), with: .color(color.opacity(0.14)))
            context.stroke(line(start, from: signInner, to: 1), with: .color(Palette.line))
            write(ZodiacDegree.glyphs[sign], at: at(start + 15, 0.935), size: 0.095, color: color, symbol: true, &context)
        }
        for degree in 0..<360 {
            let length = degree % 10 == 0 ? 0.022 : degree % 5 == 0 ? 0.015 : 0.008
            context.stroke(
                line(Double(degree), from: signInner, to: signInner - length),
                with: .color(Palette.line), lineWidth: 0.7)
        }
        context.stroke(circle(1), with: .color(Palette.line), lineWidth: 1.2)
        context.stroke(circle(signInner), with: .color(Palette.line), lineWidth: 1.2)
    }

    private func drawHouses(_ context: inout GraphicsContext) {
        let cusps = chart.houses.cusps
        context.fill(circle(houseOuter), with: .color(Palette.ring))
        context.fill(circle(aspectCircle), with: .color(Palette.paper))
        context.stroke(circle(houseOuter), with: .color(Palette.line))
        context.stroke(circle(aspectCircle), with: .color(Palette.line))
        for (index, cusp) in cusps.enumerated() {
            let isAngle = index % 3 == 0
            context.stroke(
                line(cusp, from: aspectCircle, to: signInner),
                with: .color(isAngle ? Palette.ink : Palette.line), lineWidth: isAngle ? 1.8 : 0.9)
            let width = (cusps[(index + 1) % 12] - cusp + 360).truncatingRemainder(dividingBy: 360)
            write(
                "\(index + 1)", at: at(cusp + width / 2, (houseOuter + aspectCircle) / 2),
                size: 0.042, color: Palette.faint, &context)
        }
        for (name, longitude) in [
            ("Asc", chart.houses.ascendant), ("MC", chart.houses.midheaven),
            ("Dsc", chart.houses.ascendant + 180), ("IC", chart.houses.midheaven + 180),
        ] {
            write(name, at: at(longitude, 1.05), size: 0.042, color: Palette.ink, weight: .semibold, &context)
        }
    }

    private func drawAspects(_ context: inout GraphicsContext) {
        // Lines to cusps would hide the picture; those aspects are in the table.
        for aspect in chart.aspects {
            guard case .body(let a) = aspect.first, case .body(let b) = aspect.second,
                let from = longitude(a), let to = longitude(b)
            else { continue }
            let style = AspectStyle(angle: aspect.angle)
            if style.nature == .conjunction { continue }
            let path = Path { $0.move(to: at(from, aspectCircle)); $0.addLine(to: at(to, aspectCircle)) }
            let isMinor = style.nature == .minor
            context.stroke(
                path, with: .color(style.color.opacity(isMinor ? 0.7 : 0.9)),
                style: StrokeStyle(
                    lineWidth: aspect.exact && !isMinor ? 1.9 : isMinor ? 0.8 : 1.1,
                    dash: isMinor ? [3, 3] : []))
        }
    }

    private func drawBodies(_ context: inout GraphicsContext) {
        let places = WheelLayout.spread(chart.positions.map(\.longitude), gap: 8)
        for (position, place) in zip(chart.positions, places) {
            let degree = ZodiacDegree(position.longitude)
            var pointer = line(position.longitude, from: signInner, to: signInner - 0.03)
            pointer.addLine(to: at(place, glyphAt + 0.045))
            context.stroke(pointer, with: .color(Palette.faint), lineWidth: 0.8)
            context.stroke(
                line(position.longitude, from: houseOuter, to: houseOuter + 0.015),
                with: .color(Palette.faint))
            // Cusp lines pass under the text, not through it.
            for (part, size) in [(glyphAt, 0.043), (degreeAt, 0.034), (minuteAt, 0.03)] {
                let c = at(place, part)
                let r = radius * size
                context.fill(
                    Path(ellipseIn: CGRect(x: c.x - r, y: c.y - r, width: 2 * r, height: 2 * r)),
                    with: .color(Palette.paper))
            }
            write(position.body.glyph + "\u{FE0E}", at: at(place, glyphAt), size: 0.085, color: Palette.ink, symbol: true, &context)
            write("\(degree.degree)°", at: at(place, degreeAt), size: 0.046, color: Palette.ink, weight: .medium, &context)
            let mark = position.isRetrograde ? " R" : ""
            write("\(twoDigits(degree.minute))′\(mark)", at: at(place, minuteAt), size: 0.034, color: Palette.faint, &context)
        }
    }

    private func longitude(_ body: Body) -> Double? {
        chart.positions.first { $0.body == body }?.longitude
    }
}

extension Position {
    var isRetrograde: Bool { speed < 0 && body.showsRetrograde }
}
