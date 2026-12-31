import EngineBindings
import SwiftUI

/// Planets by elements and crosses.
struct CrossesPanel: View {
    /// The schemes of Sotis.
    enum Scheme: String, CaseIterable {
        case planets, withAngles, goloushkin

        var title: String {
            switch self {
            case .planets: "Схема МАА"
            case .withAngles: "Схема МАА с MC и Asc"
            case .goloushkin: "Схема А. В. Голоушкина"
            }
        }
    }

    let engine: Engine
    let chart: Chart
    @AppStorage("crossesScheme") private var scheme = Scheme.planets

    private static let elements = ["Огонь", "Воздух", "Вода", "Земля"]
    /// The order of the rows: fire, air, water, earth.
    private static let rows = [0, 2, 3, 1]
    private static let crosses = ["Кард.", "Фикс.", "Мут."]

    var body: some View {
        let found = engine.crosses(chart: chart, withAngles: scheme == .withAngles)
        Panel(title: "Кресты и стихии") {
            Picker("Схема", selection: $scheme) {
                ForEach(Scheme.allCases, id: \.self) { Text($0.title).tag($0) }
            }
            .labelsHidden()
            table(found.signs)
            if scheme == .goloushkin {
                sums(found.signs)
            } else {
                let signs = found.leading.map { ZodiacDegree.names[Int($0)] }.joined(separator: ", ")
                Text("Синтез: \(signs.isEmpty ? "нет" : signs)")
            }
        }
    }

    private func table(_ signs: [SignCount]) -> some View {
        Grid(horizontalSpacing: 10, verticalSpacing: 4) {
            GridRow {
                Text("")
                ForEach(Self.crosses, id: \.self) { Text($0).foregroundStyle(.secondary) }
                Text("Всего").foregroundStyle(.secondary)
            }
            ForEach(Self.rows.enumerated().map { ($0.offset, $0.element) }, id: \.1) { place, element in
                GridRow {
                    Text(Self.elements[place]).foregroundStyle(Palette.element(ofSign: element))
                        .gridColumnAlignment(.leading)
                    ForEach(0..<3, id: \.self) { cross in
                        // The only sign of this element and this cross.
                        if let sign = (0..<12).first(where: { $0 % 4 == element && $0 % 3 == cross }) {
                            Text(text([signs[sign]])).help(ZodiacDegree.names[sign])
                        }
                    }
                    Text(text(signs.of(element, 4))).bold()
                }
            }
            GridRow {
                Text("Всего").foregroundStyle(.secondary)
                ForEach(0..<3, id: \.self) { Text(text(signs.of($0, 3))).bold() }
                Text(text(signs)).bold()
            }
        }
        .monospacedDigit()
    }

    private func sums(_ signs: [SignCount]) -> some View {
        let sum = { (a: Int, b: Int) in text(signs.of(a, 4) + signs.of(b, 4)) }
        return VStack(alignment: .leading, spacing: 2) {
            Text("Ян \(sum(0, 2)) / \(sum(1, 3)) Инь")
            Text("Рациональность \(sum(1, 2)) / \(sum(0, 3)) Иррациональность")
            Text("Самодостаточность \(sum(0, 1)) / \(sum(2, 3)) Коммуникативность")
        }
        .monospacedDigit()
    }

    /// The scheme of Goloushkin tells apart the seven planets and marks the lights.
    private func text(_ signs: [SignCount]) -> String {
        let all = signs.reduce(0) { $0 + $1.all }
        guard scheme == .goloushkin else { return "\(all)" }
        let classical = signs.reduce(0) { $0 + $1.classical }
        let lights = signs.reduce(0) { $0 + $1.lights }
        return "\(classical) (\(all))" + String(repeating: "*", count: Int(lights))
    }
}

extension [SignCount] {
    /// Signs of one element (`step` 4) or one cross (`step` 3).
    fileprivate func of(_ rest: Int, _ step: Int) -> [SignCount] {
        stride(from: rest, to: count, by: step).map { self[$0] }
    }
}
