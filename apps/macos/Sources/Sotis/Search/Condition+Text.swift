import EngineBindings

extension PairMember {
    /// Planets and points, then cusps.
    static let all: [PairMember] = Body.all.map { .body($0) } + (UInt8(1)...12).map { .cusp($0) }
}

extension Condition {
    var text: String {
        switch self {
        case .inSign(let object, let signs, let absent):
            "\(object.title) \(absent ? "не " : "")в знаке: \(signs.map { ZodiacDegree.names[Int($0)] }.joined(separator: ", "))"
        case .inHouse(let object, let houses, let absent):
            "\(object.title) \(absent ? "не " : "")в доме: \(houses.map(roman).joined(separator: ", "))"
        case .inDegree(let object, let degree):
            "\(object.title) в градусе: \(degree % 30 + 1)-й, \(ZodiacDegree.names[Int(degree / 30)])"
        case .motion(let object, let retrograde):
            "\(object.title) \(retrograde ? "ретроградна" : "директна")"
        case .aspect(let first, let second, let angles, let orb, let absent):
            "\(first.title) — \(second.title), \(absent ? "нет аспектов" : "аспект") "
                + "\(angles.map { "\(Self.number($0))°" }.joined(separator: ", ")), орбис \(Self.number(orb))°"
        }
    }

    static func number(_ value: Double) -> String {
        value == value.rounded() ? "\(Int(value))" : "\(value)"
    }
}
