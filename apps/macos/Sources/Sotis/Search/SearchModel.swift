import EngineBindings
import Foundation
import Observation

/// Goes through the records one by one, so it can show progress and be stopped.
@MainActor @Observable
final class SearchModel {
    struct Summary: Equatable {
        /// Records whose charts were compared with the conditions.
        var checked = 0
        var found = 0
        /// Their time is not confirmed, so there is no chart.
        var withoutChart = 0
        var isStopped = false

        var text: String {
            let share = checked == 0 ? 0 : Double(found) / Double(checked) * 100
            var text = "Просмотрено: \(checked), найдено: \(found) (\(share.formatted(.number.precision(.fractionLength(1))))%)."
            if withoutChart > 0 { text += " Пропущено, время не подтверждено: \(withoutChart)." }
            if isStopped { text += " Поиск остановлен." }
            return text
        }
    }

    var request: SearchRequest { didSet { if request != oldValue { keep() } } }
    private(set) var results: [Client] = []
    private(set) var summary: Summary?
    /// From 0 to 1 while the search runs.
    private(set) var progress: Double?
    var errorText: String?

    @ObservationIgnored private let engine: Engine
    /// Nil in tests: nothing is kept between launches.
    @ObservationIgnored private let file: URL?
    @ObservationIgnored private var task: Task<Void, Never>?

    init(engine: Engine, file: URL? = nil) {
        self.engine = engine
        self.file = file
        request = file.flatMap { try? Self.read($0) } ?? SearchRequest()
    }

    static func read(_ file: URL) throws -> SearchRequest {
        try JSONDecoder().decode(SearchRequest.self, from: Data(contentsOf: file))
    }

    func write(_ file: URL) throws {
        try JSONEncoder().encode(request).write(to: file, options: .atomic)
    }

    private func keep() {
        guard let file else { return }
        do { try write(file) } catch { errorText = message(for: error) }
    }

    func start(in collections: [Collection]) {
        task?.cancel()
        task = Task { await run(in: collections) }
    }

    func stop() { task?.cancel() }

    func run(in collections: [Collection]) async {
        let filter = request.filter(collections)
        let conditions = request.conditions
        guard !filter.collections.isEmpty else {
            errorText = "Выберите хотя бы одну базу."
            return
        }
        guard !conditions.isEmpty else {
            errorText = "Добавьте хотя бы одно условие."
            return
        }
        results = []
        var summary = Summary()
        progress = 0
        defer { progress = nil }
        do {
            let engine = engine
            let records = try await Task.detached { try engine.searchRecords(filter: filter) }.value
            for (index, record) in records.enumerated() {
                if Task.isCancelled {
                    summary.isStopped = true
                    break
                }
                let fits = try await Task.detached {
                    try engine.matches(client: record, conditions: conditions)
                }.value
                switch fits {
                case .some(let fits):
                    summary.checked += 1
                    if fits {
                        summary.found += 1
                        results.append(record)
                    }
                case nil: summary.withoutChart += 1
                }
                progress = Double(index + 1) / Double(records.count)
            }
            self.summary = summary
        } catch {
            self.summary = nil
            errorText = message(for: error)
        }
    }

    /// The columns of the file that Sotis writes: name, local time, offset, place, comment.
    func csv() -> String {
        let quoted = { (text: String) in "\"\(text.replacing("\"", with: "\"\""))\"" }
        return results.map { c in
            [
                quoted(c.name),
                c.local.map { "\(TimeText.date($0)) \(TimeText.time($0))" } ?? "",
                c.offsetSeconds.map(TimeText.offset) ?? "",
                c.place.map { Degrees.signed($0.latitude) } ?? "",
                c.place.map { Degrees.signed($0.longitude) } ?? "",
                quoted(c.place?.name ?? ""),
                quoted(c.comment),
            ].joined(separator: ";")
        }
        .joined(separator: "\r\n")
    }
}
