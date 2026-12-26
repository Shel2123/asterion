import EngineBindings
import SwiftUI

/// Everything the chart was calculated from.
struct PlaceTab: View {
    let client: Client
    let chart: Chart

    var body: some View {
        Form {
            if let place = client.place {
                Section {
                    PlaceMap(latitude: place.latitude, longitude: place.longitude)
                        .frame(height: 220)
                        .clipShape(.rect(cornerRadius: 8))
                }
                Section("Место") {
                    LabeledContent("Название", value: place.name)
                    LabeledContent("Широта", value: Coordinate.text(place.latitude, .latitude))
                    LabeledContent("Долгота", value: Coordinate.text(place.longitude, .longitude))
                }
            }
            Section("Время") {
                if let local = client.local { LabeledContent("Местное", value: TimeText.full(local)) }
                if let offset = client.offsetSeconds {
                    LabeledContent("Смещение", value: TimeText.offset(offset))
                }
                LabeledContent("Пояс", value: client.zone ?? "не указан")
                LabeledContent("Статус", value: client.timeStatus.title)
            }
            Section("Расчёт") {
                LabeledContent("Дома", value: chart.houses.used.title)
                LabeledContent("Настройки") { Text(chart.settings.summary) }
                LabeledContent("ΔT") {
                    Text("\(chart.deltaTSeconds, format: .number.precision(.fractionLength(1))) с")
                }
                LabeledContent("Swiss Ephemeris", value: chart.ephemerisVersion)
                LabeledContent("Движок", value: client.engineVersion)
                LabeledContent("Таблицы поясов", value: client.tzdbVersion)
            }
        }
        .formStyle(.grouped)
        .textSelection(.enabled)
    }
}
