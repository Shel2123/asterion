import EngineBindings
import SwiftUI

/// The screen of a profile with its panels as boxes, which are moved and stretched with the mouse.
struct DesignCanvas: View {
    let model: AppModel
    let design: ProfileDesign
    /// The panel under the mouse and where it would stand now.
    @State private var moved: (id: UInt32, place: CGRect)?

    var body: some View {
        GeometryReader { area in
            let placement = PanelPlacement(screen: design.current, size: area.size)
            ZStack(alignment: .topLeading) {
                Palette.ring.contentShape(.rect).onTapGesture { design.panelID = nil }
                ForEach(design.current.panels, id: \.id) { panel in
                    let place = moved?.id == panel.id ? moved!.place : placement.frame(panel)
                    box(panel, size: place.size)
                        .overlay(alignment: .bottomTrailing) { handle(panel, placement) }
                        .frame(width: place.width, height: place.height)
                        .offset(x: place.minX, y: place.minY)
                        .gesture(drag(panel, placement, stretches: false))
                }
            }
            .clipped()
        }
        .border(Palette.line)
    }

    private func box(_ panel: ProfilePanel, size: CGSize) -> some View {
        let isChosen = panel.id == design.panelID
        return VStack(spacing: 3) {
            if size.height > 46 { Image(systemName: panel.content.symbol).foregroundStyle(.secondary) }
            Text(panel.content.title).font(.system(size: 11)).multilineTextAlignment(.center)
                .minimumScaleFactor(0.7)
        }
        .padding(4)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(isChosen ? Color.accentColor.opacity(0.18) : Palette.paper, in: .rect(cornerRadius: 6))
        .overlay {
            RoundedRectangle(cornerRadius: 6)
                .strokeBorder(isChosen ? Color.accentColor : Palette.line, lineWidth: isChosen ? 2 : 1)
        }
        .padding(2)
        .contentShape(.rect)
        .onTapGesture { design.panelID = panel.id }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(isChosen ? [.isButton, .isSelected] : .isButton)
    }

    private func handle(_ panel: ProfilePanel, _ placement: PanelPlacement) -> some View {
        Image(systemName: "arrow.down.right")
            .font(.system(size: 9, weight: .bold))
            .foregroundStyle(.secondary)
            .frame(width: 18, height: 18)
            .contentShape(.rect)
            .highPriorityGesture(drag(panel, placement, stretches: true))
            .help("Потяните, чтобы изменить размер")
            .accessibilityHidden(true)
    }

    private func drag(_ panel: ProfilePanel, _ placement: PanelPlacement, stretches: Bool) -> some Gesture {
        DragGesture(minimumDistance: 2, coordinateSpace: .global)
            .onChanged { value in
                design.panelID = panel.id
                var place = placement.frame(panel)
                if stretches {
                    place.size.width = max(place.width + value.translation.width, 20)
                    place.size.height = max(place.height + value.translation.height, 20)
                } else {
                    place = place.offsetBy(dx: value.translation.width, dy: value.translation.height)
                }
                let others = design.current.panels.filter { $0.id != panel.id }.map(placement.frame)
                let edges = others + [CGRect(origin: .zero, size: placement.size)]
                moved = (panel.id, stretches ? place.stretched(to: edges) : place.moved(to: edges))
            }
            .onEnded { _ in
                guard let moved else { return }
                self.moved = nil
                model.perform { try design.place(moved.id, placement.frame(at: moved.place)) }
            }
    }
}

/// Edges close to each other become one line.
extension CGRect {
    private static let reach: CGFloat = 6

    func moved(to others: [CGRect]) -> CGRect {
        let across = others.flatMap { [$0.minX, $0.maxX] }
        let down = others.flatMap { [$0.minY, $0.maxY] }
        return offsetBy(dx: Self.shift([minX, maxX], to: across), dy: Self.shift([minY, maxY], to: down))
    }

    func stretched(to others: [CGRect]) -> CGRect {
        let wider = Self.shift([maxX], to: others.flatMap { [$0.minX, $0.maxX] })
        let higher = Self.shift([maxY], to: others.flatMap { [$0.minY, $0.maxY] })
        return CGRect(x: minX, y: minY, width: width + wider, height: height + higher)
    }

    /// The smallest step that puts one of the edges on a line, or none when all lines are far.
    private static func shift(_ edges: [CGFloat], to lines: [CGFloat]) -> CGFloat {
        let steps = edges.flatMap { edge in lines.map { $0 - edge } }
        guard let least = steps.min(by: { abs($0) < abs($1) }), abs(least) <= reach else { return 0 }
        return least
    }
}
