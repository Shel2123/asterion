import EngineBindings
import SwiftUI

/// Type of a chart and what it is based on.
struct LinkFields: View {
    let model: AppModel
    let tab: OpenChart
    @Binding var link: ChartLink
    let form: RecordForm
    @Binding var edit: SettingsEdit?
    @State private var isPicking = false
    @State private var isChoosingEclipse = false

    var body: some View {
        Form {
            Section {
                Picker("Тип карты", selection: Binding(get: { KindChoice.line(of: link.kind) }, set: change)) {
                    ForEach(KindChoice.groups(bases: possible.count, in: model.style, with: link.kind), id: \.self) { group in
                        Section(group.title) {
                            ForEach(group.choices, id: \.kind) { Text($0.title) }
                        }
                    }
                }
                numbers
                if link.kind.hasConverse { Toggle("Обратная карта", isOn: $link.converse) }
            }
            switch link.kind {
            case .natal: natal
            case .composite, .average: severalBases
            case _ where link.kind.leastBases == 0: noBase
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

    private var natal: some View {
        Section {
            Button("Взять из базы данных…") { isPicking = true }
                .popover(isPresented: $isPicking) {
                    RecordPicker(records: model.everything) { client in
                        guard let draft = ClientDraft(client) else { return }
                        model.perform {
                            let new = try model.edit(new: draft, kind: .natal)
                            edit = new
                            form.fill(new.shown.draft)
                            link.crossOrbs = new.shown.crossOrbs
                        }
                        link.clientID = client.id
                    }
                }
        } footer: {
            Text("Или введите имя, место и время на вкладке «Данные».").frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private var noBase: some View {
        Section {
            if link.kind == .eclipse {
                Button("Выбрать затмение…") { isChoosingEclipse = true }
                    .popover(isPresented: $isChoosingEclipse) {
                        let year = TimeText.civil(date: form.date, time: form.time).map { Int($0.year) } ?? 2000
                        EclipsePicker(engine: model.engine, year: year) { form.show(eclipse: $0) }
                    }
            }
        } footer: {
            Text("Опорная карта не нужна. Место, дата и время вводятся на вкладке «Данные».")
                .frame(maxWidth: .infinity, alignment: .leading)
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
            Text(
                link.kind.isOfBasePlace
                    ? "Карта строится для места опорной карты. Дата и место события на неё не влияют."
                    : "Место, дата и время события вводятся на вкладке «Данные»."
            )
            .frame(maxWidth: .infinity, alignment: .leading)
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
            hint("Берётся последнее точное возвращение до даты события. Соседние выбираются над кругом.")
        case .arcProgression(let degrees, let amount, let unit):
            number("Градусов MC", degrees) {
                link.kind = .arcProgression(degrees: $0, lifeAmount: amount, lifeUnit: unit)
            }
            HStack {
                number("за время жизни", amount) {
                    link.kind = .arcProgression(degrees: degrees, lifeAmount: $0, lifeUnit: unit)
                }
                period(unit, Period.all) {
                    link.kind = .arcProgression(degrees: degrees, lifeAmount: amount, lifeUnit: $0)
                }
            }
        case .profection(let degrees, let unit):
            HStack {
                number("Градусов", degrees) { link.kind = .profection(degrees: $0, period: unit) }
                period(unit, Period.forDirections) { link.kind = .profection(degrees: degrees, period: $0) }
            }
        case .nodeReturn(let count):
            Stepper(
                "Номер возвращения: \(count)",
                value: Binding(get: { count }, set: { link.kind = .nodeReturn(number: $0) }), in: 0...10)
            hint("Узел возвращается примерно раз в 18,6 года. Номер 0 — рождение.")
        case .thematic(let target, let cusp):
            Picker(
                "Куспид",
                selection: Binding(get: { cusp }, set: { link.kind = .thematic(target: target, cusp: $0) })
            ) {
                ForEach(UInt8(1)...12, id: \.self) { Text(cuspTitle($0)) }
            }
            Picker(
                "Что стоит на куспиде",
                selection: Binding(get: { target }, set: { link.kind = .thematic(target: $0, cusp: cusp) })
            ) {
                ForEach(ThematicTarget.all, id: \.self) { Text($0.title) }
            }
            hint("Берётся первый такой момент после даты события.")
        case .phaseLunar: hint("Луна на том же расстоянии от Солнца, что в опорной карте, последний раз до события.")
        case .miniSolar: hint("Солнце в целом числе знаков от своего места, ближайший момент к событию.")
        case .eclipse: hint("Берётся последнее затмение не позже даты события.")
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

    private func hint(_ text: String) -> some View {
        Text(text).font(.callout).foregroundStyle(.secondary)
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

    private func change(to kind: ChartKind) {
        link.kind = kind
        link.crossOrbs = model.engine.crossOrbs(kind: kind)
        // The orbs inside a natal chart are the user's own.
        let own = kind == .natal ? (try? model.engine.defaultSettings())?.orbs : nil
        form.settings.orbs = own ?? model.engine.innerOrbs(kind: kind)
        if let shown = edit?.shown, shown.kind == kind {
            // Back to what it was.
            (link.crossOrbs, form.settings.orbs) = (shown.crossOrbs, shown.draft.settings.orbs)
        }
        let ids = possible.map(\.id)
        switch kind.leastBases {
        case 0: link.bases = []
        case 1: link.bases = link.bases.first.map { [$0] } ?? Array(ids.prefix(1))
        default: link.bases = Array(ids.prefix(2))
        }
        if kind != .natal { link.clientID = nil }
    }
}
