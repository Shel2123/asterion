import EngineBindings
import SwiftUI

struct CityField: View {
    let engine: Engine
    @Bindable var form: RecordForm
    @State private var cities: [City] = []
    @State private var recent: [Place] = []
    @State private var chosen = ""
    @FocusState private var isFocused: Bool

    var body: some View {
        TextField("Город", text: $form.placeName, prompt: Text("Начните вводить название"))
            .focused($isFocused)
            .onChange(of: form.placeName) { search() }
            .onAppear {
                chosen = form.placeName
                recent = (try? engine.recentPlaces(limit: 5)) ?? []
            }
        if isFocused, form.placeName.isEmpty {
            ForEach(recent, id: \.self) { place in
                Button {
                    choose(place.name, place.latitude, place.longitude)
                } label: {
                    Label(place.name, systemImage: "clock.arrow.circlepath")
                }
                .buttonStyle(.link)
            }
        }
        ForEach(cities, id: \.id) { city in
            Button {
                choose(city.name, city.latitude, city.longitude)
            } label: {
                HStack {
                    Text(city.name)
                    Text([city.region, city.country].filter { !$0.isEmpty }.joined(separator: ", "))
                        .foregroundStyle(.secondary)
                }
            }
            .buttonStyle(.link)
        }
    }

    private func search() {
        guard form.placeName != chosen, form.placeName.count > 1 else {
            cities = []
            return
        }
        cities = (try? engine.searchCities(query: form.placeName, limit: 6)) ?? []
    }

    private func choose(_ name: String, _ latitude: Double, _ longitude: Double) {
        chosen = name
        cities = []
        form.setPlace(name: name, latitude: latitude, longitude: longitude)
    }
}
