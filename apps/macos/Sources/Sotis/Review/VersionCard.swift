import EngineBindings
import SwiftUI

/// The four values the user confirms: what Sotis stored, the proposed local time, offset and UTC.
struct VersionCard: View {
    let client: Client
    let version: SourceVersion
    let engine: Engine
    let answer: (VersionChoice, SourceVersion) -> Void

    var body: some View {
        GroupBox("Файл \(version.file)") {
            VStack(alignment: .leading, spacing: 10) {
                Grid(alignment: .leading, horizontalSpacing: 18, verticalSpacing: 5) {
                    GridRow { Text("Имя"); Text(version.name) }
                    if let place = version.place {
                        GridRow {
                            Text("Место")
                            Text("\(place.name), \(Coordinate.text(place.latitude, .latitude)), \(Coordinate.text(place.longitude, .longitude))")
                        }
                    }
                    if let time = version.time {
                        GridRow {
                            Text("Записано в Sotis")
                            Text("\(TimeText.full(time.sourceLocal)) (\(TimeText.offset(time.sourceOffsetSeconds)))")
                        }
                        GridRow {
                            Text("Местное время")
                            Text(TimeText.full(time.proposedLocal)).bold()
                        }
                        GridRow {
                            Text("Смещение")
                            Text("\(TimeText.offset(time.proposedOffsetSeconds)) \(time.zone ?? "")").bold()
                        }
                        GridRow {
                            Text("UTC")
                            Text(utc(time)).bold()
                        }
                    } else {
                        GridRow { Text("Время"); Text("не указано") }
                    }
                    if !version.comment.isEmpty { GridRow { Text("Комментарий"); Text(version.comment) } }
                }
                HStack { buttons }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(6)
        }
    }

    @ViewBuilder
    private var buttons: some View {
        switch client.timeStatus {
        case .offsetLost, .needsReview:
            if version.state == .accepted {
                Button("Всё верно, подтвердить") { answer(.confirmTime, version) }.buttonStyle(.borderedProminent)
            } else {
                decisions
            }
        case .conflict:
            Button("Верное время здесь") { answer(.confirmTime, version) }.buttonStyle(.borderedProminent)
        case .unverified:
            if version.state == .accepted {
                Button("Время верное") { answer(.confirmShown, version) }.buttonStyle(.borderedProminent)
            } else {
                decisions
            }
        case .verified, .confirmed, .missing:
            if version.state == .pending { decisions }
        }
    }

    @ViewBuilder
    private var decisions: some View {
        Button("Принять из источника") { answer(.accept, version) }
        Button("Оставить как есть") { answer(.reject, version) }
    }

    private func utc(_ time: SourceTime) -> String {
        (try? engine.civil(moment: Moment(jdUt: time.jdUt, offsetSeconds: 0))).map(TimeText.full) ?? "?"
    }
}
