import SwiftUI

/// Acts when the mouse button goes down, as tabs in other Mac apps do.
struct PressButtonStyle: PrimitiveButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        PressArea(configuration: configuration)
    }

    private struct PressArea: View {
        let configuration: Configuration
        @GestureState private var isPressed = false

        var body: some View {
            configuration.label
                .contentShape(.rect)
                .gesture(
                    DragGesture(minimumDistance: 0)
                        .updating($isPressed) { _, state, _ in state = true }
                )
                .onChange(of: isPressed) {
                    if isPressed { configuration.trigger() }
                }
        }
    }
}
