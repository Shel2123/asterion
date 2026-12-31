import SwiftUI

extension EnvironmentValues {
    /// The panel stands in a frame of a screen profile, so it fills it and shrinks what is too wide.
    @Entry var fillsPanel = false
}

/// A titled block of the chart screen.
struct Panel<Content: View>: View {
    let title: String
    /// The content scrolls and fits any width by itself.
    var isFlexible = false
    @ViewBuilder let content: Content
    @Environment(\.fillsPanel) private var fillsPanel

    var body: some View {
        if fillsPanel { filled } else { plain }
    }

    private var filled: some View {
        VStack(alignment: .leading, spacing: 5) {
            Text(title).font(.subheadline.weight(.semibold)).lineLimit(1).minimumScaleFactor(0.6)
            if isFlexible {
                VStack(alignment: .leading, spacing: 7) { content }
            } else {
                FittedContent { VStack(alignment: .leading, spacing: 7) { content } }
            }
        }
        .font(.system(size: 12))
        .padding(8)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(Palette.paper, in: .rect(cornerRadius: 9))
        .overlay { RoundedRectangle(cornerRadius: 9).strokeBorder(Palette.line.opacity(0.6)) }
    }

    private var plain: some View {
        VStack(alignment: .leading, spacing: 7) {
            Text(title).font(.subheadline.weight(.semibold))
            content
        }
        .font(.system(size: 12))
        .padding(10)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Palette.paper, in: .rect(cornerRadius: 9))
        .overlay { RoundedRectangle(cornerRadius: 9).strokeBorder(Palette.line.opacity(0.6)) }
    }
}
