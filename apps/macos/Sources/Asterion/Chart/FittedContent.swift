import SwiftUI

/// Shrinks what is wider than the panel, so nothing is cut off, and stretches a little what is
/// smaller. What is much higher scrolls.
struct FittedContent<Content: View>: View {
    /// A little shrinking is better than a scroll bar.
    private static var leastHeightScale: Double { 0.8 }
    private static var largest: Double { 1.5 }

    @ViewBuilder let content: Content
    @State private var natural = CGSize.zero

    var body: some View {
        GeometryReader { area in
            let scale = scale(in: area.size)
            ScrollView(.vertical) {
                content
                    .fixedSize()
                    .onGeometryChange(for: CGSize.self) { $0.size } action: { natural = $0 }
                    .scaleEffect(scale, anchor: .topLeading)
                    .frame(
                        width: natural == .zero ? nil : natural.width * scale,
                        height: natural == .zero ? nil : natural.height * scale, alignment: .topLeading)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            .scrollIndicators(.automatic)
        }
    }

    private func scale(in area: CGSize) -> Double {
        guard natural.width > 0, natural.height > 0 else { return 1 }
        let byWidth = area.width / natural.width
        let byHeight = area.height / natural.height
        // Only what fits whole is stretched.
        if byWidth > 1 && byHeight > 1 { return min(byWidth, byHeight, Self.largest) }
        let shrunk = min(1, byWidth)
        return byHeight < shrunk && byHeight > shrunk * Self.leastHeightScale ? byHeight : shrunk
    }
}
