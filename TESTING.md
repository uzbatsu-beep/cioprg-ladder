# 🧪 Тестирование и приёмка STAB-01A

Автоматические тесты выполняются в Debug и текущем Release-профиле; с STAB-01B Release оптимизирован (opt-level=3). Реальные программы не публикуются. Тест real_cio_structure помечен ignore и запускается вручную при наличии именно исходного эталона.

```powershell
cargo test --locked
cargo test --locked --release
cargo test --locked --test real_cio real_cio_structure -- --ignored
```

## Матрица приёмки

Заполнять PASS / FAIL / NOT TESTED, указывать SHA и номер run. Наличие теста не означает PASS.

| ID | Сценарий | Метод |
|---|---|---|
| CA-01.01–02 | demo, timer, messages | CLI smoke + GUI вручную |
| CA-01.03–05 | OUT/OUT-NOT/SET/RST без адреса, каскад | tests/stab_01a.rs, дочерний процесс 10 с |
| CA-01.06–08 | пустые операнды, стек, неизвестная команда | регрессии |
| CA-02.01–04 | неизменность LST, одинаковые пути, ссылки, существующий экспорт | регрессия hard link; symlink/relative вручную |
| CA-02.05–06 | BOM/CRLF/LF, невалидная UTF-8 | регрессии |
| CA-03.01–02 | BMOV: 24 чтения и 24 записи, границы | регрессии |
| CA-03.03–06 | Register, overflow, ведущие нули, неверные адреса | регрессии |
| CA-04.01–03 | Check и коды 0/1/2, нулевой Selftest | регрессии |
| CA-04.04–07 | запуск GUI, сочетания, диагностика ошибки запуска, версия | Windows вручную |
| CA-05.01–04 | Debug, Release, CI, архив с двумя EXE | Actions |
| CA-05.05–06 | геометрия Ladder и документация | сравнение с оригиналом и review |

### Ручная Windows-приёмка

1. Скачать Preview конкретного SHA, проверить ZIP SHA-256.
2. Запустить GUI без аргументов, открыть три штатных примера; проверить размеры окна, контакты, ветви, TMR/CNT/GRP.
3. Проверить Ctrl+O, Ctrl+F, F1/F3/F5/F7–F9, переключение сетей, закрытие окна.
4. Открыть повреждённый синтетический LST; увидеть диалог и отметку неполного анализа. Проверить последующую загрузку штатного файла.
5. Проверить CLI check и повторный экспорт, включая относительные пути и ссылки; сравнить исходные байты.
6. При наличии локальных эталонов YRC1000 сравнить с Ladder Editor. DX100/DX200 не заявлены как проверенные.

**Протокол:** SHA, версия, Windows build, файлы (обезличенные идентификаторы), результаты CA, замечания и решение о приёмке. Любой FAIL по обязательным CA блокирует публикацию. Известные архитектурные риски остаются отдельным долгом; при воспроизведении сбоя GUI публикацию остановить.

## Регрессия Windows CI

Run 47036317357 — FAIL на Debug tests (E0609 и недостижимые обработчики). Исправление: поле w_param, три Win32-константы, deny(unreachable_patterns). При повторной приёмке обязательно проверить закрытие окна, Ctrl+O/Ctrl+F, F1/F5 и перемещение схемы средней кнопкой мыши. Статус до успешного CI: NOT TESTED.

## UI-ZOOM.01 — ручная приёмка

- ZM-01: открыть demo.lst, кнопки − / 100% / + справа в шапке Ladder.
- ZM-02: +/− изменяют масштаб на 15 п.п., центральная кнопка сбрасывает 100%; границы 40–250%.
- ZM-03: меню, Ctrl+Plus/Minus/0, Ctrl+колесо обновляют центральный индикатор; колесо шаг 10 п.п.
- ZM-04: перемещение разделителей, изменение размеров окна; кнопки остаются в Ladder, на очень узкой области скрываются, меню доступно.
- ZM-05: на максимальном масштабе схема не перекрывает шапку/панели; панорамирование и выбор элементов работают согласованно.
- ZM-06: нажатие кнопок не выбирает элементы схемы; переход между сетями не сбрасывает масштаб.

Автоматически: zoom_tests::bounds_and_reset, zoom_tests::buttons_follow_right_edge_and_do_not_overlap_content. До CI и ручной проверки статус NOT TESTED.

## STAB-01B — Windows GUI (WB-QA)

- WB-QA-01: 100 переключений сетей; отсутствие пустого списка/схемы.
- WB-QA-02: 50 загрузок штатных LST, в том числе F5; восстановление после ошибочного файла.
- WB-QA-03: 50 открытий и закрытий F1, фильтр, RU/EN; повторный вызов не создаёт второе окно.
- WB-QA-04: диалоги комментариев OK/Cancel/крестик, перемещение окон и повторная отрисовка. Только тестовые копии.
- WB-QA-05: ZM-01–06 и клики по элементам при масштабе/панорамировании.
- WB-QA-06: измерить GDI/USER Objects после прогрева и серии циклов, проверить отсутствие устойчивого роста.
- WB-QA-07: Debug/Release (opt-level=3) — одинаковые результаты анализа и визуальная работоспособность.
- WB-QA-08: закрытие основного окна через крестик/Файл → Выход; отдельно `ladder-gui.exe --library`, закрытие единственного окна завершает процесс.

Автотесты state_tests проверяют запрет повторного изменяемого заимствования и реальное скрытое окно Win32: WM_NCCREATE, вложенный SendMessageW, WM_CLOSE/WM_NCDESTROY и освобождение оконной ссылки Rc. Ручная Windows-приёмка и проверка ресурсов пока NOT TESTED. Повторные уведомления о программном изменении контролов игнорируются во время активного обработчика, paint/size/close отложены; проверить сценарии модальных диалогов.

## UI-TOOLBAR.01 — приёмка

- TB-01: верхняя панель содержит поле поиска и кнопку библиотеки, без F3/Shift+F3, F1, F7/F8/F9, Ctrl+M подсказок.
- TB-02: кнопка открывает библиотеку без файла и с открытым файлом; повторный клик активирует существующее окно. F1 и меню сохранены.
- TB-03: изменение ширины окна не перекрывает поле поиска; при ширине менее 162 px кнопка скрывается, доступна команда меню.
- TB-04: RU/EN внизу правой панели отсутствует, клик в прежней зоне не меняет язык; языковые команды меню и библиотеки работают.
- TB-05: поиск, вкладки, масштаб, Ctrl+M/Ctrl+Shift+M работают как прежде.

Автотест toolbar_tests::library_icon_and_search_do_not_overlap. Ручная приёмка и WB-QA ещё не подтверждены.

## CI-FIX.01 — коллизия временных каталогов

Run 47046829657 после merge PR #5: FAIL, export_protection, тестовый helper Temp::new, Windows error 183 AlreadyExists. Имя PID + время не гарантирует уникальность параллельных вызовов. Исправление: атомарный sequence, create_dir и повтор только при AlreadyExists; чужие каталоги не удаляются. Регрессия concurrent_temp_dirs_are_isolated (16 потоков). Проверки защиты исходника и hardlink не ослаблены. Удалён мёртвый GUI-код из 30 предупреждений. Требуются повторный Debug/Release CI и ручные TB/WB-QA; публичный релиз не требуется.

## UI-NOTES.01 — ручная приёмка

- NC-QA-01: кнопка сети, добавление/редактирование/удаление, [*], F5.
- NC-QA-02: контакт/катушка/точный операнд, единый комментарий по адресу; константы не сигналы.
- NC-QA-03: правый клик по сети, списку сетей, сигналу и таблице; отмена меню, поиск и копирование адреса.
- NC-QA-04: кириллица, строки, обратный слеш, длинный текст, отмена, очистка с подтверждением.
- NC-QA-05: F5/перезапуск, legacy, изменённая сеть [?], orphan сохранён.
- NC-QA-06: отказ записи, повреждённый sidecar, внешнее изменение, SHA исходного LST.
- NC-QA-07: узкие панели, масштаб/pan, TB/WB-QA, 0 warnings.

Автотесты notes roundtrip, legacy/conflict, toolbar geometry. Ручная приёмка не выполнена. Одновременное редактирование одного sidecar двумя процессами не поддерживается: проверка baseline не является блокировкой между последней проверкой и rename.

## STAB-01C — подтверждённые семантические дефекты

- SC-QA-01: корректная GSTR/GOUT → один GRP, 8 чтений и 8 записей; ошибочная/одиночная пара → PAR-GRP, восстановление на STR.
- SC-QA-02: BMOV корректных байтовых/регистровых диапазонов; повреждённый любой операнд не создаёт частичный индекс; W# и не-M регистры в BMOV требуют документального подтверждения (не объявляются поддержанными).
- SC-QA-03: W# неверного выравнивания и MUL переполнения не порождают ложных ссылок назначения.
- SC-QA-04: поиск #NNNNN/NNNNN (если адрес есть в индексе), W#NNNNN/WNNNNN; константы не смешиваются с найденным адресом.
- SC-QA-05: повторить штатные demo/timer/messages, ручную NC-QA на тестовых файлах. Реальные DX100/DX200/YRC1000 требуют локальных эталонов.

Автоматически: tests/stab_01c.rs. Внутренняя таблица инструкций — исходное ограничение, не независимая верификация документации YASKAWA. Полная проверка стека и точных source-line ссылок остаётся в STAB-01C.

## STAB-01C — Source Provenance (PR #9)

- SC-08: повторные контакты одного адреса, STR/AND/OR-NOT и катушка — собственные source-line и мнемоники.
- SC-09 (исторический тест PR #9, заменён PR #21): STR A / STR B / CNT / OUT — A=Count, B=Reset, OUT от Q; одна сеть, точные исходные ссылки и replay обоих условий. Старое разделение на две сети признано дефектом.
- SC-10: GRP source/destination указывают на GSTR/GOUT; TMR + OUT — разные строки.
- SC-11: объединённые ветви, строгая проверка источника условия.
- SC-12: незавершённый стек диагностируется как PAR-STACK.
- SC-13: ограничения 128/512, диагностика PAR-LIMIT, восстановление после нового STR.

Ручная проверка правого инспектора, поиска, комментариев после изменения source-line. Полный replay исполнения контроллера и независимая проверка распределения стека между выходами не реализованы; selftest проверяет булево выражение по сохранённой последовательности условия. WB/TB/NC-QA не подтверждены. Публичный релиз только по запросу.

## STAB-01D — ES-QA

- ES-01: точный адрес, алиасы, отсутствующий/невалидный адрес и константа; addr/read/write/op/text.
- ES-02: BMOV/GRP/слова и покрытые адреса, раздельные роли.
- ES-03: CLI AND по сети, точные строки, предупреждение о неполном анализе.
- ES-04: HTML офлайн, те же запросы и множество сетей; клик по SVG, сброс, секции, prev/next; ручная проверка браузера обязательна.
- ES-05: GUI контекстное меню, Enter, F3/Shift+F3, переход к секции/сети, прокрутка, вкладка мнемоник и восстановленная ветвь.
- ES-06: отсутствие ложной подсветки соседнего адреса, повторная загрузка, пустой запрос, регрессия NC/TB/WB.

HTML использует экспорт Rust-индекса, но выполняет режимы запроса в JS и группирует по сетям; CLI допускает несколько аргументов, GUI/HTML — один запрос (text: поддерживает пробелы). Не заявляется полное паритетное тестирование браузера. Автотесты tests/stab_01d.rs. Поиск по импортированным именам и заметкам, точное выделение графического операнда и граф зависимостей — следующие функциональные улучшения.

PR #10 CI correction: runs 47054983590 / 47054976650 failed at compile (src/main.rs:72, unescaped quotes in CLI help). Escaped quotes, added CLI help regression. Mnemonics scroll uses the same source_rows as rendering, including restored condition. All original tests retained; rerun Debug/Release CI before merge.

PR #10 second CI correction: runs 47056276775 / 47056269240 compiled and reached tests, but HTML semantic index test failed (display address M001 instead of canonical M1). Export canonical keys via signals::normalize for addr/read/write and global bit keys, preserving display text. Original failing assertion retained. Added per-card parity regression for bit/word/register aliases and covered bits; browser interaction still requires manual acceptance.

## UI-THEME.01 — TH-QA

- TH-01: Light/Dark/System, все шесть палитр, быстрое переключение и независимость параметров. Нет потери текущей сети/поиска/масштаба.
- TH-02: читаемость GDI Ladder, списка, выбранной сети, инспектора, вкладок и результатов; NC отличается символом, цвет не означает онлайн-статус.
- TH-03: поле поиска, библиотека (включая --library), редактор комментария, выделение/клавиатура, меню и системные диалоги. Нативные меню/скроллбары могут оставаться светлыми; это документированное ограничение, не полная системная темизация.
- TH-04: переключить тему Windows в System; фиксированные режимы не меняются. DWM заголовок по поддержке ОС.
- TH-05: перезапуск, восстановление настроек, повреждённый/недоступный appearance.conf, ошибка сохранения, исходный LST и notes не меняются.
- TH-06: resize, клавиатура/поиск, контекстные меню, hover; 50 переключений темы и палитры, GDI/USER до/после прогрева, отсутствие утечек. Точные visual/DPI/high-contrast сценарии требуют Windows-проверки.

Автотесты src/theme.rs: 12 комбинаций цветов и контраст 4.5:1 для основных текстовых токенов, независимость, парсинг 18 конфигураций и сохранение/замена. Ручная QA ещё не подтверждена; WB/TB/NC/ES остаются открытыми. Tooltip, полноценная owner-draw темизация системных меню и High Contrast не заявлены. Публичный релиз только по запросу.

## GUI-NEXT.A — GN-A-QA

- A-01: обе сборки работают независимо; legacy CI без регрессии. NEXT dependency lock зафиксирован до слияния.
- A-02: запуск пустого приложения, открыть demo/timer/messages через диалог и CLI-аргумент; отмена, повторное чтение F5, закрытие; неверный путь/UTF-8 не уничтожает открытый документ.
- A-03: компактное тематическое меню, цветовые образцы без текста, один Light/Dark; выбор не изменяет исходные LST.
- A-04: перезапуск, совместимость appearance.conf, системные шрифты/кириллица.
- A-05: дерево PART, фильтр, выбор сети, Inspector, изменение размеров/скрытие панелей.
- A-06: мнемоники, сигналы, поиск, Alarm/Message; базовая библиотека. Ladder и полные инженерные операции — B/C.

Ручные проверки выполняются на Windows Preview; устаревшие GPU и RDP исключены. Автотесты отдельного пакета: загрузка/навигация, отказ файла, COLORREF. До lockfile и CI PASS слияние не выполнять.

## GUI-NEXT.B — GN-B-QA (совместно с A)

- B-01: demo/timer/messages; контакты NO/NC, катушки OUT/OUT-NOT/SET/RST, параллельные ветви и каскады без пересечений.
- B-02: блоки с параметрами из instr.rs, константы не считаются сигналами, цвета категорий независимы от палитры.
- B-03: Лента по умолчанию, Фокус, выбор из навигатора/поиска, прокрутка к выбранной сети.
- B-04: 40–250%, сброс, прокрутка по двум осям/drag, размеры окна, тёмная/светлая темы, выбор операнда и инспектор.
- B-05: файл с тысячами сетей, время загрузки и плавность прокрутки; кэш и видимый диапазон, нет повторного layout при перерисовке.
- B-06: regression A-01–06, legacy CI, исходный LST неизменён. Точное выделение source-line, контекстные меню, комментарии и экспорт — C.

Автотесты: variable height range, cascade geometry, zoom/constant, synthetic 2000 networks. До Windows визуальной проверки не считать B принятым. Legacy GPU/RDP не проверяем по согласованию.

## GUI-NEXT.C — GN-C-QA

- C-01: автоматические и ручные имена, приоритеты, кириллица UTF-8, ошибка чтения, таблица/инспектор.
- C-02: сетевой и сигнальный комментарий, multiline, отмена, подтверждение удаления/legacy, F5, конфликт внешнего изменения и повреждённый sidecar; исходный LST неизменён.
- C-03: адрес/read/write/op/text/name/note, F3/Shift+F3, клики XREF и history; точный исходный LST, однозначный графический выбор, GRP/cascade.
- C-04: ПКМ на сети, сигнале/операнде и таблице, копирование, фильтр и сортировка сигналов, библиотека.
- C-05: CSV UTF-8, HTML, SVG, запрет перезаписи, отказ записи. HTML/SVG не включают имена/комментарии, CSV полный индекс.
- C-06: регрессия A+B, реальные файлы и функциональный паритет в D. Legacy encoding/orphan migration и concurrency остаются ограничениями.

5 новых автоматических тестов: история, CSV экранирование, create_new, notes/name/search/conflict, provenance повторных контактов/каскада. Windows UI QA обязательна.

C control review: standalone SVG now has xmlns, internal styles, white background; search rows select exact hit index even when the LST line is shared; OS close while editor is open is cancelled. Added SVG regression. Core NAM parser now bounds 8-line blocks and uses checked arithmetic; malformed extra rows are ignored, no address spill/panic. Added root regression. Full diagnostic validation of name-file contents remains a future task.

## GUI-NEXT.D + STAB-01F

Единая матрица D-01–D-08, процедура локального --audit и протокол реального файла: [ACCEPTANCE-NEXT.md](ACCEPTANCE-NEXT.md). Добавлены три автотеста (локальный аудит samples, пустой документ, фильтр CSV), расширен тест notes. Release smoke запускает --audit для трёх samples. Smoke требует нулевых ошибок provenance/геометрии/поиска и сформированного отчёта, но не объявляет предупреждения PASS. Реальные производственные fixtures отсутствуют; старый ignored test остаётся явно NOT TESTED. До D-08 не удалять legacy.

PR #15 CI correction: both runs 47100459847 and 47100426321 failed in NEXT compilation; legacy Windows job passed. Fixed Rust comparison with negative literal and replaced unavailable raw_scroll_delta with egui 0.38 documented InputState::zoom_delta() for Ctrl+wheel over Ladder. Existing tests and acceptance smoke unchanged. Visual Ctrl+wheel behavior remains D-02 manual QA. Repeat Windows CI before merge.

D-FIX.01: регрессии полного текста/общей высоты, видимого диапазона, отключения аннотаций, Unicode wrap и workspace options. GUI-проверки FX-01–08 в ACCEPTANCE-NEXT.md. PAR-END сохраняется до выяснения структуры оригинала. CI не заменяет ручное сравнение. Нет новых зависимостей.

D-FIX.01 review: source horizontal extent cached at presentation rebuild; clicking a source row preserves vertical viewport. Added auto-name discovery regression with DAT/NAM case variants and priority collision. Geometry core unchanged; repeated locked CI required.

D-FIX.01 CI correction: runs 47260785402 / 47260776557 compiled NEXT, 19/20 tests PASS; actual-case provenance assertion failed on Windows because exists() succeeded for a path with a different spelling. Enumerate directory entries once, retain actual filenames, exact spelling preferred, ambiguous fallback diagnosed. Original assertion retained and expanded to all three sources; added platform-independent exact/fallback/ambiguity test. Replaced deprecated Ui::id with Ui::scope_id. No acceptance checks disabled. Re-run locked Windows CI; target NEXT 21 tests.

HELP.01: tests for catalog coverage, exact/full-text search, context selection and Boolean examples. Manual H-01–06 in HELP.md. No new dependencies; locked Windows CI.

HELP.01 source research: three parser tests cover documented PART 1→2 without intermediate END, missing final END including empty PART 2, and unexpected boundaries. No invented end_line, no suppression of final END. Repeat real audit before closing GN-DEF-04.

HELP follow-up: synthetic examples use auxiliary relay addresses; CNT two-input sketch was used before PR #21; now shared renderer, cross-check sources accessible from Help. Validate visual appearance on Windows.

## PR #21 — D-FIX.02, контроль качества

- Ошибочные старые тесты CNT обновлены согласно двухвходовой модели, не отключены. Исправлен синтетический demo.lst: добавлен отсутствовавший Reset, эталон 15 сетей/42 инструкции (PART 1 10, PART 2 5); проверять нулевые warnings, roundtrip и границы. Не менять производственные LST.
- Положительные и отрицательные тесты CNT, вложенные C/R, exact provenance, separate flag effects и независимый oracle с намеренно повреждённой моделью. Boolean replay не проверяет скан и не заменяет независимую проверку.
- CI PR 47320794689: Debug 103 PASS / 1 ignored, Release 103 PASS / 1 ignored, NEXT 33 PASS; три отчёта smoke PASS, 0 warnings/findings. Старый ignored fixture не зачтён.
- Исторический smoke PR #21 не являлся строгим gate; QA-02 исправлен PR #23. Перед D-08 проверить итог PASS, warnings, stateful findings, geometry/provenance и привязки notes.
- Ручные результаты, GD и SF-A01–07 — только в [ACCEPTANCE-NEXT.md](ACCEPTANCE-NEXT.md). D.4: повторяемые замеры автоматизировать, GUI lifecycle и визуальные свойства проверять вручную.

## QA-02 — строгий NEXT Acceptance Smoke

В существующем Windows workflow положительные samples (`demo`, `timer`, `messages`) должны вернуть exit 0 и полный PASS; проверяются точные строки отчёта, равенство coverage/replay, ожидаемое число CNT/TMR (3/1/0), отсутствие findings, warnings, ошибок provenance/геометрии/поиска и orphan notes. Отдельный временный синтетический файл содержит корректную сеть и CNT без Reset: exit 1, PAR-CNT, ненулевые stateful findings и REVIEW REQUIRED обязательны. Ошибка ввода/вывода (exit 2) не считается ожидаемой диагностикой. Отчёты печатаются в CI до проверки статуса. Новых зависимостей нет. Успешный CI необходим для закрытия QA-02, не является ручной SF-приёмкой.

## D-CUTOVER

QA-02 accepted (PR #23 main CI 47356220153). SF 7/7 и SP 9/9 приняты владельцем на 47344841308, raw STAB/metrics не приложены; подробности в ACCEPTANCE-NEXT.md. CT-09 проверяет основной ZIP (SHA256, BUILD.txt role=primary/sha/run/target, наличие NEXT/CLI/docs/samples, отсутствие Legacy GUI, запуск извлечённых CLI check и NEXT --audit), прежний Legacy ZIP и строгий smoke. Не изменять ранее принятый runtime и не отключать тесты. Не считать CI доказательством полной совместимости всех контроллеров.

## TRACE.01

TE-A01–12 implemented as integration tests in tests/trace.rs. Run cargo test --locked --test trace plus existing full Windows Debug/Release and NEXT/QA-02/package checks. Tests verify negative paths, invalid model boundaries and preservation of AST/XREF, not only graph counts. Windows CI passed in PR #26; no production fixtures uploaded. See TRACE.md.

## TRACE.02–03 and release candidate

PR #27–29 merged. Main run 47493522257: both Windows jobs SUCCESS. Local core TA-01–09 9/9 PASS on an engineering listing; TA-10 Linux core timing is not a Windows UI measurement. Manual TRACE acceptance remains pending (see TRACE.md). Do not include private listings or detailed engineering reports in the repository or release ZIP. Primary package includes TRACE.md and release notes; existing QA-02 and package tests remain required.

## COMPARE.01

Run cargo test --locked --test compare (CE-A01–16) and the existing full Windows CI. No real production fixtures included. See COMPARE.md for scope and ambiguity/coverage rules.

## COMPARE.02

CW-A01–09 in gui-next/src/compare.rs: independent snapshots, filters, swap/reload, exact side-local coordinates and byte-based stale-source rejection, metadata, ambiguity, read-only behavior. Windows NEXT tests and full workflow required; CW-M01–02 manual checks in COMPARE.md.

## COMPARE.03

CI-A01–14 in tests/impact.rs; CI-W01–02 in gui-next/src/compare.rs. Existing full Windows CI required; local core locked suite 140 PASS, 2 existing ignored, GUI-NEXT Windows MSVC check PASS. Real local self/modified-copy smoke passed (0 roots vs 1 root/5 observed addresses); no production files committed. CI-M01–02 manual and CW-M01–02 remain open; see COMPARE.md.

## WORKSPACE.01

WE-A01–09 в tests/project.rs: cargo test --locked --test project. WE-W01–03 в NEXT project/compare: состояние проекта, ссылки, сохранение и открытие пары с сохранением предыдущего состояния при ошибке. Требуется полный locked Windows workflow, включая пакет с WORKSPACE.md. WE-M01–03 — ручная Windows-приёмка по WORKSPACE.md.

## WORKSPACE.02

WI-A01–12 в tests/inventory.rs (WI-A11 symlink на Unix, junction на Windows), cargo test --locked --test inventory. WI-W01–02 в NEXT project и дополнительная проверка WE-W03 в compare; полный Windows workflow и WI-M01–03 по WORKSPACE.md. Отпечатки не криптографические, без гарантии идентичности при коллизиях.

## WORKSPACE.03

WR-A01–10 в tests/project_report.rs (cargo test --locked --test project_report); WR-W01–03 в NEXT project_report. Полный Windows CI и WR-M01–03, WE-M01–03/WI-M01–03 по WORKSPACE.md. Не считать обзор или анализ доказательством безопасности. TXT содержит инженерные данные и не публикуется автоматически.

## FINAL.01

Аудит базы main и результаты smoke: [FINAL_ENGINEERING_AUDIT.md](FINAL_ENGINEERING_AUDIT.md). Финальный протокол FR-01–08 — [FINAL_ACCEPTANCE.md](FINAL_ACCEPTANCE.md). Не считать локальную компиляцию MSVC и один реальный backup заменой Windows-приёмке. Регрессии FA-01/02 обязательны перед повторной проверкой; не отключать тесты ради PASS.


## FINAL.01-FIX — регрессии FA-01/02

- `cargo test --locked --test final_01_fix`: пустой файл, только заголовок, пустой PART, только комментарии, только сообщения; обе стороны и valid/empty в обоих направлениях; валидный листинг с сообщениями. Проверяются диагностика стороны, статус COMPARE/Impact, exit codes CLI и неизменность входов.
- `cargo test --locked --test project_report fa_01`: зарегистрированные неизменённые снимки с пустой стороной не получают положительный статус анализа.
- `cargo test --locked --bin ladder-gui fa_02`: новый CSV, повторная запись и hardlink на исходник; проверка неизменных байтов.
- `cargo test --locked --manifest-path gui-next/Cargo.toml fa_01`: состояние NEXT COMPARE/Impact и восстановление при загрузке валидной пары.
- Полный Windows CI Debug/Release, NEXT и packaging обязателен. Ручной сценарий: открыть пустой/валидный LST в обоих направлениях и проверить предупреждения; в Legacy повторить экспорт в существующий CSV и проверить SHA-256 исходника и CSV. FR остаются открытыми до итоговой приёмки.

## FINAL.02

Кандидат и инженерная матрица FE-01–08: [FINAL_ACCEPTANCE_RUNBOOK.md](FINAL_ACCEPTANCE_RUNBOOK.md). Не изменяет согласованные FR-01–08. PR #39 Windows #204 SUCCESS (181/181 Debug и Release, NEXT 57; 2 исторических ignored в каждом root профиле); main #205 SUCCESS (тот же состав тестов); позже повторить CI на итоговом SHA выпуска. FE-01.01–02, FE-02.01–02, FE-03.01–05, FE-04.01–02, FE-05.01–02, FE-07.01–02 и FE-08.01 PASS по сообщению владельца, FINAL.02 16/16 PASS; FR-08 стабильно не закрыт (FINAL.04); приватные листинги не включать в Git.

## FINAL.04

Windows Debug/Release, NEXT и QA-02 сохраняются. Дополнительно verify primary/Legacy ZIP, пакетный CLI smoke, release-package: `python3 -m unittest discover -s scripts -p 'test_verify_release.py' -v`, проверка обоих фактических ZIP по SHA256/BUILD.txt/составу/CRC. Негативные тесты: подмена ZIP или хеша владельца, некорректный manifest, пропущенная документация, лишняя/дублированная запись, неверные поля BUILD.txt. Stable Release запускается только после отдельного разрешения; не тестировать реальной публикацией. Повторная приёмка нового main SHA обязательна, Preview #205 не переносится автоматически.
