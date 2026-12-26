import EngineBindings
import Foundation

/// A condition while it is being filled in.
struct ConditionDraft: Identifiable {
    enum Kind: CaseIterable {
        case sign, house, degree, motion, aspect

        var title: String {
            switch self {
            case .sign: "Планета или куспид в знаке"
            case .house: "Планета в доме"
            case .degree: "Планета или куспид в градусе"
            case .motion: "Ретроградная планета"
            case .aspect: "Аспект"
            }
        }

        var objects: [PairMember] {
            switch self {
            case .sign, .degree, .aspect: PairMember.all
            case .house: Planet.all.map { .body($0) }
            case .motion: Planet.all.filter(\.showsRetrograde).map { .body($0) }
            }
        }
    }

    let id = UUID()
    let kind: Kind
    /// The place in the list; nil for a new condition.
    var index: Int?
    var object = PairMember.body(.sun)
    var second = PairMember.body(.moon)
    var signs: Set<UInt8> = []
    var houses: Set<UInt8> = []
    var isAbsent = false
    var sign: UInt8 = 0
    /// 1...30, as people count degrees.
    var degree = 1
    var isRetrograde = true
    var angles = "0 60 90 120 180"
    var orb = 5

    init(_ kind: Kind) { self.kind = kind }

    init(_ condition: Condition, index: Int) {
        switch condition {
        case .inSign(let object, let signs, let absent):
            self.init(.sign)
            (self.object, self.signs, isAbsent) = (object, Set(signs), absent)
        case .inHouse(let object, let houses, let absent):
            self.init(.house)
            (self.object, self.houses, isAbsent) = (object, Set(houses), absent)
        case .inDegree(let object, let degree):
            self.init(.degree)
            (self.object, sign, self.degree) = (object, UInt8(degree / 30), Int(degree % 30) + 1)
        case .motion(let object, let retrograde):
            self.init(.motion)
            (self.object, isRetrograde) = (object, retrograde)
        case .aspect(let first, let second, let angles, let orb, let absent):
            self.init(.aspect)
            (object, self.second, isAbsent) = (first, second, absent)
            self.angles = angles.map(Condition.number).joined(separator: " ")
            self.orb = Int(orb)
        }
        self.index = index
    }

    private var numbers: [Double]? {
        let parts = angles.split(whereSeparator: \.isWhitespace).map { Double($0.replacing(",", with: ".")) }
        guard !parts.isEmpty, !parts.contains(where: { $0 == nil || !(0...180).contains($0!) }) else { return nil }
        return parts.compactMap(\.self)
    }

    /// Nil until everything needed is filled in.
    var condition: Condition? {
        switch kind {
        case .sign: signs.isEmpty ? nil : .inSign(object: object, signs: Data(signs.sorted()), absent: isAbsent)
        case .house: houses.isEmpty ? nil : .inHouse(object: object, houses: Data(houses.sorted()), absent: isAbsent)
        case .degree: .inDegree(object: object, degree: UInt16(sign) * 30 + UInt16(degree - 1))
        case .motion: .motion(object: object, retrograde: isRetrograde)
        case .aspect:
            object == second
                ? nil
                : numbers.map {
                    .aspect(first: object, second: second, angles: $0, orb: Double(orb), absent: isAbsent)
                }
        }
    }
}
