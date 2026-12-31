import EngineBindings
import Foundation
import Observation

/// The state of the editor. Time is resolved again only when something it depends on changes, so
/// opening and saving a record never moves its moment.
@MainActor @Observable
final class RecordForm {
    enum ZoneMode: CaseIterable, Identifiable {
        case byPlace, named, fixed
        var id: Self { self }
        var title: String {
            switch self {
            case .byPlace: "По месту"
            case .named: "Выбрать пояс"
            case .fixed: "Смещение вручную"
            }
        }
    }

    enum Resolution: Equatable {
        case incomplete(String)
        case unique(Int32)
        case repeated(first: Int32, second: Int32)
        case skipped
    }

    struct TimeKey: Equatable {
        let date, time, latitude, longitude, zone, offset: String
        let mode: ZoneMode
    }

    var name = ""
    var sex = Sex.unspecified
    var comment = ""
    var date = ""
    var time = ""
    var placeName = ""
    var latitude = ""
    var longitude = ""
    var mode = ZoneMode.byPlace
    var zoneName = "Europe/Moscow"
    var fixedOffset = "+03:00"
    var settings: ChartSettings
    private(set) var resolution = Resolution.incomplete("Введите дату, время и место")
    /// The offset in use. Nil while the user has to choose between two.
    var offset: Int32?

    @ObservationIgnored private let engine: Engine

    /// Without a source the form is empty; a record without a usable time fills what it has.
    init(engine: Engine, client: Client?) throws {
        self.engine = engine
        settings = try client?.settings ?? engine.defaultSettings()
        guard let client else { return }
        name = client.name
        sex = client.sex
        comment = client.comment
        show(client.local)
        if let place = client.place { show(place) }
        if let offset = client.offsetSeconds { show(offset: offset, zone: client.zone) }
    }

    init(engine: Engine, draft: ClientDraft) {
        self.engine = engine
        settings = draft.settings
        fill(draft)
    }

    /// Replaces everything on the form.
    func fill(_ draft: ClientDraft) {
        settings = draft.settings
        name = draft.name
        sex = draft.sex
        comment = draft.comment
        show(draft.time.local)
        show(draft.place)
        show(offset: draft.time.offsetSeconds, zone: draft.time.zone)
    }

    private func show(_ local: Civil?) {
        guard let local else { return }
        date = TimeText.date(local)
        time = TimeText.time(local)
    }

    private func show(_ place: Place) {
        placeName = place.name
        latitude = Coordinate.text(place.latitude, .latitude)
        longitude = Coordinate.text(place.longitude, .longitude)
        savedPlace = (latitude, longitude, place)
    }

    private func show(offset saved: Int32, zone: String?) {
        offset = saved
        resolution = .unique(saved)
        if let zone {
            zoneName = zone
            mode = zone == zoneByPlace ? .byPlace : .named
        } else {
            fixedOffset = TimeText.offset(saved)
            mode = .fixed
        }
    }

    /// Today and now by the clock of the chosen place.
    func setNow() {
        guard let zone else { return }
        let jd = Date.now.timeIntervalSince1970 / 86400 + 2_440_587.5
        if let now = try? engine.timeAt(jdUt: jd, zone: zone) {
            show(now.local)
            refresh()
        }
    }

    /// The clock at the greatest eclipse. The next whole minute, so that the eclipse is not after it.
    func show(eclipse: Eclipse) {
        let jd = ((eclipse.jdUt * 1440 + 1.0 / 60).rounded(.up)) / 1440
        if let zone, let there = try? engine.timeAt(jdUt: jd, zone: zone) {
            show(there.local)
        } else {
            show(try? engine.civil(moment: Moment(jdUt: jd, offsetSeconds: offset ?? 0)))
        }
        refresh()
    }

    /// The fields show seconds; an untouched place keeps its full precision.
    @ObservationIgnored private var savedPlace: (String, String, Place)?

    var timeKey: TimeKey {
        TimeKey(
            date: date, time: time, latitude: latitude, longitude: longitude, zone: zoneName,
            offset: fixedOffset, mode: mode)
    }

    var coordinates: (latitude: Double, longitude: Double)? {
        if let savedPlace, savedPlace.0 == latitude, savedPlace.1 == longitude {
            return (savedPlace.2.latitude, savedPlace.2.longitude)
        }
        guard let lat = Coordinate.parse(latitude, .latitude),
            let lon = Coordinate.parse(longitude, .longitude)
        else { return nil }
        return (lat, lon)
    }

    var zoneByPlace: String? {
        coordinates.flatMap { engine.zoneAt(latitude: $0.latitude, longitude: $0.longitude) }
    }

    var zone: String? {
        switch mode {
        case .byPlace: zoneByPlace
        case .named: zoneName
        case .fixed: nil
        }
    }

    func setPlace(name: String?, latitude: Double, longitude: Double) {
        if let name { placeName = name }
        self.latitude = Coordinate.text(latitude, .latitude)
        self.longitude = Coordinate.text(longitude, .longitude)
        savedPlace = (
            self.latitude, self.longitude,
            Place(name: placeName, latitude: latitude, longitude: longitude)
        )
    }

    func refresh() {
        let previous = offset
        offset = nil
        guard let local = TimeText.civil(date: date, time: time) else {
            resolution = .incomplete("Введите дату как 25.12.2026 и время как 06:54:28")
            return
        }
        guard coordinates != nil else {
            resolution = .incomplete("Выберите город или введите координаты")
            return
        }
        do {
            if mode == .fixed {
                guard let fixed = TimeText.parseOffset(fixedOffset) else {
                    resolution = .incomplete("Введите смещение как +03:00")
                    return
                }
                _ = try engine.moment(local: local, offsetSeconds: fixed)
                resolution = .unique(fixed)
                offset = fixed
                return
            }
            guard let zone else {
                resolution = .incomplete("Пояс для этого места неизвестен, выберите его")
                return
            }
            switch try engine.resolveLocal(zone: zone, local: local) {
            case .unique(let moment):
                resolution = .unique(moment.offsetSeconds)
                offset = moment.offsetSeconds
            case .repeated(let first, let second):
                let both = [first.offsetSeconds, second.offsetSeconds]
                resolution = .repeated(first: both[0], second: both[1])
                offset = previous.flatMap { both.contains($0) ? $0 : nil }
            case .skipped:
                resolution = .skipped
            }
        } catch {
            resolution = .incomplete(message(for: error))
        }
    }

    /// UTC for the check line under the form.
    var utc: Civil? {
        guard let offset, let local = TimeText.civil(date: date, time: time),
            let moment = try? engine.moment(local: local, offsetSeconds: offset)
        else { return nil }
        return try? engine.civil(moment: Moment(jdUt: moment.jdUt, offsetSeconds: 0))
    }

    var draft: ClientDraft? {
        guard let offset, let coordinates, let local = TimeText.civil(date: date, time: time)
        else { return nil }
        return ClientDraft(
            name: name, sex: sex, comment: comment,
            time: TimeChoice(local: local, zone: zone, offsetSeconds: offset),
            place: Place(
                name: placeName, latitude: coordinates.latitude, longitude: coordinates.longitude),
            settings: settings)
    }
}
