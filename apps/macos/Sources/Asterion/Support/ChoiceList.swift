import SwiftUI

/// Choices under a form field. Each takes clicks on its whole width and height. They share one row
/// of the form, because a form keeps the margins of its rows out of reach of the buttons.
struct ChoiceList<Item: Hashable, Content: View>: View {
    let items: [Item]
    let choose: (Item) -> Void
    @ViewBuilder let label: (Item) -> Content

    var body: some View {
        VStack(spacing: 0) {
            ForEach(items, id: \.self) { item in
                if item != items.first { Divider() }
                Button { choose(item) } label: { label(item) }
                    .buttonStyle(ChoiceButtonStyle())
            }
        }
        .padding(.vertical, -8)
    }
}
