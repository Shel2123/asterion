import EngineBindings

/// How a chart in the editor is linked to the others of its tab.
struct ChartLink: Equatable {
    /// Nil for a chart that is not in the set yet.
    var id: UInt32?
    var kind: ChartKind
    var bases: [UInt32]
    var converse = false
    var crossOrbs: OrbScheme
    /// The record the data came from.
    var clientID: Int64?

    var isComplete: Bool {
        switch kind {
        case .composite, .average: bases.count >= 2
        case .arcProgression(let degrees, let lifeAmount, _): bases.count == 1 && degrees > 0 && lifeAmount > 0
        case .progression(let amount, _, let lifeAmount, _): bases.count == 1 && amount > 0 && lifeAmount > 0
        default: bases.count == kind.leastBases
        }
    }
}
