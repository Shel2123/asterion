# Файл набора карт `.asterion`

JSON в UTF-8. Хранит то, из чего карты считаются, и никаких рассчитанных чисел.

```json
{
  "format": "asterion-charts",
  "version": 3,
  "charts": [ … ]
}
```

Порядок `charts` — порядок колец, от внутреннего.

## Версии

- Программа читает версии 1, 2 и 3, пишет всегда 3.
- Файл новее не открывается: «Файл создан более новой версией программы».
- В версии 1 поле `kind` хранило имена из кода. Остальные поля те же.
- До версии 3 поля `source` не было.
- Любое новое значение или поле требует новой версии.

## Карта

| Поле | Что это |
|---|---|
| `id` | номер карты в наборе, не меняется и не повторяется |
| `kind` | тип, см. ниже |
| `bases` | номера опорных карт по порядку |
| `source` | номер карты, чьё время на часах всегда повторяет эта, или `null`. Место и смещение у неё свои |
| `converse` | обратная карта. Действует только на типы, у которых есть обратный вариант |
| `draft` | имя, пол, комментарий, местное время, смещение от UTC, пояс, место, настройки расчёта |
| `jd_ut` | точный момент в UTC или `null`. Отличается от времени на часах не больше чем на секунду |
| `cross_orbs` | орбисы к другим картам |

Лишнее поле карты — ошибка.

Ссылка на карту, которой нет, или круг из ссылок файл не портит. Такие карты и зависимые от них показывают причину вместо чисел, остальные считаются. При сохранении битая ссылка остаётся.

## Тип

`kind` — объект с постоянным `id` и параметрами. Неизвестный `id`, лишний, пропущенный или неподходящий параметр — отказ открыть файл, с именем карты.

Без опорных карт:

| `id` | Параметры |
|---|---|
| `natal`, `draconic`, `eclipse` | нет |
| `baresma.sign`, `baresma.sign_from_aries`, `baresma.degree` | нет |
| `thematic.object` | `object`, `cusp` 1–12 |
| `thematic.sign` | `sign` 1–12, 1 — Овен; `cusp` 1–12 |

С одной опорной картой:

| `id` | Параметры |
|---|---|
| `transit`, `transit.reverse` | нет |
| `return` | `planet`; `skip` — целое, 0 — последнее до события, 1 — следующее |
| `return.moon_phase`, `return.sun_in_signs`, `prenatal_mirror` | нет |
| `return.node` | `number` 0–255 |
| `progression.rudhyar`, `progression.goloushkin` | нет |
| `progression.day_for_month`, `progression.day_for_month.solar_arc` | нет |
| `progression.day_for_week`, `progression.day_for_week.solar_arc` | нет |
| `progression.month_for_year`, `progression.day_for_year.solar_arc` | нет |
| `progression.midheaven_by_sun` | нет |
| `progression.spbaa.slow`, `progression.spbaa.fast` | нет |
| `progression.karmic`, `progression.karmic.nine` | нет |
| `progression.custom` | `amount` > 0, `unit`, `life_amount` > 0, `life_unit` |
| `progression.midheaven` | `degrees` > 0, `life_amount` > 0, `life_unit` |
| `direction.custom`, `direction.profection` | `degrees`; `period`, кроме `hour` и `true_day` |
| `direction.arc` | `planet`; `day_for_year` — `true` или `false` |
| `direction.mirror`, `direction.retrograde`, `direction.karmic` | нет |
| `antiscia`, `contrantiscia` | нет |

С двумя и больше: `composite`, `average`, без параметров.

- **`planet`:** `sun`, `moon`, `mercury`, `venus`, `mars`, `jupiter`, `saturn`, `uranus`, `neptune`, `pluto`.
- **`object`:** те же и `north_node`, `south_node`.
- **`unit`, `life_unit`, `period`:** `tropical_year`, `sidereal_year`, `anomalistic_year`, `draconic_year`, `lunar_year`, `tropical_month`, `sidereal_month`, `anomalistic_month`, `draconic_month`, `synodic_month`, `day`, `sidereal_day`, `hour`, `true_day`.
- Градусы — дробные градусы дуги.
