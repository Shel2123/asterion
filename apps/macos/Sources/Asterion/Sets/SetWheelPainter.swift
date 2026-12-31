import EngineBindings
import SwiftUI

/// Several charts on one wheel. One chart gives the ascendant and the houses, every chart has a
/// ring of its own, and lines join the two charts whose aspects are chosen.
struct SetWheelPainter: WheelDrawing {
    struct Ring {
        let id: UInt32
        let chart: Chart
        /// Its place in the set, which gives the colour.
        let index: Int
    }

    let rings: [Ring]
    let pair: OpenChart.Pair
    let aspects: [Aspect]
    let frame: WheelPainter
    /// The chart whose houses are drawn.
    private let active: UInt32

    private let ringInner = WheelPainter.ringInner
    private var width: Double { min(0.15, 0.5 / Double(rings.count)) }
    private var aspectCircle: Double { ringInner - 0.01 - width * Double(rings.count) }

    /// Without `active` the houses are those of the inner chart.
    init?(
        rings: [Ring], pair: OpenChart.Pair, aspects: [Aspect], size: CGSize, equalHouses: Bool,
        active: UInt32? = nil, start: Double? = nil
    ) {
        guard let main = rings.first(where: { $0.id == active }) ?? rings.first else { return nil }
        self.active = main.id
        self.rings = rings
        self.pair = pair
        self.aspects = aspects
        frame = WheelPainter(chart: main.chart, size: size, equalHouses: equalHouses, start: start)
    }

    func draw(in context: inout GraphicsContext) {
        frame.drawSigns(&context)
        for place in rings.indices.dropFirst() {
            context.stroke(frame.circle(edge(place)), with: .color(Palette.line), lineWidth: 0.8)
        }
        for place in rings.indices where rings[place].id != active { drawCusps(&context, place) }
        frame.drawHouses(&context, from: aspectCircle)
        drawAspects(&context)
        for place in rings.indices { drawBodies(&context, place) }
    }

    /// The inner edge of a ring.
    private func edge(_ place: Int) -> Double { aspectCircle + width * Double(place) }

    /// The other charts mark their own cusps on their rings only.
    private func drawCusps(_ context: inout GraphicsContext, _ place: Int) {
        guard rings[place].chart.houses.exist else { return }
        let color = Palette.chart(rings[place].index)
        for (index, cusp) in rings[place].chart.houses.cusps.enumerated() {
            let isAngle = index % 3 == 0
            context.stroke(
                frame.line(cusp, from: edge(place), to: edge(place) + (isAngle ? width : width * 0.3)),
                with: .color(color.opacity(isAngle ? 0.8 : 0.6)),
                style: StrokeStyle(lineWidth: isAngle ? 1.4 : 0.9, dash: isAngle ? [4, 3] : []))
        }
    }

    private func drawAspects(_ context: inout GraphicsContext) {
        guard let first = rings.first(where: { $0.id == pair.first }),
            let second = rings.first(where: { $0.id == pair.second })
        else {
            context.stroke(frame.circle(aspectCircle), with: .color(Palette.faint))
            return
        }
        frame.drawAspects(&context, aspects, from: first.chart, to: second.chart, at: aspectCircle)
    }

    /// Where the signs of the planets stand between the edges of a ring.
    private func middle(_ place: Int) -> Double { edge(place) + width * 0.56 }

    private func bodyPlaces(_ place: Int) -> [Double] {
        // The same room for a sign with its degree on every ring: the smaller the ring, the wider the angle.
        let gap = 0.108 * width / 0.15 / middle(place) * 180 / .pi
        return WheelLayout.spread(rings[place].chart.positions.map { frame.layout.turn($0.longitude) }, gap: gap)
    }

    var targets: [WheelTarget] {
        let reach = frame.radius * 0.045 * width / 0.15
        let bodies = rings.indices.flatMap { place in
            zip(rings[place].chart.positions, bodyPlaces(place)).map { position, turn in
                WheelTarget(
                    thing: .body(position, ring: rings[place].id),
                    area: .spot(frame.at(turn: turn, middle(place)), reach: reach))
            }
        }
        var lines: [WheelTarget] = []
        if let first = rings.first(where: { $0.id == pair.first }), let second = rings.first(where: { $0.id == pair.second }) {
            lines = frame.aspectTargets(aspects, from: first.chart, to: second.chart, at: aspectCircle)
        }
        return bodies + frame.cuspTargets + lines + frame.signTargets
    }

    private func drawBodies(_ context: inout GraphicsContext, _ place: Int) {
        let ring = rings[place]
        let color = Palette.chart(ring.index)
        let scale = width / 0.15
        let middle = middle(place)
        for (position, turn) in zip(ring.chart.positions, bodyPlaces(place)) {
            let (dot, spot) = (frame.at(position.longitude, edge(place)), frame.at(turn: turn, middle))
            context.stroke(
                Path { $0.move(to: dot); $0.addLine(to: frame.at(turn: turn, edge(place) + width * 0.2)) },
                with: .color(color.opacity(0.6)), lineWidth: 0.8)
            context.fill(frame.disc(dot, 0.007), with: .color(color))
            context.fill(frame.disc(spot, 0.04 * scale), with: .color(Palette.paper))
            context.draw(
                frame.symbol(position.body.glyph + "\u{FE0E}", 0.084 * scale).foregroundStyle(color),
                at: CGPoint(x: spot.x - frame.radius * 0.012 * scale, y: spot.y))
            let side = spot.x + frame.radius * 0.038 * scale
            context.draw(
                frame.number("\(ZodiacDegree(position.longitude).ordinal)", 0.031 * scale).foregroundStyle(color),
                at: CGPoint(x: side, y: spot.y - frame.radius * 0.024 * scale))
            if !position.motionMark.isEmpty {
                context.draw(
                    frame.number(position.motionMark, 0.026 * scale, .bold).foregroundStyle(Palette.hard),
                    at: CGPoint(x: side, y: spot.y + frame.radius * 0.018 * scale))
            }
        }
    }
}

extension SetWheelPainter.Ring {
    /// Charts that are calculated, in the order of the rings.
    @MainActor
    static func all(of tab: OpenChart) -> [Self] {
        tab.members.enumerated().compactMap { index, member in
            member.chart.map { Self(id: member.id, chart: tab.hiding.applied(to: $0), index: index) }
        }
    }
}

struct SetWheelView: View {
    let tab: OpenChart
    @AppStorage(WheelView.equalHousesKey) private var equalHouses = true

    var body: some View {
        let rings = SetWheelPainter.Ring.all(of: tab)
        let (pair, aspects) = (tab.pair, tab.pairAspects.without(tab.hiding.objects))
        LiveWheel(aspects: aspects, pair: pair) { size, aspects in
            SetWheelPainter(rings: rings, pair: pair, aspects: aspects, size: size, equalHouses: equalHouses)
        }
        .accessibilityLabel("Круг, карт: \(rings.count)")
        .accessibilityHint("Те же данные есть в таблицах рядом")
    }
}
