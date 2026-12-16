# cioprg-ladder

**Офлайн-просмотрщик и анализатор CIOPRG.LST для YASKAWA YRC1000.** Rust-ядро без внешних крейтов; GUI-NEXT на egui/eframe (Glow) и Legacy Win32/GDI, без WebView2.

[![Windows Preview](https://github.com/uzbatsu-beep/cioprg-ladder/actions/workflows/build.yml/badge.svg)](https://github.com/uzbatsu-beep/cioprg-ladder/actions/workflows/build.yml) [![MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

> **Кандидат стабильного выпуска 0.18.0** (GUI-NEXT, CLI и Legacy). Основной интерфейс — GUI-NEXT; Legacy Win32 остаётся дополнительной сборкой. FINAL.02: 16/16 ручных сценариев PASS по подтверждению владельца на Preview Build #205. Это не утверждение нового релизного SHA: FINAL.04 требует повторной проверки пакета и подтверждения FR-01–08, публикация только по отдельному разрешению. См. [FINAL_ACCEPTANCE.md](FINAL_ACCEPTANCE.md). Инструмент офлайн; не использовать как единственный источник для изменения реальной логики контроллера. Ограничения: [TECHNICAL_DEBT.md](TECHNICAL_DEBT.md).

## 🧩 Назначение

- Чтение резервных копий, заголовков, PART, ALARM/MESSAGE; построение Ladder из списка инструкций.
- Нативный Windows GUI: схема, мнемоники, список сетей, индекс сигналов, справочник инструкций RU/EN, поиск, имена и локальные комментарии.
- WORKSPACE в GUI-NEXT: локальные проекты, роботы и версии резервных копий, фоновая инвентаризация CIOPRG.LST, отпечатки и восстановление ссылок, переходы в Ladder/TRACE и COMPARE, проектный обзор и TXT-отчёт TRACE/Impact. См. [WORKSPACE.md](WORKSPACE.md).
- COMPARE в GUI-NEXT: сравнение двух LST, фильтры и Ladder до/после, переход к исходной сети, анализ потенциальных последствий Impact и TXT-отчёт. См. [COMPARE.md](COMPARE.md).
- TRACE в GUI-NEXT: причины и последствия сигнала, поиск направленного пути, дерево/граф/Ladder, исследование булевых условий и переходы к местам чтения и записи. См. [TRACE.md](TRACE.md).
- CLI и автономный HTML/SVG для просмотра без сервера.
- Исходный CIOPRG.LST не записывается; NEXT и CLI создают только новые экспортные файлы, как и Legacy Signals CSV после FINAL.01-FIX. При существующей цели Legacy сообщает об отказе, не перезаписывая файл. Комментарии хранятся отдельно в notes.tsv.
- Поддерживаются ASCII и UTF-8, в том числе BOM, LF/CRLF. Другие кодировки требуют отдельной проверки.

```mermaid
flowchart LR
 A["CIOPRG.LST • чтение"] --> B["Parser"]
 B --> C["Builder / дерево условий"]
 C --> D["Signal Index"]
 C --> E["Layout"]
 E --> F["GUI-NEXT — основной"]
 E --> L["Win32 — Legacy"]
 E --> G["HTML / SVG"]
 D --> F
 C --> H["CLI / Check"]
```

## 📦 Скачать Windows x64

- [Preview: GitHub Actions](https://github.com/uzbatsu-beep/cioprg-ladder/actions/workflows/build.yml) — выбрать успешный запуск, скачать основной артефакт `Windows-NEXT-Preview-<version>-<sha>`, распаковать вложенный ZIP.
- [Публичные релизы](https://github.com/uzbatsu-beep/cioprg-ladder/releases) — стабильный 0.18.0 публикуется отдельно после приёмки точного main SHA; существующие preview/Legacy теги не заменяются.
- Основной ZIP `ladder-next-0.18.0-windows-x64.zip`: `ladder-next.exe`, `ladder.exe`, документация (включая FINAL_ACCEPTANCE), синтетические примеры, BUILD.txt (`role=primary`), отдельный `.sha256`.
- Дополнительный `cioprg-ladder-v0.18.0-windows-x64.zip` из `Windows-Preview-<version>-<sha>`: `ladder-gui.exe` (Legacy) и CLI, `role=legacy`, отдельный `.sha256`. Оба пакета проверяются на одном SHA/run.
- Инструкция: [RELEASE.md](RELEASE.md).

## 🚀 Быстрый старт

```powershell
.\ladder-next.exe samples/demo.lst
.\ladder.exe check samples/demo.lst
.\ladder.exe compare samples/demo.lst samples/demo.lst
.\ladder.exe impact samples/timer.lst samples/timer.lst --depth 2 --nodes 250
.\ladder.exe selftest samples/demo.lst
.\ladder.exe build samples/demo.lst -o demo-preview.html
.\ladder.exe ascii samples/demo.lst -o demo-preview.txt
.\ladder.exe find samples/demo.lst 70025
```

CLI check: 0 — нет ошибок покрытия/анализа; 1 — ошибки анализа или неопределённый результат; 2 — ошибка выполнения/ввода. Check не проверяет полный цикл исполнения. Selftest проверяет только поддерживаемые булевы условия. Повторный экспорт CLI в существующий файл запрещён.

GUI: Ctrl+O — открыть, Ctrl+F — поиск, F5 — перечитать, F1 — библиотека, F7/F8/F9 — мнемоники/сигналы/поиск. Ctrl+M — комментарий к сети, Ctrl+Shift+M — к сигналу. GUI приёмка обязательна; возможны известные дефекты жизненного цикла окон.

## 🛠 Сборка

```powershell
rustup target add x86_64-pc-windows-msvc
cargo test --locked --target x86_64-pc-windows-msvc
cargo test --locked --release --target x86_64-pc-windows-msvc
cargo build --locked --release --target x86_64-pc-windows-msvc
```

Требуется Rust stable и MSVC Build Tools с Windows SDK. Release-профиль оптимизирован (opt-level=3, lto=false). Для NEXT: cargo test --locked --manifest-path gui-next/Cargo.toml и cargo build --locked --release --manifest-path gui-next/Cargo.toml с тем же Windows target.

## 📚 Документация

| Документ | Назначение |
|---|---|
| [ROADMAP.md](ROADMAP.md) | Этапы стабилизации и развитие |
| [YASKAWA_LADDER_EDITOR.md](YASKAWA_LADDER_EDITOR.md) | Сравнение с официальным YASKAWA Ladder Editor |
| [CIOPRG_LST_FORMAT.md](CIOPRG_LST_FORMAT.md) | Справочник по формату файла CIOPRG.LST |
| [SIGNAL_CLASSIFICATION.md](SIGNAL_CLASSIFICATION.md) | Классификация I/O-сигналов и диапазоны адресов |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Модули, данные, ограничения |
| [WORKSPACE.md](WORKSPACE.md) | Локальные проекты и каталог версий |
| [COMPARE.md](COMPARE.md) | Сравнение версий CIOPRG и инженерный анализ |
| [TRACE.md](TRACE.md) | Трассировка сигналов, границы семантики и приёмка |
| [TESTING.md](TESTING.md) | Автоматическая и ручная приёмка |
| [FINAL_ACCEPTANCE.md](FINAL_ACCEPTANCE.md) | Согласованные критерии стабильного релиза FR-01–08 |
| [FINAL_ACCEPTANCE_RUNBOOK.md](FINAL_ACCEPTANCE_RUNBOOK.md) | Протокол Preview #205 и доказательства ручной приёмки |
| [RELEASE-NOTES-0.18.0.md](RELEASE-NOTES-0.18.0.md) | Состав и ограничения стабильного кандидата |
| [FINAL_ENGINEERING_AUDIT.md](FINAL_ENGINEERING_AUDIT.md) | FINAL.01: проверенная база, дефекты и блокеры |
| [TECHNICAL_DEBT.md](TECHNICAL_DEBT.md) | Открытые дефекты и риски |
| [RELEASE.md](RELEASE.md) | Preview, публикация и проверка SHA-256 |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Правила разработки |
| [CHANGELOG.md](CHANGELOG.md) | История изменений |

## ⚖ Лицензия

MIT. Оригинальный проект: [martyrartem-ai/cioprg-ladder](https://github.com/martyrartem-ai/cioprg-ladder). Исходное уведомление об авторских правах сохранено в LICENSE. Это независимый fork; не официальный продукт YASKAWA.

## Оформление Windows GUI (Legacy)

В правой части меню: палитра Blue/Cyan/Teal/Amber/Violet/Neutral, меню «Тема» (Светлая / Тёмная / Как в Windows) и кнопка быстрого переключения ☀/☾. Тема и палитра независимы. Настройки сохраняются в `%LOCALAPPDATA%\cioprg-ladder\appearance.conf`. По умолчанию Classic Light + Blue. Оформление не означает состояние сигналов контроллера. Нативные меню, скроллбары и общие системные диалоги остаются оформленными ОС; поддерживаемый DWM меняет заголовок окна. HTML-экспорт не изменён.

## GUI-NEXT (основной интерфейс)

Отдельный пакет `gui-next/` на egui/eframe 0.38, Glow-first. `ladder-next.exe` — основной интерфейс; `ladder-gui.exe` — временный Legacy для совместимости и критических исправлений. См. [GUI-NEXT.md](GUI-NEXT.md). Функциональный объём заморожен; после стабильного выпуска — сопровождение NEXT и общего ядра.

GUI-NEXT.C: инженерные комментарии и импорт имён, поиск name:/note:, Cross Reference и история переходов, экспорт CSV/HTML/SVG. Экспорт не заменяет существующие файлы; исходный CIOPRG.LST только читается. Согласованный функциональный объём D.1–D.4 принят. Не заявляется универсальная совместимость контроллеров.

GUI-NEXT.D: локальная приёмка и инструкции `--audit` — [ACCEPTANCE-NEXT.md](ACCEPTANCE-NEXT.md). Принятая область: испытанный YRC1000 fixture; DX100/DX200 не подтверждены. Legacy остаётся до отдельного решения об удалении.

HELP.01: F1 / книга — встроенная автономная справка, статьи, диагностика и примеры. См. [HELP.md](HELP.md).

При переходе распаковывать в новый каталог, сохранять существующие workspace/appearance настройки и резервную копию `.notes.tsv`. Не редактировать один sidecar одновременно из двух процессов; Legacy не предназначен для параллельного редактирования. Публичный релиз отдельно согласуется.
