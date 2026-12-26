import SwiftUI

/// `3°21′43″ ♑` with the sign in the colour of its element.
struct DegreeText: View {
    let longitude: Double

    var body: some View {
        let degree = ZodiacDegree(longitude)
        HStack(spacing: 4) {
            Text(degree.text).monospacedDigit()
            Text(degree.glyph)
                .font(.custom("Apple Symbols", size: 17, relativeTo: .body))
                .foregroundStyle(Palette.element(ofSign: degree.sign))
        }
        .accessibilityElement()
        .accessibilityLabel("\(degree.text) \(degree.name)")
    }
}
