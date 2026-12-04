# cioprg-ladder

**Офлайн-просмотрщик и анализатор CIOPRG.LST для YASKAWA YRC1000.** Rust-ядро без внешних крейтов; GUI-NEXT на egui/eframe (Glow) и Legacy Win32/GDI, без WebView2.

[![Windows Preview](https://github.com/uzbatsu-beep/cioprg-ladder/actions/workflows/build.yml/badge.svg)](https://github.com/uzbatsu-beep/cioprg-ladder/actions/workflows/build.yml) [![MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

> ⚠️ Текущий NEXT-кандидат 0.17.0-preview.1, ядро/Legacy 0.15.9; PR #21 merged, D.3–D.5 не завершены. Не использовать как единственный источник для изменения логики реального контроллера. Неполный разбор явно помечается. Известные ограничения Win32 и семантики приведены в [TECHNICAL_DEBT.md](TECHNICAL_DEBT.md).

## 🧩 Назначение

- Чтение резервных копий, заголовков, PART, ALARM/MESSAGE; построение Ladder из списка инструкций.
- Нативный Windows GUI: схема, мнемоники, список сетей, индекс сигналов, справочник инструкций RU/EN, поиск, имена и локальные комментарии.
- CLI и автономный HTML/SVG для просмотра без сервера.
- Исходный CIOPRG.LST не записывается; экспорт создаёт только новые файлы. Комментарии хранятся отдельно в notes.tsv.
- Поддерживаются ASCII и UTF-8, в том числе BOM, LF/CRLF. Другие кодировки требуют отдельной проверки.

```mermaid
flowchart LR
 A["CIOPRG.LST • чтение"] --> B["Parser"]
 B --> C["Builder / дерево условий"]
 C --> D["Signal Index"]
 C --> E["Layout"]
 E --> F["Win32 GUI"]
 E --> G["HTML / SVG"]
 D --> F
 C --> H["CLI / Check"]
```

## 📦 Скачать Windows x64

- [Preview: GitHub Actions](https://github.com/uzbatsu-beep/cioprg-ladder/actions/workflows/build.yml) — выбрать успешный запуск, скачать артефакт Windows-Preview, распаковать вложенный ZIP.
- [Публичные релизы](https://github.com/uzbatsu-beep/cioprg-ladder/releases) — только после приёмки.
- ZIP содержит ladder.exe, ladder-gui.exe, документацию, синтетические примеры, BUILD.txt. Рядом публикуется SHA-256.
- Инструкция: [RELEASE.md](RELEASE.md).

## 🚀 Быстрый старт

```powershell
.\ladder-gui.exe samples/demo.lst
.\ladder.exe check samples/demo.lst
.\ladder.exe selftest samples/demo.lst
.\ladder.exe build samples/demo.lst -o demo-preview.html
.\ladder.exe ascii samples/demo.lst -o demo-preview.txt
.\ladder.exe find samples/demo.lst 70025
```

CLI check: 0 — нет ошибок покрытия/анализа; 1 — ошибки анализа или неопределённый результат; 2 — ошибка выполнения/ввода. Check не проверяет полный цикл исполнения. Selftest проверяет только поддерживаемые булевы условия. Повторный экспорт в существующий файл запрещён.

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
| [ARCHITECTURE.md](ARCHITECTURE.md) | Модули, данные, ограничения |
| [TESTING.md](TESTING.md) | Автоматическая и ручная приёмка |
| [TECHNICAL_DEBT.md](TECHNICAL_DEBT.md) | Открытые дефекты и риски |
| [RELEASE.md](RELEASE.md) | Preview, публикация и проверка SHA-256 |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Правила разработки |
| [CHANGELOG.md](CHANGELOG.md) | История изменений |

## ⚖ Лицензия

MIT. Оригинальный проект: [martyrartem-ai/cioprg-ladder](https://github.com/martyrartem-ai/cioprg-ladder). Исходное уведомление об авторских правах сохранено в LICENSE. Это независимый fork; не официальный продукт YASKAWA.

## Оформление Windows GUI

В правой части меню: палитра Blue/Cyan/Teal/Amber/Violet/Neutral, меню «Тема» (Светлая / Тёмная / Как в Windows) и кнопка быстрого переключения ☀/☾. Тема и палитра независимы. Настройки сохраняются в `%LOCALAPPDATA%\cioprg-ladder\appearance.conf`. По умолчанию Classic Light + Blue. Оформление не означает состояние сигналов контроллера. Нативные меню, скроллбары и общие системные диалоги остаются оформленными ОС; поддерживаемый DWM меняет заголовок окна. HTML-экспорт не изменён.

## GUI-NEXT (экспериментальная сборка)

Отдельный пакет `gui-next/` на egui/eframe 0.38, Glow-first. `ladder-next.exe` — новый интерфейс для поэтапной приёмки; `ladder-gui.exe` остаётся штатным просмотрщиком. См. [GUI-NEXT.md](GUI-NEXT.md). Не считать экспериментальный GUI функционально эквивалентным Win32 до GUI-NEXT.D.

GUI-NEXT.C: инженерные комментарии и импорт имён, поиск name:/note:, Cross Reference и история переходов, экспорт CSV/HTML/SVG. Экспорт не заменяет существующие файлы; исходный CIOPRG.LST только читается. Ручная приёмка и полный паритет в D.

GUI-NEXT.D: локальная приёмка и инструкции `--audit` — [ACCEPTANCE-NEXT.md](ACCEPTANCE-NEXT.md). Кандидат RC не означает подтверждённый паритет. Legacy остаётся до D-08.

HELP.01: F1 / книга — встроенная автономная справка, статьи, диагностика и примеры. См. [HELP.md](HELP.md).
