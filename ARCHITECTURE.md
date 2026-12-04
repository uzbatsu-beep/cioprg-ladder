# 🧱 Архитектура

## Поток данных

```mermaid
flowchart TD
 L["Файл LST"] --> R["lib::load — UTF-8"]
 R --> P["parser — заголовок, PART, сообщения"]
 P --> B["builder — стек условий"]
 B --> M["model — Program, Rung, Expr, Out"]
 M --> I["signals — ссылки чтения/записи"]
 M --> G["layout — геометрия"]
 G --> S["svg / html"]
 G --> W["Win32 / GDI"]
 G --> X["GUI-NEXT / egui"]
 I --> X
 N --> X
 I --> W
 I --> Q["search"]
 M --> C["check / selftest / ascii"]
 N["names / notes"] --> W
```

| Модуль | Ответственность |
|---|---|
| lib/parser/model | Чтение, синтаксис, нормализованные исходные строки, модель |
| builder | Стек условий, независимые C/R CNT, каскад выходов и состояние Q |
| instr/signals | Справочник операндов, индекс ссылок, диапазоны |
| layout/svg/html/ascii | Представления; не изменяют исходный файл |
| search | Общий Rust-поиск CLI/GUI; HTML использует сериализованный индекс, паритет браузера отдельно |
| names/notes | Импорт имён, sidecar-комментарии |
| main/bin/gui | CLI и нативный Win32 интерфейс |
| check/selftest | Покрытие нормализованных инструкций, replay независимых условий, структурный oracle CNT/TMR |

## Инварианты STAB-01A

- Неизвестная или повреждённая инструкция: диагностировать, сбросить стек, пропустить до следующего STR/STR-NOT; исходная мнемоника остаётся в source_lines. Это эвристика восстановления, а не доказательство корректности последующей сети.
- Ошибочный результат не считается успешным Check. GUI, HTML и ASCII обозначают наличие замечаний.
- Индекс использует единый ключ для ведущих нулей; исходные метки модели остаются неизменными. Арифметика проверяется на u64, не на диапазоны конкретной модели контроллера.
- BMOV: один факт воздействия на каждый бит; первая позиция байта несёт Width::Byte. Нечётные словные диапазоны отложены.
- Export create_new: никакое существующее назначение не усекать. Не гарантируется атомарность записи нового файла при отказе диска.
- Win32 FFI и жизненный цикл остаются областью контрольной приёмки. Оптимизация Release включена в STAB-01B; успешный CI не доказывает отсутствие UB.

## Диагностика

Новые проверки имеют префикс ERROR и код PAR/SIG; часть исходных предупреждений ещё строковые. Check консервативно считает их ошибками, кроме известного предупреждения о неполном регистре BMOV. Строго типизированный диагностический контракт остаётся задачей развития.

## TRACE.01

New dependency module src/trace/{mod,builder,query}.rs: existing Program/Expr and instruction roles → graph with signal/operation/expression/state nodes → bounded directional queries/SCC. No use of Out::writes as semantic authority; no changes to parser, XREF or existing GUI. See [TRACE.md](TRACE.md) for source provenance, partial coverage, word roots and profile contract.
