import SwiftUI

/// Offline map with one mark. With `onPick` a click moves the mark.
struct PlaceMap: View {
    /// The middle of the map; the mark is there too.
    let latitude: Double
    let longitude: Double
    /// False while no place is chosen.
    var hasMark = true
    var onPick: ((_ latitude: Double, _ longitude: Double) -> Void)?

    /// Points per degree.
    @State private var scale = 9.0
    @State private var pan = CGSize.zero
    @GestureState private var drag = CGSize.zero
    @GestureState private var pinch = 1.0

    var body: some View {
        GeometryReader { proxy in
            let transform = transform(for: proxy.size)
            Canvas { context, size in
                context.fill(Path(CGRect(origin: .zero, size: size)), with: .color(Palette.water.opacity(0.16)))
                let land = WorldOutline.path.applying(transform)
                context.fill(land, with: .color(Palette.ring), style: FillStyle(eoFill: true))
                context.stroke(land, with: .color(Palette.line), lineWidth: 0.7)
                guard hasMark else { return }
                let mark = CGPoint(x: longitude, y: -latitude).applying(transform)
                context.fill(dot(mark, 7), with: .color(.white))
                context.fill(dot(mark, 5), with: .color(Palette.hard))
            }
            .contentShape(.rect)
            .gesture(
                DragGesture(minimumDistance: 4)
                    .updating($drag) { value, state, _ in state = value.translation }
                    .onEnded { pan.width += $0.translation.width; pan.height += $0.translation.height }
            )
            .simultaneousGesture(
                MagnifyGesture()
                    .updating($pinch) { value, state, _ in state = value.magnification }
                    .onEnded { zoom(by: $0.magnification) }
            )
            .onTapGesture { pick($0, transform) }
            .accessibilityElement()
            .accessibilityLabel("Карта места")
        }
        .overlay(alignment: .bottomTrailing) {
            HStack {
                Button("Отдалить", systemImage: "minus") { zoom(by: 0.5) }
                Button("Приблизить", systemImage: "plus") { zoom(by: 2) }
            }
            .labelStyle(.iconOnly)
            .padding(8)
        }
        .onChange(of: [latitude, longitude]) { pan = .zero }
    }

    private func transform(for size: CGSize) -> CGAffineTransform {
        let factor = pinch * scale
        // Degrees of longitude are shorter away from the equator.
        let across = factor * max(0.2, cos(latitude * .pi / 180))
        return CGAffineTransform(
            a: across, b: 0, c: 0, d: factor,
            tx: size.width / 2 + pan.width * pinch + drag.width - longitude * across,
            ty: size.height / 2 + pan.height * pinch + drag.height + latitude * factor)
    }

    private func dot(_ center: CGPoint, _ radius: Double) -> Path {
        Path(ellipseIn: CGRect(x: center.x - radius, y: center.y - radius, width: 2 * radius, height: 2 * radius))
    }

    private func zoom(by factor: Double) {
        let new = min(max(scale * factor, 1.5), 300)
        pan.width *= new / scale
        pan.height *= new / scale
        scale = new
    }

    private func pick(_ location: CGPoint, _ transform: CGAffineTransform) {
        let point = location.applying(transform.inverted())
        guard abs(point.y) <= 90, abs(point.x) <= 180 else { return }
        onPick?(-point.y, point.x)
    }
}
