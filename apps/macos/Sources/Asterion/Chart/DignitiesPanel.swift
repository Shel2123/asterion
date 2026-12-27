import EngineBindings
import SwiftUI

struct DignitiesPanel: View {
    let chart: Chart

    var body: some View {
        Panel(title: "Достоинства (\(chart.isDay ? "дневная" : "ночная") карта)") {
            Grid(alignment: .trailing, horizontalSpacing: 0, verticalSpacing: 0) {
                GridRow {
                    Text("")
                    ForEach(chart.dignities, id: \.body) { row in
                        Glyph.planet(row.body, size: 15).frame(width: 14, height: 18).help(row.body.title)
                    }
                }
                ForEach(Dignity.all, id: \.self) { dignity in
                    GridRow {
                        Text(dignity.title).font(.system(size: 11)).padding(.trailing, 5)
                        ForEach(chart.dignities, id: \.body) { row in
                            let isHeld = row.held.contains(dignity)
                            Text(isHeld ? "●" : "·")
                                .font(.system(size: isHeld ? 9 : 11))
                                .foregroundStyle(
                                    isHeld ? (dignity.isDebility ? Palette.hard : Palette.green) : Palette.line)
                                .frame(width: 14, height: 17)
                                .accessibilityLabel("\(row.body.title): \(isHeld ? "да" : "нет")")
                        }
                    }
                }
            }
        }
    }
}
