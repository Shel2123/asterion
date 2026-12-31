import AppKit
import EngineBindings
import SwiftUI

/// A planet of one of the charts on the wheel.
struct WheelPlanet: Equatable {
    let ring: UInt32
    let body: Planet
}

/// What the wheel shows: the drawing, and what lies where on it.
@MainActor
protocol WheelDrawing {
    func draw(in context: inout GraphicsContext)
    /// From the upper things to the lower ones.
    var targets: [WheelTarget] { get }
}

/// The wheel on the screen. It answers to the mouse the way the user chose.
struct LiveWheel: View {
    /// Aspects of every line on the wheel, before a planet is highlighted.
    let aspects: [Aspect]
    /// The charts that the aspects go from and to.
    let pair: OpenChart.Pair
    let draw: (CGSize, [Aspect]) -> WheelDrawing?
    @AppStorage(WheelHints.key) private var stored = Data()
    @State private var hint: (text: String, at: CGPoint)?
    @State private var chosen: WheelPlanet?
    @State private var list: (text: String, at: CGPoint)?

    var body: some View {
        GeometryReader { area in
            let shown = chosen.map(aspects(of:)) ?? aspects
            Canvas { context, size in draw(size, shown)?.draw(in: &context) }
                .contentShape(.rect)
                .onContinuousHover { phase in
                    guard case .active(let point) = phase else { return (hint, list) = (nil, nil) }
                    hint = text(at: point, area.size).map { ($0, point) }
                }
                .gesture(SpatialTapGesture().onEnded { click(at: $0.location, area.size) })
                .overlay(alignment: .topLeading) { if let hint, list == nil { bubble(hint.text, hint.at, area.size) } }
                .overlay(alignment: .topLeading) { if let list { bubble(list.text, list.at, area.size) } }
        }
        .aspectRatio(1, contentMode: .fit)
        // The planet or its chart may be gone.
        .onChange(of: pair) { (chosen, list) = (nil, nil) }
    }

    private func aspects(of planet: WheelPlanet) -> [Aspect] {
        aspects.filter {
            $0.first == .body(planet.body) && pair.first == planet.ring
                || $0.second == .body(planet.body) && pair.second == planet.ring
        }
    }

    private func thing(at point: CGPoint, _ size: CGSize) -> WheelTarget.Thing? {
        draw(size, chosen.map(aspects(of:)) ?? aspects)?.targets.at(point)?.thing
    }

    private func text(at point: CGPoint, _ size: CGSize) -> String? {
        guard let thing = thing(at: point, size) else { return nil }
        let hints = WheelHints(stored: stored)
        return thing.hint(
            hints.text(thing.element, .init(NSEvent.modifierFlags)), aspects: planet(thing).map(aspects(of:)) ?? [])
    }

    private func planet(_ thing: WheelTarget.Thing) -> WheelPlanet? {
        if case .body(let position, let ring) = thing { WheelPlanet(ring: ring, body: position.body) } else { nil }
    }

    /// A click past the planets takes everything back.
    private func click(at point: CGPoint, _ size: CGSize) {
        let hadList = list != nil
        list = nil
        guard let thing = thing(at: point, size), let planet = planet(thing) else { return chosen = nil }
        switch WheelHints(stored: stored).click(.init(NSEvent.modifierFlags)) {
        case .nothing: break
        case .highlight: chosen = chosen == planet ? nil : planet
        case .aspects: if !hadList { list = thing.hint(.aspects, aspects: aspects(of: planet)).map { ($0, point) } }
        }
    }

    /// Stays inside the wheel: on the other side of the mouse when there is no room.
    private func bubble(_ text: String, _ point: CGPoint, _ size: CGSize) -> some View {
        let (isRight, isLow) = (point.x > size.width / 2, point.y > size.height / 2)
        return Text(text)
            .font(.system(size: 11))
            .padding(.horizontal, 8)
            .padding(.vertical, 5)
            .background(.regularMaterial, in: .rect(cornerRadius: 6))
            .overlay { RoundedRectangle(cornerRadius: 6).strokeBorder(Palette.line.opacity(0.6)) }
            .fixedSize()
            .padding(isRight ? .trailing : .leading, isRight ? size.width - point.x + 10 : point.x + 14)
            .padding(isLow ? .bottom : .top, isLow ? size.height - point.y + 10 : point.y + 14)
            .frame(
                width: size.width, height: size.height,
                alignment: Alignment(horizontal: isRight ? .trailing : .leading, vertical: isLow ? .bottom : .top))
            .allowsHitTesting(false)
    }
}
