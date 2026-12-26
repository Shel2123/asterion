import EngineBindings
import Foundation

/// The text of any failure for the alert.
func message(for error: any Error) -> String {
    guard let error = error as? EngineError else { return error.localizedDescription }
    return switch error {
    case .Calculation(let detail): "Не удалось рассчитать карту. \(detail)"
    case .Data(let detail): "Повреждены данные программы, её нужно переустановить. \(detail)"
    case .BadTime: "Такой даты или времени не существует."
    case .TooEarly: "Даты раньше 1583 года не поддерживаются."
    case .BadOffset: "Смещение от UTC слишком большое."
    case .BadPlace: "Координаты вне допустимых пределов."
    case .TimeNotConfirmed: "Сначала подтвердите время этой записи."
    case .NotFound: "Запись не найдена или уже изменилась."
    case .BadParent: "Папку нельзя переместить в саму себя."
    case .NotSotis: "Это не база Sotis."
    case .BadSource(let record, let column):
        "В записи \(record) базы Sotis неожиданное значение в поле \(column). Ничего не импортировано."
    case .BadBackup: "Это не копия данных этой программы, или файл повреждён. Текущие данные не тронуты."
    case .TooNew: "База создана более новой версией программы."
    case .Storage(let detail): "Ошибка базы данных. \(detail)"
    }
}
