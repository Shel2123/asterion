import EngineBindings
import SwiftUI

/// Tells the time of an event by the clock of the place on that day, so summer time is right in
/// long lists.
struct EventClock {
    let engine: Engine
    let chart: Chart
    let zone: String?
    let offset: Int32

    @MainActor
    init(_ engine: Engine, _ member: SetMember, _ chart: Chart) {
        self.engine = engine
        self.chart = chart
        zone = member.draft?.time.zone
        offset = member.draft?.time.offsetSeconds ?? 0
    }

    func text(_ event: SignEvent) -> String {
        if let zone, let time = try? engine.timeAt(jdUt: event.jdUt, zone: zone) {
            let mark = time.offsetSeconds == offset ? "" : " [\(TimeText.offset(time.offsetSeconds))]"
            return TimeText.full(time.local) + mark
        }
        let civil = try? engine.civil(moment: Moment(jdUt: event.jdUt, offsetSeconds: offset))
        return civil.map(TimeText.full) ?? ""
    }
}

/// What happens, how far it is, and when.
struct EventRow: View {
    let event: SignEvent
    let clock: EventClock

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 0) {
                what
                Spacer(minLength: 4)
                if let way = event.distance {
                    Text(Degrees.way(way)).monospacedDigit().foregroundStyle(.secondary)
                        .help("Нужно пройти \(Degrees.way(way))")
                }
            }
            Text(clock.text(event)).monospacedDigit().font(.system(size: 11)).foregroundStyle(.secondary)
        }
    }

    private func planet(_ body: Planet, _ retrograde: Bool) -> Text {
        let mark = retrograde ? Text(" R").font(.system(size: 9, weight: .bold)).foregroundStyle(Palette.hard) : Text("")
        return Text("\(Glyph.planet(body, size: 17))\(mark)")
    }

    private var what: Text {
        let actor = planet(event.body, event.retrograde)
        let sign = Glyph.sign(clock.chart.positions.first { $0.body == event.body }?.longitude ?? 0)
        let degree = Text(ZodiacDegree(event.longitude).short).monospacedDigit()
        switch event.kind {
        case .enters: return Text("\(actor) входит в \(sign)")
        case .leaves: return Text("\(actor) выходит из \(sign)")
        case .turnsRetrograde: return Text("\(Glyph.planet(event.body, size: 17)) поворот R, \(degree) \(sign)")
        case .turnsDirect: return Text("\(Glyph.planet(event.body, size: 17)) поворот D, \(degree) \(sign)")
        case .aspect(let other, let otherRetrograde, _, let angle):
            let style = AspectStyle(angle: angle)
            let symbol = Text(style.symbol).font(style.font(size: 17)).foregroundStyle(style.color)
            let second = planet(other, otherRetrograde)
            // Sotis writes the slower planet first for the past and the faster one for the future.
            return event.jdUt < clock.chart.input.jdUt
                ? Text("\(second) \(actor) → \(symbol) \(degree)") : Text("\(actor) → \(second) \(symbol) \(degree)")
        }
    }
}
