import EngineBindings
import SwiftUI

/// Type of a chart and what it is based on.
struct LinkFields: View {
    let model: AppModel
    let tab: OpenChart
    @Binding var link: ChartLink
    let form: RecordForm
    @State private var isPicking = false

    var body: some View {
        Form {
            Section {
                Picker("Тип карты", selection: Binding(get: { Choice(link.kind) }, set: change)) {
                    ForEach(choices, id: \.self) { Text($0.title) }
                }
                numbers
                if link.kind.hasConverse { Toggle("Обратная карта", isOn: $link.converse) }
            }
            switch link.kind {
            case .natal: natal
            case .composite, .average: severalBases
            default: oneBase
            }
            Section("Аспекты к другим картам") { OrbEditor(scheme: $link.crossOrbs) }
        }
        .formStyle(.grouped)
    }

    // MARK: Base charts

    /// Charts that do not depend on this one.
    private var possible: [SetMember] {
        guard let id = link.id else { return tab.members }
        let ids = (try? model.engine.possibleBases(charts: model.drafts(of: tab), id: id)) ?? []
        return tab.members.filter { ids.contains($0.id) }
    }

    private var choices: [Choice] {
        switch possible.count {
        case 0: [.natal]
        case 1: Choice.allCases.filter { $0 != .composite && $0 != .average }
        default: Choice.allCases
        }
    }

    private var natal: some View {
        Section {
            Button("Взять из базы данных…") { isPicking = true }
                .popover(isPresented: $isPicking) {
                    RecordPicker(records: model.everything) { client in
                        guard let draft = ClientDraft(client) else { return }
                        form.fill(draft)
                        link.clientID = client.id
                    }
                }
        } footer: {
            Text("Или введите имя, место и время на вкладке «Данные».").frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private var oneBase: some View {
        Section {
            Picker("Опорная карта", selection: Binding(get: { link.bases.first }, set: { link.bases = $0.map { [$0] } ?? [] })) {
                ForEach(possible) { Text("\($0.kind.shortTitle): \($0.titleBesideKind)").tag(UInt32?.some($0.id)) }
            }
            Button("Взять координаты опорной карты") {
                guard let place = link.bases.first.flatMap(tab.member)?.draft?.place else { return }
                form.setPlace(name: place.name, latitude: place.latitude, longitude: place.longitude)
                form.refresh()
            }
        } footer: {
            Text("Место, дата и время события вводятся на вкладке «Данные».").frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private var severalBases: some View {
        Section {
            ForEach(possible) { member in
                Toggle(
                    "\(member.kind.shortTitle): \(member.titleBesideKind)",
                    isOn: Binding(
                        get: { link.bases.contains(member.id) },
                        set: { isOn in
                            link.bases.removeAll { $0 == member.id }
                            if isOn { link.bases.append(member.id) }
                        }))
            }
        } header: {
            Text("Опорные карты, две или больше")
        } footer: {
            Text("Время и место считаются как среднее опорных карт.").frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    // MARK: Numbers of the kind

    @ViewBuilder private var numbers: some View {
        switch link.kind {
        case .return(let planet, _):
            planetPicker(planet) { link.kind = .return(planet: $0, skip: 0) }
            Text("Берётся последнее точное возвращение до даты события. Соседние выбираются над кругом.")
                .font(.callout).foregroundStyle(.secondary)
        case .progression(let amount, let unit, let lifeAmount, let lifeUnit):
            HStack {
                number("Столько после рождения", amount) {
                    link.kind = .progression(amount: $0, unit: unit, lifeAmount: lifeAmount, lifeUnit: lifeUnit)
                }
                period(unit, Period.all) {
                    link.kind = .progression(amount: amount, unit: $0, lifeAmount: lifeAmount, lifeUnit: lifeUnit)
                }
            }
            HStack {
                number("соответствует в жизни", lifeAmount) {
                    link.kind = .progression(amount: amount, unit: unit, lifeAmount: $0, lifeUnit: lifeUnit)
                }
                period(lifeUnit, Period.all) {
                    link.kind = .progression(amount: amount, unit: unit, lifeAmount: lifeAmount, lifeUnit: $0)
                }
            }
        case .direction(let degrees, let unit):
            HStack {
                number("Градусов", degrees) { link.kind = .direction(degrees: $0, period: unit) }
                period(unit, Period.forDirections) { link.kind = .direction(degrees: degrees, period: $0) }
            }
        case .arcDirection(let planet, let dayForYear):
            planetPicker(planet) { link.kind = .arcDirection(planet: $0, dayForYear: dayForYear) }
            Picker(
                "Дуга",
                selection: Binding(
                    get: { dayForYear }, set: { link.kind = .arcDirection(planet: planet, dayForYear: $0) })
            ) {
                Text("Сутки за год").tag(true)
                Text("До даты события").tag(false)
            }
        default: EmptyView()
        }
    }

    private func planetPicker(_ planet: Planet, _ set: @escaping (Planet) -> Void) -> some View {
        Picker("Планета", selection: Binding(get: { planet }, set: set)) {
            ForEach(Planet.moving, id: \.self) { Text($0.title) }
        }
    }

    private func number(_ title: String, _ value: Double, _ set: @escaping (Double) -> Void) -> some View {
        TextField(
            title, value: Binding(get: { value }, set: set), format: .number.precision(.fractionLength(0...6)))
    }

    private func period(_ value: Period, _ all: [Period], _ set: @escaping (Period) -> Void) -> some View {
        Picker("Период", selection: Binding(get: { value }, set: set)) {
            ForEach(all, id: \.self) { Text($0.title) }
        }
        .labelsHidden()
    }

    // MARK: Kinds

    /// The kinds without their numbers.
    enum Choice: CaseIterable {
        case natal, transit, reverseTransit, returns, rudhyar, progression, direction, arcDirection, composite, average

        init(_ kind: ChartKind) {
            self =
                switch kind {
                case .natal: .natal
                case .transit: .transit
                case .reverseTransit: .reverseTransit
                case .return: .returns
                case .rudhyar: .rudhyar
                case .progression: .progression
                case .direction: .direction
                case .arcDirection: .arcDirection
                case .composite: .composite
                case .average: .average
                }
        }

        var title: String {
            switch self {
            case .natal: "Натальная карта, синастрия"
            case .transit: "Транзит"
            case .reverseTransit: "Обратный транзит"
            case .returns: "Возвращение планеты: соляр, лунар…"
            case .rudhyar: "Прогрессия Радьяра"
            case .progression: "Прогрессия универсальная"
            case .direction: "Дирекция, градус за период"
            case .arcDirection: "Дирекция по дуге планеты"
            case .composite: "Композит"
            case .average: "Средняя карта"
            }
        }

        /// The usual numbers.
        var kind: ChartKind {
            switch self {
            case .natal: .natal
            case .transit: .transit
            case .reverseTransit: .reverseTransit
            case .returns: .return(planet: .sun, skip: 0)
            case .rudhyar: .rudhyar
            case .progression: .progression(amount: 1, unit: .day, lifeAmount: 1, lifeUnit: .tropicalYear)
            case .direction: .direction(degrees: 1, period: .tropicalYear)
            case .arcDirection: .arcDirection(planet: .sun, dayForYear: true)
            case .composite: .composite
            case .average: .average
            }
        }
    }

    private func change(to choice: Choice) {
        let kind = choice.kind
        link.kind = kind
        link.crossOrbs = model.engine.crossOrbs(kind: kind)
        // The orbs inside a natal chart are the user's own.
        let own = kind == .natal ? (try? model.engine.defaultSettings())?.orbs : nil
        form.settings.orbs = own ?? model.engine.innerOrbs(kind: kind)
        let ids = possible.map(\.id)
        switch kind {
        case .natal: link.bases = []
        case .composite, .average: link.bases = Array(ids.prefix(2))
        default: link.bases = link.bases.first.map { [$0] } ?? Array(ids.prefix(1))
        }
        if kind != .natal { link.clientID = nil }
    }
}
