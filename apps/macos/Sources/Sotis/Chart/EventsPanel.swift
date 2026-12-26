import EngineBindings
import SwiftUI

/// "События в пределах знака".
struct EventsPanel: View {
    let chart: Chart
    let events: [SignEvent]
    let offset: Int32
    let zone: String?
    let engine: Engine

    var body: some View {
        Panel(title: "События в пределах знака") {
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 5) {
                    section("Предшествующие события", events.filter { $0.jdUt < chart.input.jdUt })
                    section("Последующие события", events.filter { $0.jdUt >= chart.input.jdUt })
                }
            }
        }
    }

    @ViewBuilder
    private func section(_ title: String, _ list: [SignEvent]) -> some View {
        Text(title).font(.system(size: 11)).foregroundStyle(.secondary).padding(.top, 3)
        ForEach(list, id: \.self) { event in
            let isPast = event.jdUt < chart.input.jdUt
            VStack(alignment: .leading, spacing: 0) {
                HStack(spacing: 0) {
                    what(event, isPast: isPast)
                    Spacer(minLength: 4)
                    if let way = event.distance {
                        Text(Degrees.way(way)).monospacedDigit().foregroundStyle(.secondary)
                            .help("Нужно пройти \(Degrees.way(way))")
                    }
                }
                Text(moment(event)).monospacedDigit().font(.system(size: 11)).foregroundStyle(.secondary)
            }
            .textSelection(.enabled)
        }
    }

    private func planet(_ body: Planet, _ retrograde: Bool) -> Text {
        let mark = retrograde ? Text(" R").font(.system(size: 9, weight: .bold)).foregroundStyle(Palette.hard) : Text("")
        return Text("\(Glyph.planet(body, size: 17))\(mark)")
    }

    private func what(_ event: SignEvent, isPast: Bool) -> Text {
        let actor = planet(event.body, event.retrograde)
        let sign = Glyph.sign(chart.positions.first { $0.body == event.body }?.longitude ?? 0)
        let degree = Text(ZodiacDegree(event.longitude).short).monospacedDigit()
        switch event.kind {
        case .enters: return Text("\(actor) входит в \(sign)")
        case .leaves: return Text("\(actor) выходит из \(sign)")
        case .turnsRetrograde: return Text("\(Glyph.planet(event.body, size: 17)) поворот R, \(degree) \(sign)")
        case .turnsDirect: return Text("\(Glyph.planet(event.body, size: 17)) поворот D, \(degree) \(sign)")
        case .aspect(let other, let otherRetrograde, let angle):
            let style = AspectStyle(angle: angle)
            let symbol = Text(style.symbol).font(style.font(size: 17)).foregroundStyle(style.color)
            let second = planet(other, otherRetrograde)
            // Sotis writes the slower planet first for the past and the faster one for the future.
            return isPast
                ? Text("\(second) \(actor) → \(symbol) \(degree)") : Text("\(actor) → \(second) \(symbol) \(degree)")
        }
    }

    /// By the clock of the place on that day, so summer time is right in long lists.
    private func moment(_ event: SignEvent) -> String {
        if let zone, let time = try? engine.timeAt(jdUt: event.jdUt, zone: zone) {
            let mark = time.offsetSeconds == offset ? "" : " [\(TimeText.offset(time.offsetSeconds))]"
            return TimeText.full(time.local) + mark
        }
        let civil = try? engine.civil(moment: Moment(jdUt: event.jdUt, offsetSeconds: offset))
        return civil.map(TimeText.full) ?? ""
    }
}
