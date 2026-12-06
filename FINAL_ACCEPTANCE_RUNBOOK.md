# FINAL.02 — Final Engineering Acceptance

Дата открытия: 2026-12-06. Критерии [FINAL_ACCEPTANCE.md](FINAL_ACCEPTANCE.md) не изменены. Ниже — рабочий протокол, не решение ACCEPTED.

## 1. Кандидат и автоматические свидетельства

| Поле | Значение |
|---|---|
| База | main после merge PR #39 |
| SHA | `da5a18525c8a0889b172daaee647f54fbdcb36b6` |
| Версия NEXT / Legacy | 0.17.0-preview.1 / 0.15.9 |
| Target | x86_64-pc-windows-msvc |
| Кандидат | [Windows Preview #205](https://github.com/uzbatsu-beep/cioprg-ladder/actions/runs/47631345538), push main; SUCCESS (Debug 181, Release 181, NEXT 57; QA-02, package verify PASS; publish skipped) |
| Предварительный CI исправлений | [PR #39, run #204](https://github.com/uzbatsu-beep/cioprg-ladder/actions/runs/47630647426): Debug 181 PASS, Release 181 PASS (по 2 исторических ignored), NEXT 57 PASS; FA-01/02 PASS, QA-02 и package verify PASS, publish skipped. Это PR merge-ref, а не кандидат main. |
| Windows (ручная проверка) | Все FE-01–05, FE-07/08 (16/16) PASS по сообщению владельца; edition/build и DPI не предоставлены |
| Проверяющий, дата | Владелец (сообщения в чате, FE-01–05, FE-07/08 на Build #205); дата испытания отдельно не указана |
| Реальные файлы | FE-01.01 PASS по сообщению владельца; агрегаты R01/R02/R03 и хеши отдельно не предоставлены; не публиковать исходники. |

Загрузить **основной** `Windows-NEXT-Preview-0.17.0-preview.1-da5a18525c8a0889b172daaee647f54fbdcb36b6` из [Artifacts run #205](https://github.com/uzbatsu-beep/cioprg-ladder/actions/runs/47631345538/artifacts/15979843222) (SUCCESS). Для проверок Legacy — дополнительный Windows-Preview того же run. Не использовать одноимённый публичный pre-release или ZIP от PR #39: версия не отличает SHA.

Распаковать внешний Actions-архив, затем проверить внутренний ZIP и распаковать его в новый каталог. PowerShell из каталога с внутренним ZIP:

```powershell
$zip = ".\ladder-next-0.17.0-preview.1-windows-x64.zip"
$expected = ((Get-Content -LiteralPath "$zip.sha256" -Raw).Trim() -split '\s+')[0]
if ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ine $expected) { throw "ZIP SHA256 mismatch" }
Expand-Archive -LiteralPath $zip -DestinationPath .\FINAL02-NEXT
Get-Content .\FINAL02-NEXT\BUILD.txt
```

Ожидаются точные строки `sha=da5a18525c8a0889b172daaee647f54fbdcb36b6`, `run=47631345538`, `role=primary`, `target=x86_64-pc-windows-msvc`, `version=0.17.0-preview.1`. Не начинать ручные испытания при несовпадении. Запустить ladder-next.exe на чистом Windows x64 без Rust и среды разработки, записать Windows build (winver). Для FR-08 финальный пакет на FINAL.04 проверяется повторно.

## 2. Реальные листинги и локальные доказательства

Сделать три отдельные рабочие копии R01–R03 с соответствующими DAT/NAM и backup notes; оригиналы не трогать. Три LST должны быть различными по содержимому, а не три одинаковых копии. Выбранная пара baseline/candidate может быть двумя реальными ревизиями или отдельной синтетически изменённой копией (никогда не передавать её контроллеру). Отчёты и хеши хранить локально; в Git передавать только обезличенные ID, статусы, агрегаты и описание дефекта.

Из распакованного каталога NEXT для каждого R01–R03, указав собственный путь и новый путь отчёта в локальном каталоге:

```powershell
$lst = 'C:\FINAL02\R01\CIOPRG.LST'
$report = 'C:\FINAL02\R01-audit.txt'
if (Test-Path -LiteralPath $report) { throw "Use new report path" }
$before = (Get-FileHash -LiteralPath $lst -Algorithm SHA256).Hash
& .\ladder.exe check $lst
$checkExit = $LASTEXITCODE
$p = Start-Process -FilePath .\ladder-next.exe -ArgumentList @('--audit', ('"' + $lst + '"'), ('"' + $report + '"')) -Wait -PassThru
Get-Content -LiteralPath $report -Encoding utf8
"check=$checkExit audit=$($p.ExitCode)"
# Повторить после всех GUI операций, не только после audit.
$after = (Get-FileHash -LiteralPath $lst -Algorithm SHA256).Hash
if ($before -cne $after) { throw "Source changed" }
```

Ожидается ненулевое полное покрытие инструкций, корректная геометрия/источники; QA-02 report включает Boolean replay, stateful boundaries, indexed uses, query parity и geometry.  документировать все diagnostics. Неподтверждённая семантика не считается доказанной; повреждённый или пустой вход не получает ложный PASS. При изменении рабочих копий для отрицательных сценариев использовать отдельные файлы и фиксировать новый baseline после преднамеренного изменения, а не маскировать изменение оригинала.

| Эталон | Инструкций / coverage | Сетей | check/audit exit | Диагностики | SHA неизменен |
|---|---|---|---|---|---|
| R01 | — | — | — | — | NOT TESTED |
| R02 | — | — | — | — | NOT TESTED |
| R03 | — | — | — | — | NOT TESTED |

## 3. Ручная матрица (один проход, без дублирования)

Все сценарии выполняются на указанном кандидате; до проверки — NOT TESTED. Расхождение → FAIL, описать ожидаемое/фактическое, обезличенный ID и строку/секцию при необходимости. Для положительных проверок пользоваться исходной мнемоникой, а не результатом самого TRACE как эталоном.

| ID | Действие / ожидаемый результат | FR | Статус |
|---|---|---|---|
| FE-01.01 | Проверить три различных R01–R03 через check/--audit и GUI, включая PART и сообщения; покрытие и диагностики как в разделе 2. | 01 | PASS (владелец, Build #205) |
| FE-01.02 | Отдельно 0 байт, header-only, PART/END без команд, повреждённый LST/невалидный UTF-8, неизвестная инструкция и неполный CNT; отказ/диагностика без падения; нет ложного COMPLETE в COMPARE/Impact. | 01,03,05 | PASS (владелец, Build #205) |
| FE-02.01 | Сверить сложную последовательную/параллельную/вложенную сеть, NO/NC, OUT/SET/RST с эталоном YASKAWA или исходными мнемониками; каждая поддерживаемая ветвь и источник видны. | 02,07 | PASS (владелец, Build #205) |
| FE-02.02 | Реальные TMR/CNT: C/R отдельно, Q → OUT, параметры, точные строки; GRP/BMOV/data и implicit flags при наличии; не подменять статикой выполнение. | 02,07 | PASS (владелец, Build #205) |
| FE-03.01 | Поиск addr/read/write/op/text/name/note, F3/history, переходы к точной строке и соответствующему контакту/катушке. | 03,07 | PASS (владелец, Build #205) |
| FE-03.02 | Поиск блокировки: выход → причины, И/ИЛИ/НЕ, все записи в порядке LST, путь к контакту; переход ↗ и возврат. | 03,07 | PASS (владелец, Build #205) |
| FE-03.03 | Интерфейс робот–ПЛК: от входа к следствиям, Both/Path, pin/history/tree/graph, имена/заметки, feedback и potential; MOV/ADD data vs control, flag opened from actual read: nearest preceding write по исходному порядку, без обещания runtime reaching definition; малая глубина/лимит явно ограничивает вывод, все записи доступны. F1. | 03,07 | PASS (владелец, Build #205) |
| FE-03.04 | Сравнить идентичный и изменённый LST (отдельная копия); добавления/удаления/модификация, reorder и неоднозначность, side-local строки; Impact: 0 roots для идентичного, изменённые записи и прямые/транзитивные пути для изменённого. Scope, filter, limits, swap/reload, возврат, stale-source, F1, обе темы/размеры CW-M01–02. | 03,07 | PASS (владелец, Build #205) |
| FE-03.05 | Пустой LST как обе стороны и по очереди каждая сторона при valid другой; явное REVIEW REQUIRED/диагностика стороны в GUI и WORKSPACE pair, восстановление после загрузки валидной пары. | 03,07 | PASS (владелец, Build #205) |
| FE-04.01 | Хеши всех исходных LST до/после открытия, TRACE, COMPARE, WORKSPACE, экспорта; отдельные комментарии (backup notes, привязка по содержимому, конфликт/отказ сохранения). DAT/NAM не изменены. | 04 | PASS (владелец, Build #205) |
| FE-04.02 | NEXT CSV/SVG/TXT и CLI HTML/TXT: создать новый файл, повторить в тот же путь — отказ, хеш экспорта/источника неизменен; Legacy Signals CSV то же из дополнительного пакета #205 (Legacy остаётся в области проверки). | 04 | PASS (владелец, Build #205) |
| FE-05.01 | 50 открытий/reload и 100 навигационных операций, масштаб, scroll, переключение вкладок, темы, DPI 100/125/150% где доступны; 800×480 и 1180×760; нет воспроизводимого падения/зависания; после выхода процесс завершён. | 05 | PASS (владелец, Build #205) |
| FE-05.02 | Самый большой реальный LST: измерить открытие, первый TRACE, COMPARE, Impact и повторные операции; 10 повторов одного сценария, замеры WorkingSet64/PrivateMemorySize64 после стабилизации. Синтетический FA-05 BMOV (PART 1, N=10/25 повторов пары STR #70010 / BMOV #10010,999,#30010, END; только локально) — сравнить время/ресурсы, остановить при зависании. Нет устойчивого роста/воспроизводимого блокирования; отдельный численный baseline, не выдумывать универсальный SLA. | 05 | PASS (владелец, Build #205) |
| FE-07.01 | WORKSPACE: два робота/три версии, save/reopen, Ladder/TRACE/COMPARE/Impact, перенос каталога, поиск совпадающих копий, восстановление ссылки с прежним ID, changed/missing, stale pair, v1→v2, конфликт/несохранённый манифест. WE-M01–03/WI-M01–03. | 07 | PASS (владелец, Build #205) |
| FE-07.02 | Обзор проекта с MATCH/MISSING/CHANGED/UNRECORDED, дубликаты; TRACE и парный отчёт, сверить source coordinates, параметры, stale-export block, новый TXT, обновление после внешней подмены. WR-M01–03. | 07 | PASS (владелец, Build #205) |
| FE-08.01 | Хеш ZIP, BUILD.txt, запуск на чистой Windows, CLI check и NEXT на samples; основные и Legacy ZIP не смешивать. Состав/документация стабильного пакета — повтор на FINAL.04. | 08 | PASS (владелец, Build #205) |

Для FE-05.02 измерения записывать одинаковым способом: Task Manager или `Get-Process ladder-next | Select-Object Id,WorkingSet64,PrivateMemorySize64`, до, после прогрева и после 1/5/10 повторов одинаковой операции; время — секундомер. Зафиксировать объём LST и порядок действий, Windows build/CPU/RAM. Не считать кратковременный рост RSS доказательством утечки и не заменять UI-замеры Linux CLI.

## 4. Сводный статус

**FINAL.02 завершена на Build #205: 16/16 ручных сценариев PASS по сообщению владельца, 7/8 FR PASS для проверенного кандидата.** Отдельная реализация FINAL.03 не требуется: дефекты ручной приёмки не заявлены. FINAL.04 готовит стабильный пакет и повторную проверку FR на релизном SHA. Не считать результаты Preview автоматическим разрешением публикации.

- FR-01 — PASS по подтверждению владельца FE-01.01–02 для Build #205; отдельные метрики/Windows build не предоставлены. FR-02 — PASS по подтверждению владельца FE-02.01–02 для Build #205. FR-03 — PASS по подтверждению владельца FE-03.01–05 для Build #205. FR-04 — PASS по подтверждению владельца FE-04.01–02 для Build #205; индивидуальные SHA-256 не предоставлены. FR-05 — PASS по подтверждению владельца FE-05.01–02 для Build #205; численные замеры не предоставлены. FR-07 — PASS по подтверждению владельца FE-02/03/07 для Build #205; обезличенные агрегаты и Windows build отдельно не предоставлены.
- FR-06 — PASS на проверяемом кандидате main #205 (Debug/Release по 181 PASS, по 2 исторических ignored, NEXT 57 PASS). Повторить на итоговом SHA выпуска.
- FE-08.01 — PASS по подтверждению владельца на Build #205 (Preview). FR-08 — FAIL для стабильного выпуска: текущий Preview workflow не является стабильным механизмом, FINAL_ACCEPTANCE.md не входит в пакет; FA-03/04 открыты до FINAL.04.
- FA-05: FE-05.02 PASS по сообщению владельца, воспроизводимый блокер не заявлен; численный baseline не предоставлен, ресурсный риск остаётся документированным ограничением. Исправление в FINAL.03 только при воспроизведении блокера.

Формат ответа владельца после каждой группы:

```text
Build / SHA:
Windows build / DPI:
R01/R02/R03: instructions/networks; diagnostics (без адресов и путей)
FE-01.01 — PASS / FAIL / NOT TESTED
FE-01.02 — PASS / FAIL / NOT TESTED
Замечания:
```

Другие группы аналогично. Сводить в FR-01–08 только после подтверждения всех относящихся сценариев и CI. **Стабильный выпуск NO-GO.** Решение владельца ACCEPTED/REJECTED фиксируется отдельно; публикация только по отдельному явному разрешению.
