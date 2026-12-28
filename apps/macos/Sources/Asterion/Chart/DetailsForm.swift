import EngineBindings
import SwiftUI

/// Everything the chart was calculated from.
struct DetailsForm: View {
    let tab: OpenChart

    var body: some View {
        Form {
            if tab.isSet { links }
            if let draft = tab.draft, !tab.selected.kind.isMean {
                Section {
                    PlaceMap(latitude: draft.place.latitude, longitude: draft.place.longitude)
                        .frame(height: 220)
                        .clipShape(.rect(cornerRadius: 8))
                }
                Section("Место") {
                    LabeledContent("Название", value: draft.place.name)
                    LabeledContent("Широта", value: Coordinate.text(draft.place.latitude, .latitude))
                    LabeledContent("Долгота", value: Coordinate.text(draft.place.longitude, .longitude))
                }
                Section("Время") {
                    LabeledContent("Местное", value: TimeText.full(draft.time.local))
                    LabeledContent("Смещение", value: TimeText.offset(draft.time.offsetSeconds))
                    LabeledContent("Пояс", value: draft.time.zone ?? "не указан")
                    if let client = tab.client, !tab.isUnsaved {
                        LabeledContent("Статус", value: client.timeStatus.title)
                    }
                }
            }
            if let chart = tab.chart {
                Section("Расчёт") {
                    LabeledContent("Дома", value: chart.houses.used.title)
                    LabeledContent("Настройки") { Text(chart.settings.summary) }
                    LabeledContent("ΔT") {
                        Text("\(chart.deltaTSeconds, format: .number.precision(.fractionLength(1))) с")
                    }
                    LabeledContent("Swiss Ephemeris", value: chart.ephemerisVersion)
                }
            }
        }
        .formStyle(.grouped)
        .textSelection(.enabled)
    }

    private var links: some View {
        Section("Карта") {
            LabeledContent("Тип", value: tab.selected.kind.title)
            ForEach(tab.selected.bases, id: \.self) { id in
                LabeledContent("Опорная карта", value: tab.member(id)?.title ?? "")
            }
            if tab.selected.converse { LabeledContent("Направление", value: "Обратная карта") }
            if let moment = tab.selected.moment { LabeledContent("Момент карты", value: moment) }
        }
    }
}
