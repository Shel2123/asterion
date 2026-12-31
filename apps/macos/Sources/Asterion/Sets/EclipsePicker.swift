import EngineBindings
import SwiftUI

/// Eclipses of ten years, from the one before the chosen year, with the filters of Sotis.
struct EclipsePicker: View {
    let engine: Engine
    let choose: (Eclipse) -> Void
    @State private var year: Int
    @State private var found: [Eclipse] = []
    @State private var problem: String?
    @State private var showsSolar = true
    @State private var showsLunar = true
    @State private var kinds = Set(EclipseKind.all)
    @Environment(\.dismiss) private var dismiss

    /// The bundled ephemeris has these years.
    private static let years = 1801...2398
    private static let span = 10

    init(engine: Engine, year: Int, choose: @escaping (Eclipse) -> Void) {
        self.engine = engine
        self.choose = choose
        _year = State(initialValue: min(max(year, Self.years.lowerBound), Self.years.upperBound))
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Stepper(value: $year, in: Self.years, step: Self.span) {
                TextField("Год", value: $year, format: .number.grouping(.never)).frame(width: 90)
            }
            HStack {
                Toggle("Солнечные", isOn: $showsSolar)
                Toggle("Лунные", isOn: $showsLunar)
            }
            HStack {
                ForEach(EclipseKind.all, id: \.self) { kind in
                    Toggle(kind.letter, isOn: isShown(kind)).help(kind.title).accessibilityLabel(kind.title)
                }
            }
            if let problem { Text(problem).foregroundStyle(Palette.hard) }
            List(shown, id: \.jdUt) { eclipse in
                Button {
                    choose(eclipse)
                    dismiss()
                } label: {
                    row(eclipse).frame(maxWidth: .infinity, alignment: .leading).contentShape(.rect)
                }
                .buttonStyle(.plain)
            }
        }
        .padding(10)
        .frame(width: 400, height: 460)
        .task(id: year) { await load() }
    }

    private var shown: [Eclipse] {
        found.filter { ($0.isSolar ? showsSolar : showsLunar) && kinds.contains($0.kind) }
    }

    private func isShown(_ kind: EclipseKind) -> Binding<Bool> {
        Binding {
            kinds.contains(kind)
        } set: {
            if $0 { kinds.insert(kind) } else { kinds.remove(kind) }
        }
    }

    private func row(_ eclipse: Eclipse) -> some View {
        VStack(alignment: .leading, spacing: 1) {
            let utc = try? engine.civil(moment: Moment(jdUt: eclipse.jdUt, offsetSeconds: 0))
            Text("\(utc.map(TimeText.full) ?? "") UTC").monospacedDigit()
            let saros = eclipse.saros.map { ", сарос \($0)" } ?? ""
            Text("\(eclipse.isSolar ? "Солнечное" : "Лунное"), \(eclipse.kind.title.lowercased())\(saros)")
                .font(.caption).foregroundStyle(.secondary)
        }
    }

    private func load() async {
        // Typing a year changes it several times.
        try? await Task.sleep(for: .milliseconds(200))
        guard !Task.isCancelled else { return }
        guard Self.years.contains(year) else {
            (found, problem) = ([], "Годы от \(Self.years.lowerBound) до \(Self.years.upperBound).")
            return
        }
        let first = max(year - 1, Self.years.lowerBound)
        let last = min(year + Self.span - 1, Self.years.upperBound)
        let engine = engine
        let result = await Task.detached { Result { try Self.eclipses(engine, first, last) } }.value
        guard !Task.isCancelled else { return }
        switch result {
        case .success(let list): (found, problem) = (list, nil)
        case .failure(let error): (found, problem) = ([], message(for: error))
        }
    }

    private nonisolated static func eclipses(_ engine: Engine, _ first: Int, _ last: Int) throws -> [Eclipse] {
        let newYear = { (year: Int) in
            let local = Civil(year: Int16(year), month: 1, day: 1, hour: 0, minute: 0, second: 0)
            return try engine.moment(local: local, offsetSeconds: 0).jdUt
        }
        return try engine.eclipses(from: newYear(first), to: newYear(last + 1))
    }
}
