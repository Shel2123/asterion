import SwiftUI

/// Honest mark on tables that still wait for a comparison with Sotis.
struct UncheckedNote: View {
    var body: some View {
        Label(uncheckedNote, systemImage: "questionmark.circle")
            .font(.callout)
            .foregroundStyle(.secondary)
            .help("Правила взяты из программы Sotis, но готовая таблица ещё не сравнивалась с её экраном.")
    }
}
