# GUI-NEXT.D + STAB-01F — единый журнал приёмки

Принятый NEXT: 0.17.0-preview.1, Build 47344841308, CI merge candidate `67193738c93a`; PR #23 merged (`9fd5eaafcb1c`). Cutover одобрен CO-01–07; вступает в силу после CI и merge заключительного PR. Владелец фиксирует Build ID, SHA, ОС и дату. CI ≠ ручная приёмка. Исторические результаты сохранены ниже; при изменении семантики повторяются затронутые проверки.

## Порядок

1. Скачать Windows-NEXT-Preview из успешного CI текущего кандидата (см. RELEASE.md). Сверить SHA256 внутреннего ZIP и BUILD.txt.
2. Скопировать реальные файлы CIOPRG.LST и справочники в локальную рабочую папку вне Git. Никакой записи в контроллер.
3. Открыть demo.lst, timer.lst, messages.lst. Проверить группы D-01–D-05. Сравнить с Win32 и исходным YASKAWA Ladder Editor, а не только с HTML.
4. Для каждого доступного контроллера DX100/DX200/YRC1000 проверить реальные LST (D-06). Не заявлять поддержку модели, которой нет в выборке.
5. D-07: контроль производительности и независимая фиксация результатов. D-08: окончательное решение о замене Win32. Удаление старого GUI только после согласия владельца и завершения проверок.

## Матрица

| ID | Проверка | Критерий | Статус |
|---|---|---|---|
| D-01 | Workspace (A, TB, TH) | Открытие/закрытие/перечитывание, PART, resize, DPI 100/125/150%, меню, кириллица, светлая/тёмная темы, шесть палитр, восстановление настроек | ACCEPTED (10/10; целевая SF-регрессия) |
| D-02 | Ladder (B, ZM) | Лента/Фокус, ветвления и каскады, NO/NC, OUT/SET/RST, GRP/BMOV/TMR/CNT, читаемость параметров, zoom 40–250%, scroll и hit test | ACCEPTED (12/12; целевая SF-регрессия) |
| D-03 | Search (ES, C) | addr/read/write/op/text/name/note, точная строка и однозначный операнд, F3, history, XREF, фильтр и сортировка сигналов | ACCEPTED (12/12; целевая SF-регрессия) |
| D-04 | Data (NC, STAB-01E) | Имена DAT/NAM, приоритеты, неверная кодировка, повреждённый sidecar, multiline, подтверждение привязки/удаления, отказ сохранения и внешний конфликт, неизменность LST | ACCEPTED (D.1 ED 9/9; SF-A05 PASS для fixture) |
| D-05 | Parity/exports | CSV соответствует фильтру таблицы; SVG самостоятельный; HTML офлайн; библиотека RU/EN (название и описание), --library, Ctrl+M/Ctrl+Shift+M, Alt+Left/Right, F7–F9, отказ перезаписи | ACCEPTED (8/8; целевая SF-регрессия экспорта) |
| D-06 | STAB-01F real CIO | По каждому реальному файлу отчёт инвариантов и визуальная сверка с оригиналом, сверка количества/структуры сетей, непройденные инструкции и предупреждения разобраны | ACCEPTED — SF 7/7, CIO-FIXTURE-01 YRC1000 |
| D-07 | Stability/performance | 50 открытий/перечитываний, 100 переходов/смен тем, большой файл: время открытия, наблюдаемая плавность scroll, память до/после, отсутствие crash | ACCEPTED — SP 9/9, raw metrics not supplied |
| D-08 | Cutover | Все блокирующие дефекты закрыты, владелец подтверждает паритет, исходные данные не изменены | OWNER APPROVED — CO-01–07, CI/merge pending |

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

Отчёт включает статистику, секции, мнемоники, round-trip нормализованных инструкций, 32 пробы условий, точные ссылки, parity адресного поиска, проверку геометрии, число видимых сетей, время загрузки, ошибки имён/notes. Начиная с PR #21 дополнительно: независимый структурный контроль границ CNT/TMR и отдельный счётчик неявных арифметических эффектов YRC1000. Это не независимый полный семантический эталон, не измерение FPS и не доказательство безопасности; ambiguous provenance, orphan notes и предупреждения требуют ручной проверки. Исторический ignored test real_cio_structure привязан к другой версии STANDARD (старый эталон 322/863); после изменения модели CNT его сетевой эталон требует повторной проверки на том же архивном файле. Не применять к CIO-FIXTURE-01 (867 инструкций) и не считать автоматически подтверждённым.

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

GD-01–09 approved; D.1 ED-01–09 PASS, D.2 D-05.01–08 PASS on 47305286136. HELP.01 accepted (PR #18–20), HF-10 10/10 and HF-05 retest 5/5. PR #21 implements the CNT correction (CIO-DEF-01) and separate implicit flag effects (CIO-DEF-02); merged and CI PASS. Historical pre-acceptance state: D.3 was open; owner SF-A01–07 PASS now recorded below. The private YRC1000 fixture is not committed. Historical count 324/867 is not a valid golden count after CNT correction; expected source-derived logical network count is 323 (PART 1:23, PART 2:300), subject to local and original-editor verification. The old Boolean replay count alone cannot validate boundaries.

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


## Актуальный журнал решений и результатов — 2026-12-04

GD-01–09 согласованы владельцем: дифференциальная приёмка; D-04/FX объединены; аннотации экспорта отложены до ANALYTICS/REPORT; проверка отдельно по моделям контроллера; автоматизация повторяемых замеров при ручном GUI-контроле; GUI-NEXT основной после D-08, Win32 временно Legacy; публикация по отдельному разрешению; единый журнал; TRACE после завершения D. Источник: [решения GD](https://github.com/uzbatsu-beep/cioprg-ladder/pull/15#issuecomment-7408609274).

| Этап | Подтверждение владельца | Статус |
|---|---|---|
| D-01/02/03 | Build 47128760920: 10/10 + 12/12 + 12/12 | ACCEPTED, повторить затронутые SF |
| D.1 / D-04 | Build 47305286136, ED-01–09 9/9; первоначальные D-04.01/.05/.06 закрыты | ACCEPTED, notes проверить после изменения сети |
| D.2 / D-05 | Build 47305286136, D-05.01–08 8/8 | ACCEPTED, целевой повтор SVG/HTML |
| HELP.01 | HF-01–10, HF-10.01–10.10, HF-05.01–05.05 PASS; PR #18–20 merged | ACCEPTED; SF-A05 повтор CNT/TMR |
| D.3 / D-06 | CIO-FIXTURE-01 YRC1000: исторический автоматический отчёт 324/867 PASS, PAR-END не воспроизводится; независимый аудит выявил неверное разделение CNT | ACCEPTED; SF 7/7 on 47344841308 |
| D.4 / D-07 | 3,87 ms в историческом отчёте — один замер load/index/cache, не производительность GUI | ACCEPTED; SP 9/9 on 47344841308, raw metrics not supplied |
| D.5 / D-08 | CO-01–07 согласованы владельцем | OWNER APPROVED; CI/merge pending |

Подробные протоколы: [D.1](https://github.com/uzbatsu-beep/cioprg-ladder/pull/15#issuecomment-7408829527), [D.2](https://github.com/uzbatsu-beep/cioprg-ladder/pull/15#issuecomment-7408873897), [D.3](https://github.com/uzbatsu-beep/cioprg-ladder/pull/15#issuecomment-7409170663), [HELP](https://github.com/uzbatsu-beep/cioprg-ladder/pull/20#issuecomment-7408355067).

PR #21, head `9c129e55ac7b`, merge `2581fae1b44d`: [CI PR 47320794689](https://github.com/uzbatsu-beep/cioprg-ladder/actions/runs/47320794689) и [CI push 47320786779](https://github.com/uzbatsu-beep/cioprg-ladder/actions/runs/47320786779) SUCCESS. По журналам PR: Windows Debug 103 PASS / 1 ignored, Release 103 PASS / 1 ignored; NEXT 33 PASS; все три smoke-отчёта имеют итог PASS, 0 warnings и 0 findings. Merge CI PR #21 и #23 подтверждены (47334150865 и 47356220153). CI не тестирует приватный fixture и реальное отображение. Не путать принятую ручную сборку 47305286136 с новым бинарником.

**Обязательное уточнение SF-A05 / notes:** до открытия нового кандидата сохранить резервную копию sidecar .notes.tsv. Изменение границ и нумерации сетей может сделать старые привязки неподтверждёнными. Сравнить число bound/total до и после, проверить комментарии в PART 1 после CNT и в PART 2; не перепривязывать к другому логическому содержимому по одному номеру сети. Не считать потерю привязки допустимой без явного решения.

**QA gate (QA-02):** новый положительный NEXT smoke требует exit 0, итог PASS, совпадающие ненулевые coverage/replay, ожидаемое число границ CNT/TMR без findings, нулевые warnings/findings, точные ссылки, корректную геометрию и отсутствие неоднозначного provenance/непривязанных notes на синтетических samples. Отдельный отрицательный сценарий CNT без Reset обязан вернуть exit 1, PAR-CNT и REVIEW REQUIRED. CI PR #23 47344841308 и main 47356220153 SUCCESS; QA-02 CLOSED. Ручную SF-приёмку не заменяет.

CIO-FIXTURE-01: исходник 867 инструкций; ожидаемые 323 сети (23+300) и 2 stateful boundaries без findings — пока эталон независимого аудита, а не новый результат Windows. Модель YRC1000 известна, оригинальный редактор и полная совместимость не подтверждены. Производственные файлы и идентифицирующие данные не публикуются.

### QA-02 — критерии технической приёмки

Положительные `demo`, `timer`, `messages`: строгий gate, 3/3. Отрицательный синтетический CNT с одной входной цепью: exit 1, PAR-CNT, ненулевое число stateful findings, REVIEW REQUIRED. Не публиковать Preview при провале gate. QA-02 CLOSED: PR #23 merged, положительные 3/3 PASS, отрицательный CNT отклонён с PAR-CNT/REVIEW REQUIRED. Реальные файлы не помещаются в CI. Неоднозначные привязки и предупреждения реальных файлов по-прежнему рассматриваются отдельно в D.3.

## Итоговая приёмка и CO-01–07

- D.3: [SF-A01–07 7/7 PASS](https://github.com/uzbatsu-beep/cioprg-ladder/pull/15#issuecomment-7415007547), Build 47344841308, YRC1000 CIO-FIXTURE-01. Замечаний нет. Владелец подтвердил критерии, включая сохранность комментариев. Полный новый STAB-01F, хеши и источник ручной сверки отдельно не предоставлены; не заявлять независимую верификацию редактором Yaskawa или измеренные значения. DX100/DX200 NOT TESTED.
- D.4: [SP-01–09 9/9 PASS](https://github.com/uzbatsu-beep/cioprg-ladder/pull/15#issuecomment-7415316797), тот же Build. 50 аудитов, повторяемость, загрузка, целостность, 50 открытий/перечитываний GUI, 100 операций навигации, zoom/scroll, память и завершение процесса — результаты владельца. SUMMARY.txt, численные latency/memory и ОС не предоставлены; численный baseline не установлен.
- QA-02: PR #23 merged, main CI [47356220153](https://github.com/uzbatsu-beep/cioprg-ladder/actions/runs/47356220153) SUCCESS.
- D.5: [CO-01–07 утверждены](https://github.com/uzbatsu-beep/cioprg-ladder/pull/15#issuecomment-7415418274), дополнений нет. NEXT primary, Win32 временно Legacy; основной NEXT Preview; настройки/форматы/комментарии сохраняются; D закрывается в проверенном объёме; один PR, без публичного релиза; далее обсуждение TRACE.

Финальный CT-09: оба Windows jobs, строгий smoke и проверка основного ZIP (SHA, BUILD.txt, состав, упакованные CLI check и NEXT audit), Legacy пакет доступен, publish skipped. D-08 считается завершённым при успешном CI и merge cutover владельцем. Исходный код приложения не изменяется; повтор всей SF/SP матрицы не требуется. Рекомендована короткая проверка запуска нового пакета на Windows. Отсутствующие контроллеры, общий orphan migration, исторические Legacy QA и численный baseline остаются открытыми за пределами принятого объёма. Не использовать для записи в контроллер.
