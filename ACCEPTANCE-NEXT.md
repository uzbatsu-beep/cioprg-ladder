# GUI-NEXT.D + STAB-01F — единый журнал приёмки

Кандидат: 0.16.0-rc.1. Владелец фиксирует точный Build ID, SHA, ОС и дату. Все ручные пункты первоначально NOT TESTED. CI ≠ ручная приёмка.

## Порядок

1. Скачать Windows-NEXT-Preview из успешного CI PR #15. Сверить SHA256 внутреннего ZIP и BUILD.txt.
2. Скопировать реальные файлы CIOPRG.LST и справочники в локальную рабочую папку вне Git. Никакой записи в контроллер.
3. Открыть demo.lst, timer.lst, messages.lst. Проверить группы D-01–D-05. Сравнить с Win32 и исходным YASKAWA Ladder Editor, а не только с HTML.
4. Для каждого доступного контроллера DX100/DX200/YRC1000 проверить реальные LST (D-06). Не заявлять поддержку модели, которой нет в выборке.
5. D-07: контроль производительности и независимая фиксация результатов. D-08: окончательное решение о замене Win32. Удаление старого GUI только после согласия владельца и завершения проверок.

## Матрица

| ID | Проверка | Критерий | Статус |
|---|---|---|---|
| D-01 | Workspace (A, TB, TH) | Открытие/закрытие/перечитывание, PART, resize, DPI 100/125/150%, меню, кириллица, светлая/тёмная темы, шесть палитр, восстановление настроек | NOT TESTED |
| D-02 | Ladder (B, ZM) | Лента/Фокус, ветвления и каскады, NO/NC, OUT/SET/RST, GRP/BMOV/TMR/CNT, читаемость параметров, zoom 40–250%, scroll и hit test | NOT TESTED |
| D-03 | Search (ES, C) | addr/read/write/op/text/name/note, точная строка и однозначный операнд, F3, history, XREF, фильтр и сортировка сигналов | NOT TESTED |
| D-04 | Data (NC, STAB-01E) | Имена DAT/NAM, приоритеты, неверная кодировка, повреждённый sidecar, multiline, подтверждение привязки/удаления, отказ сохранения и внешний конфликт, неизменность LST | NOT TESTED |
| D-05 | Parity/exports | CSV соответствует фильтру таблицы; SVG самостоятельный; HTML офлайн; библиотека RU/EN (название и описание), --library, Ctrl+M/Ctrl+Shift+M, Alt+Left/Right, F7–F9, отказ перезаписи | NOT TESTED |
| D-06 | STAB-01F real CIO | По каждому реальному файлу отчёт инвариантов и визуальная сверка с оригиналом, сверка количества/структуры сетей, непройденные инструкции и предупреждения разобраны | NOT TESTED |
| D-07 | Stability/performance | 50 открытий/перечитываний, 100 переходов/смен тем, большой файл: время открытия, наблюдаемая плавность scroll, память до/после, отсутствие crash | NOT TESTED |
| D-08 | Cutover | Все блокирующие дефекты закрыты, владелец подтверждает паритет, исходные данные не изменены | BLOCKED |

Открытые WB/TB/NC/ES не объявляются PASS автоматически. Их функциональные требования сверяются в D; Win32-специфичные ресурсы и жизненный цикл не эквивалентны egui. Старые GPU и RDP исключены согласно GN-02.

## Локальный отчёт (без передачи программы в Git)

В GUI: Файл → Отчёт приёмки STAB-01F. Или PowerShell (из распакованной сборки):

```powershell
$exe = (Resolve-Path .\ladder-next.exe).Path
$inputFile = "D:\Robots\CIOPRG.LST"
$outputFile = "D:\Robots\CIOPRG-acceptance.txt"
$p = Start-Process -FilePath $exe -ArgumentList @("--audit", ('"' + $inputFile + '"'), ('"' + $outputFile + '"')) -Wait -PassThru
$p.ExitCode
Get-FileHash -Algorithm SHA256 $inputFile
Get-Content -Encoding UTF8 $outputFile
```

0 = инварианты PASS без предупреждений; 1 = необходима проверка, отчёт сформирован; 2 = ошибка входа/выхода/аргументов. Отчёт не перезаписывает существующий файл. В GUI и CLI отчёт читает актуальный файл на диске, а не состояние ручного импорта имён в памяти. Содержит локальные сведения, не публиковать без обезличивания.

Отчёт включает статистику, секции, мнемоники, round-trip нормализованных инструкций, 32 пробы условий, точные ссылки, parity адресного поиска, проверку геометрии, число видимых сетей, время загрузки, ошибки имён/notes. Это не независимый семантический эталон, не измерение FPS и не доказательство безопасности; ambiguous provenance, orphan notes и предупреждения требуют ручной проверки. Для конкретного STANDARD (322 сети/863 инструкции) прежний ignored test real_cio_structure доступен локально, не заменять произвольным LST.

## Протокол реального файла (один блок на файл)

Controller/модель:
Fixture ID (не имя оборудования):
SHA256:
Build/SHA:
Сети по оригиналу / NEXT:
Инструкции по оригиналу / NEXT:
Неизвестные инструкции/диагностика:
Визуальная сверка ветвлений и каскадов:
Cross Reference:
Время открытия / память / плавность:
PASS / FAIL / NOT TESTED:
Замечания:

## Ограничения перед cutover

UTF-8/ASCII; legacy encoding по образцам. Автомиграция orphan и одновременное редактирование двумя процессами не реализованы. Неподтверждённые комментарии требуют ручного решения. HTML/SVG используют старый renderer ядра без новых аннотаций. Английская библиотека переводит название/описание; ограничения и параметры остаются в исходной форме. До решения D-08 Win32 сохранён, публичный релиз не создаётся.

## D-FIX.01 — rc.2, повторная приёмка

D-01–03: 34/34 PASS на 47128760920; D-04: 10/13 PASS, FAIL 01/05/06 (журнал PR #15). Новая сборка требует проверки: FX-01 полные сетевые комментарии; FX-02 имена и комментарии всех типов элементов; FX-03 независимые переключатели и обновление после редактирования/импорта; FX-04 кнопки 24x24, скрытие/возврат панелей, перезапуск; FX-05 75/25, изменение разделителя, общий вертикальный scroll, отдельный горизонтальный, Лента/Фокус; FX-06 выбор кода/Ladder, исходная строка, поиск, F7; FX-07 новый локальный отчёт с источниками имён, повторный D-04.01; FX-08 PAR-END: требуется исходный фрагмент, не считать закрытым. Реальные fixtures и cutover остаются открытыми.

Дополнение rc.3 — FX-09: три режима в Ленте/Фокусе, общая левая/правая линия шин у сетей разной ширины (если помещаются), 40–250%, широкие сети и горизонтальный pan, клики и переходы, split LST/скрытие исходника, сохранение после перезапуска. Старые настройки без alignment — Left. Автотесты offset и options; ручная проверка не выполнена.

## GUI-NEXT.D-FIX.02 — Stateful Blocks & Semantic Integrity

GD-01–09 approved; D.1 ED-01–09 PASS, D.2 D-05.01–08 PASS on 47305286136. HELP.01 accepted (PR #18–20), HF-10 10/10 and HF-05 retest 5/5. D.3 remains blocked by stateful CNT topology (CIO-DEF-01) and independent visual verification. The private YRC1000 fixture is not committed. Historical count 324/867 is not a valid golden count after CNT correction; expected source-derived logical network count is 323 (PART 1:23, PART 2:300), subject to local and original-editor verification. The old Boolean replay count alone cannot validate boundaries.

SF-01–07: independent Count/Reset condition model, stateful completion Q, same-network following OUT, both input source references, shared geometry, independent raw-source boundary checks, nested and malformed synthetic regression cases.
SF-08: model-specific arithmetic flag effects separate from explicit XREF, with source line, network, opcode and calculated/cleared classification; scan-start clearing and false execution condition documented, not an execution engine or reaching-definition solver. MOV only explicitly documented carry modeled; no universal controller claim.
SF-09: shared Help Center renderer and illustrative models; no live simulation.
SF-10: private fixture manual re-audit, not performed in CI.

Repeat acceptance on successful new Windows Preview:
- SF-A01: 323 expected networks / 867 instructions, PART 1 23 / PART 2 300, unchanged file hash; compare with original Yaskawa editor where available.
- SF-A02: CNT one network, distinct C/R wires and Q-driven OUT, both source contacts and coil navigate to exact lines, no unexpected warnings.
- SF-A03: TMR Q -> OUT, nested branches, ordinary contacts/coils and group transfers unaffected.
- SF-A04: report stateful source boundaries checked with zero findings; normalized coverage, Boolean replay, explicit XREF parity, geometry and provenance valid; implicit flag effects listed separately.
- SF-A05: Help CNT/TMR display, zoom, annotations, alignment, source synchronization; SVG/HTML and Legacy render correctly.
- SF-A06: review effect coverage, unchanged explicit search and exact source provenance; no claim of complete TRACE.
- SF-A07: remaining D-06 visual comparisons for the real YRC1000 file and available other controller files. D.3/D.4/D.5 not accepted until evidence recorded.
Source: YRC1000 Concurrent I/O 178648-1CD §§12.1, 12.2.12–13, 12.3; official R12 index https://knowledge.motoman.com/hc/en-us/articles/40670912825362-YRC1000-OPTIONS-INSTRUCTIONS-FOR-CONCURRENT-I-O-R12 ; accessible manual copy https://www.scribd.com/document/573345245/Concurrent .
