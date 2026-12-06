# ⚠ Технический долг

| ID | Проблема | Приоритет | Этап |
|---|---|---|---|
| GUI-01 | static mut APP, повторный вход Win32 и aliasing UB — исправление в кандидате, приёмка WB-QA | P1 | 01B |
| GUI-02 | подмена WNDPROC, проверка ABI и жизненный цикл окон — кандидат WB | P1 | 01B |
| GUI-03/04 | освобождение ресурсов, завершение --library — кандидат WB | P1/P2 | 01B |
| GUI-05 | ошибки сохранения комментариев — NEXT D.1 и SF-A05 приняты для fixture; общая orphan migration остаётся | P2 | 01E |
| PAR-02/03 | диагностика стека и provenance PR #9; независимый полный replay и модель контроллера остаются | P1 | 01C |
| PAR-08/09 | лимиты условий 128/512 в PR #9; lossless round-trip документа остаётся | P2 | 01C |
| SIG-02/04 | BMOV: исправление ложных диапазонов в PR #8; W# требует подтверждения, нечётные диапазоны и Unknown/ReadWrite остаются | P2 | 01C |
| SIG-08 | точные позиции ссылок — PR #9, проверка CI | P2 | 01C |
| SEARCH-01 | GUI/CLI общий Rust-поиск; HTML индекс из Rust, паритет браузера требует проверки | P2 | 01D |
| NOTES-01 | атомарная запись и ошибки чтения — кандидат UI-NOTES.01; автоматическая миграция orphan отложена | P2 | 01E |
| ENC-01 | legacy-кодировки отложены; NEXT.C показывает ошибки импорта UTF-8 | P2 | 01E |
| QA-01 | локальный отчёт и smoke; YRC1000 SF и D.4 приняты; другие fixtures и численный baseline остаются | P2 | 01F |
| DIAG-01 | структурированные severity/code/span для всех сообщений | P2 | 01C |
| CIO-DEF-01 | CLOSED: PR #21, SF-A01–07 PASS для YRC1000 fixture | — | D.3 |
| CIO-DEF-02 | ACCEPTED в статическом объёме, SF-A06 PASS; полный reaching-definition/scan model не реализован, дальнейшая модель TRACE | P2 | TRACE |
| QA-02 | CLOSED: PR #23 merged, CI 47344841308 и main 47356220153 SUCCESS | — | D.3 |
| QA-03 | ignored real_cio_structure закрепляет старый архивный эталон 322/863; после CNT fix требует того же файла и независимого эталона, не заменять текущим 323/867 | P2 | D.3 |
| NOTES-02 | ACCEPTED для CIO-FIXTURE-01 (SF-A05 PASS); общий риск orphan/unbound остаётся, резервная копия и ручная сверка, не перепривязывать автоматически (NOTES-01) | P2 | дальнейшая миграция |
| CI-02 | runner warning: actions/checkout@v4 и upload-artifact@v4 используют устаревший Node 20; runner принудительно Node 24. Обновить отдельно после проверки совместимости; не блокирует текущий PASS | P3 | maintenance |
| DOC-01 | одинаковая версия preview.1 для нескольких SHA; точная идентификация по BUILD.txt и SHA обязательна, новая версия по согласованному релизному этапу | P3 | release |
| FA-01 | Пустой LST: ложный COMPLETE в COMPARE/Impact — исправление PR #39 merged, регрессии Windows CI #204 PASS; ручная FR 03 PASS по владельцу на #205 | P1 | Закрыто на #205; повтор на релизном SHA |
| FA-02 | Legacy Signals CSV перезаписывает существующий экспорт — create_new PR #39 merged, регрессия Windows CI #204 PASS; ручная FR 04 PASS по владельцу на #205 | P1 (Legacy) | Закрыто на #205; повтор на релизном SHA |
| FA-03 | Stable Release workflow и кандидат 0.18.0 подготовлены; уникальность тега проверяется при публикации; итоговый SHA/run и разрешение ещё открыты | Release blocker до проверки | FINAL.04/05 |
| FA-04 | FINAL_ACCEPTANCE.md, RUNBOOK и AUDIT добавлены в состав/verify обоих ZIP; CI и проверка итогового пакета открыты | Release blocker до проверки | FINAL.04 |
| FA-05 | Синхронный анализ и рост RSS при BMOV; FE-05.01–02 PASS по владельцу на #205, блокер не заявлен, численный Windows baseline не предоставлен | P2 (документированный риск) | Сопровождение; повтор при воспроизведении |

Подробности, воспроизведение и FR: [FINAL_ENGINEERING_AUDIT.md](FINAL_ENGINEERING_AUDIT.md).

PR #1 не устраняет все дефекты. В кандидате STAB-01B оптимизация Release включена; ручная проверка и контроль ресурсов ещё необходимы. Никакие проверки не подтверждают пригодность схемы для изменения реального оборудования без сверки с оригиналом. Не использовать для записи в контроллер.

Cutover не объявляет закрытыми исторические Legacy WB/TB/NC/ES и полную семантику контроллеров. D.4 принята по протоколу владельца, численный baseline отсутствует. Открытые риски не означают выявленный новый блокер в согласованном объёме NEXT; вновь выявленный P0/P1 требует отдельного рассмотрения.

TRACE.01 limitations: execution-aware reaching definitions, exact mixed-width/overlapping/partial-register transfer semantics, bitwise/shift/conversion lane formulas, controller-specific register/address validation and unknown source instructions remain unresolved or potential. No runtime simulation. TRACE.03 to refine and verify; do not present potential paths as exact. TRACE.02 will consume graph diagnostics and budgets. CIO-DEF-02 retained for execution-aware analysis.
