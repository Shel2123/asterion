import EngineBindings
import SwiftUI

/// "Аспекты и рецепции" of two chosen planets.
struct PassageView: View {
    let engine: Engine
    let chart: Chart
    let clock: EventClock
    @AppStorage("significators") private var chosen = Significators()

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 28) {
                picker("1-я планета", chosen.first) { chosen.chooseFirst($0) }
                picker("2-я планета", chosen.second) { chosen.chooseSecond($0) }
            }
            if let (first, second) = chosen.pair {
                switch Result(catching: {
                    try engine.horaryAnalysis(chart: chart, first: first, second: second)
                }) {
                case .success(let analysis): PassageResult(analysis: analysis, clock: clock)
                case .failure(let error):
                    ContentUnavailableView(
                        "Анализ не рассчитан", systemImage: "exclamationmark.triangle",
                        description: Text(message(for: error)))
                }
            } else {
                ContentUnavailableView(
                    "Выберите двух сигнификаторов", systemImage: "circle.grid.2x1",
                    description: Text("По одной планете в каждом ряду."))
            }
        }
        .padding(8)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    private func picker(
        _ title: String, _ selected: Planet?, choose: @escaping (Planet) -> Void
    ) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(title).font(.subheadline).foregroundStyle(.secondary)
            HStack(spacing: 2) {
                ForEach(Significators.choices, id: \.self) { planet in
                    Button { choose(planet) } label: {
                        Glyph.planet(planet, size: 20)
                            .frame(width: 30, height: 28)
                            .background(
                                planet == selected ? Color.accentColor.opacity(0.28) : Palette.ring,
                                in: .rect(cornerRadius: 6))
                    }
                    .buttonStyle(PressButtonStyle())
                    .help(planet.title)
                    .accessibilityLabel(planet.title)
                    .accessibilityAddTraits(planet == selected ? [.isButton, .isSelected] : .isButton)
                }
            }
        }
    }
}

struct PassageResult: View {
    let analysis: HoraryAnalysis
    let clock: EventClock

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                Panel(title: "Аспекты и планеты-передатчики") {
                    if analysis.longTerm || analysis.lines.isEmpty {
                        Text("Аспектов в пределах знака нет.")
                        if analysis.lines.isEmpty { Text("Долгосрочных аспектов нет.") }
                    } else {
                        Text("Аспекты в пределах знака:").foregroundStyle(.secondary)
                    }
                    ForEach(Array(analysis.lines.enumerated()), id: \.offset) { _, line in row(line) }
                }
                Panel(title: "Рецепции") {
                    reception("Первая планета в достоинствах и слабостях второй", analysis.firstInSecond)
                    reception("Вторая планета в достоинствах и слабостях первой", analysis.secondInFirst)
                }
            }
            .textSelection(.enabled)
        }
    }

    @ViewBuilder
    private func row(_ line: HoraryLine) -> some View {
        switch line {
        case .event(let event): EventRow(event: event, clock: clock)
        case .translation(let planet, let possible): mediator("Передача света", planet, possible)
        case .collection(let planet, let possible): mediator("Собирание света", planet, possible)
        case .prohibition(let planet): named("Запрет", planet).foregroundStyle(Palette.hard)
        case .turn(let planet): named("Разворот", planet)
        case .combustion(let planet): named("Сожжение Солнцем", planet)
        }
    }

    private func named(_ title: String, _ planet: Planet) -> some View {
        Text("\(title) — \(Glyph.planet(planet, size: 17)) \(planet.title)").fontWeight(.medium)
    }

    @ViewBuilder
    private func mediator(_ title: String, _ planet: Planet, _ possible: [Planet]) -> some View {
        named(title, planet)
        if !possible.isEmpty {
            Text("Возможен запрет — \(possible.map(\.title).joined(separator: ", "))")
                .foregroundStyle(Palette.hard)
        }
    }

    private func reception(_ title: String, _ held: [Dignity]) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(title).foregroundStyle(.secondary)
            if held.isEmpty {
                Text("Нет")
            } else {
                HStack(spacing: 10) {
                    ForEach(held, id: \.self) { dignity in
                        Text(dignity.place).foregroundStyle(dignity.isDebility ? Palette.hard : Palette.green)
                    }
                }
            }
        }
    }
}

extension Dignity {
    /// "In what": the words Sotis uses for receptions.
    var place: String {
        switch self {
        case .domicile: "в обители"
        case .exaltation: "в экзальтации"
        case .triplicity: "в триплицитете"
        case .term: "в терме"
        case .face: "в фасе"
        case .detriment: "в изгнании"
        case .fall: "в падении"
        }
    }
}
