# 🗺 Дорожная карта

| Этап | Цель | Состояние |
|---|---|---|
| STAB-01A | Core Reliability: парсер, защита файлов, индекс, ACCEL, диагностика | PR #1/#2 merged; CA 52/52 PASS |
| UI-ZOOM.01 | Кнопки масштаба в области Ladder | PR #3 merged; ZM 6/6 PASS |
| STAB-01B | Windows GUI: владение состоянием, ABI, жизненный цикл, ресурсы | PR #4 merged, CI PASS; WB-QA не завершена |
| UI-TOOLBAR.01 | Убрать дублирующие подсказки, кнопка библиотеки | PR #5 merged; TB ещё не подтверждена; CI-FIX.01 закрыт |
| CI-FIX.01 | Изоляция тестов и очистка предупреждений | PR #6 merged, CI PASS, 0 warnings |
| UI-NOTES.01 | NC-01–NC-05: инженерные комментарии | PR #7 merged, CI PASS; NC-QA не завершена |
| STAB-01C | Семантика: типизированные адреса, роли, инструкции и диапазоны | PR #8/#9 merged, CI PASS; совместимость требует эталонов |
| STAB-01D | Единый поиск CLI/GUI/HTML | PR #10 merged, CI PASS; ES-QA не подтверждена |
| UI-THEME.01 | Classic Light, Graphite Dark, System; палитры, Win32, сохранение | PR #11 merged; TH 6/6 PASS |
| STAB-01E | Надёжные имена, комментарии, миграция данных | D.1 / D-04 ACCEPTED; SF-A05 PASS для YRC1000; общая orphan migration и legacy encoding остаются |
| STAB-01F | Комплексная приёмка на реальных CIOPRG | D.3 / D-06 ACCEPTED для CIO-FIXTURE-01 YRC1000; DX100/DX200 не подтверждены |

## PR #1 — утверждённые решения

- CR-01: толерантный парсер с диагностикой и восстановлением после нового STR/STR-NOT.
- CR-02: создание только новых экспортных файлов.
- CR-03: строгая UTF-8, BOM, диагностика; legacy по образцам.
- CR-04: локальные подтверждённые исправления индекса, не полная ревизия семантики.
- CR-05: локальные Win32 исправления, профиль Release без изменений.
- CR-06: CLI 0/1/2, неполный анализ не PASS.
- CR-07: один Windows workflow; синтетические регрессии.
- CR-08: русская документация, MIT, Preview с SHA.

Историческая версия кандидата PR #1: 0.15.1. Первый публичный релиз допускается после слияния PR #1 и всех согласованных проверок; он не означает завершение STAB-01B–F. Следующие версии определяются по объёму изменений.

## Регламент публикации

Windows Preview автоматически для каждого PR/merge. Публичный GitHub Release только по отдельному запросу владельца, не автоматически после приёмки.

## GUI-NEXT — согласовано 2026-12-03

GN-01–GN-06 и дополнения: см. [GUI-NEXT.md](GUI-NEXT.md).

| Этап | Цель | Статус |
|---|---|---|
| GUI-NEXT.A | Foundation & Workspace | PR #12 merged, CI PASS; ручная A+B приёмка |
| GUI-NEXT.B | Ladder Rendering Engine | PR #13 merged, CI PASS; ручная приёмка |
| GUI-NEXT.C | Engineering Workspace, включая STAB-01E | PR #14 merged, CI PASS; ручная C приёмка |
| GUI-NEXT.D | Migration Acceptance и STAB-01F | PR #15–23; D.1–D.4 ACCEPTED; D.5 завершён, CO-01–07 реализованы |

Переход не закрывает предыдущие открытые матрицы WB/TB/NC/ES; они включаются в проверку паритета.

GUI-NEXT.D-FIX.01 — PR #16, 0.16.0-rc.2. D-01–03 приняты на Build 47128760920 (34/34), D-04: 10/13 PASS, 3 FAIL. GN-DEF-01–07 согласованы. Исторические FAIL закрыты ED-01–09 (Build 47305286136); D-06 впоследствии принят на YRC1000 (SF 7/7).

HELP.01 — Engineering Help Center, PR #18–20 merged, функциональная и регрессионная приёмка ACCEPTED. SF-A05 PASS. GUI-NEXT.D-FIX.02 — PR #21 merged, SF-A01–07 PASS, QA-02 PR #23 merged.

## Завершение GUI-NEXT.D — GD-01–09 утверждены

| Группа | Состояние |
|---|---|
| D.1 Engineering Data | ACCEPTED (ED 9/9) |
| D.2 Parity & Exports | ACCEPTED (D-05 8/8) |
| D.3 Real CIOPRG | ACCEPTED — SF 7/7, YRC1000; остальные модели отдельно |
| D.4 Stability & Performance | ACCEPTED — SP 9/9, численный baseline не предоставлен |
| D.5 Cutover | COMPLETED — CO-01–07; GUI-NEXT основной |
| TRACE | Реализация TRACE.01–03.B завершена; TRACE.03.C ручная приёмка открыта |
| COMPARE / WORKSPACE | Реализация завершена; ручная приёмка открыта; расширенные аннотации SVG/HTML отложены |

GUI-NEXT основной с момента merge cutover; Win32 временно Legacy, только критические исправления, не удалять без отдельного решения. Публичный релиз по отдельному разрешению. Канонический журнал — [ACCEPTANCE-NEXT.md](ACCEPTANCE-NEXT.md), открытые риски — [TECHNICAL_DEBT.md](TECHNICAL_DEBT.md).

## TRACE — TS-01–10 approved

| Stage | Scope | Status |
|---|---|---|
| TRACE.01 | Typed graph, semantic builder, bounded directed queries, SCC, provenance and TE-A01–12 | Merged in PR #26; Windows CI passed |
| TRACE.02 | Interactive workspace, Tree/Graph/Ladder, Boolean Logic Inspector, context menu, history/pin/focus/copy | Merged in PR #27; Windows CI passed; manual acceptance pending |
| TRACE.03 | Coverage, real YRC1000 engineering tasks, performance and Help | A: merged in PR #28; B: merged in PR #29; C: local core acceptance 9/9 PASS, Windows manual acceptance pending |

See [TRACE.md](TRACE.md). No execution-aware simulation or new dependencies in TRACE.01.

## COMPARE

- COMPARE.01 — общий Rust engine и CLI; CE-A01–16, merged PR #31.
- COMPARE.02 — рабочее окно baseline/candidate, изменения и Ladder side-by-side; merged PR #32, CW-A01–09.
- COMPARE.03 — TRACE impact analysis, отчёт, CI-A01–14/CI-W01–02; merged PR #33; manual Windows acceptance pending.

См. [COMPARE.md](COMPARE.md).

## WORKSPACE

- WORKSPACE.01 — локальный каталог проектов/роботов/версий и интеграция Ladder, TRACE, COMPARE; merged PR #34, WE-A01–09/WE-W01–03.
- WORKSPACE.02 — инвентаризация, восстановление ссылок и provenance версий; merged PR #35, WI-A01–12/WI-W01–02.
- WORKSPACE.03 — обзор, TRACE/COMPARE/Impact в проектных отчётах; merged PR #36, WR-A01–10/WR-W01–03. Ручная приёмка .01–03 открыта.

См. [WORKSPACE.md](WORKSPACE.md).

## FINAL — завершение офлайн-инструмента

Согласованные FR-01–08: [FINAL_ACCEPTANCE.md](FINAL_ACCEPTANCE.md) (PR #37). Scope заморожен: никаких ANALYTICS/online/robot control. FINAL.01: [инженерный аудит](FINAL_ENGINEERING_AUDIT.md), стабильный выпуск NO-GO до закрытия блокеров и FR. FINAL.01-FIX: PR #39 merged, Windows CI PR #204 SUCCESS, FA-01/02 регрессии PASS. FINAL.02 завершена (16/16 FE PASS): [план и протокол](FINAL_ACCEPTANCE_RUNBOOK.md), main run #205 SUCCESS; FE-01.01–02, FE-02.01–02, FE-03.01–05, FE-04.01–02, FE-05.01–02, FE-07.01–02 и FE-08.01 PASS по сообщению владельца, FR-08 стабильного пакета открыт. FINAL.03 не требуется (дефекты не заявлены). FINAL.04: кандидат 0.18.0, единая версия, два проверяемых ZIP, отдельный Stable Release без пересборки; CI и повторная приёмка итогового main SHA открыты. FINAL.05 выпуск только по отдельному разрешению владельца.
