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
    case .NotSotis: "Это не база Sotis и не файл .sdb."
    case .BadSource(let record, let column):
        "В записи \(record) базы Sotis неожиданное значение в поле \(column). Ничего не импортировано."
    case .DamagedExport(let name): "База «\(name)» в файле повреждена: контрольная сумма не сходится. Ничего не импортировано."
    case .EmptyFolder: "Базой можно сделать только папку, в которой есть записи."
    case .LastCollection: "Это единственная база, удалить её нельзя."
    case .WrittenWrong: "Записанное не совпало с исходным. Ничего не изменено."
    case .BadBackup: "Это не копия данных этой программы, или файл повреждён. Текущие данные не тронуты."
    case .TooNew: "Файл создан более новой версией программы."
    case .BadSet: "Это не набор карт Asterion, или файл повреждён."
    case .UnknownKind(let chart, let kind):
        "Карта «\(chart)» неизвестного типа (\(kind)). Файл не открыт и не изменён."
    case .BadParameter(let chart, let parameter):
        "У карты «\(chart)» неверный или лишний параметр «\(parameter)». Набор не принят, файл не изменён."
    case .NotSmh: "Это не файл карт Sotis, или он повреждён. Ничего не открыто."
    case .NoCharts: "В файле нет ни одной карты, которую можно открыть."
    case .BadProfile: "Это не профиль экрана, или файл повреждён."
    case .BadStyle: "Это не стиль, или файл повреждён."
    case .NoStyles: "В этой папке нет стилей Sotis. Выберите папку программы Sotis."
    case .NoProfiles: "В этой папке нет профилей Sotis. Выберите папку программы Sotis или папку scr в ней."
    case .BadLinks(let detail): "Связи между картами нарушены. \(detail)"
    case .Storage(let detail): "Ошибка базы данных. \(detail)"
    }
}
