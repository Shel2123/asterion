import SwiftUI

struct ChoiceButtonStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        Choice(configuration: configuration)
    }

    private struct Choice: View {
        let configuration: Configuration
        @State private var isHovered = false

        var body: some View {
            configuration.label
                .foregroundStyle(.tint)
                .padding(.vertical, 9)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background {
                    RoundedRectangle(cornerRadius: 5).fill(.tint)
                        .opacity(configuration.isPressed ? 0.25 : isHovered ? 0.12 : 0)
                        .padding(.horizontal, -6)
                }
                .contentShape(.rect)
                .onHover { isHovered = $0 }
        }
    }
}
