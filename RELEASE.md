# Windows x64 — подготовка и публикация 0.18.0

## Кандидат (FINAL.04)

Версия NEXT, CLI/ядра и Legacy — **0.18.0**, предлагаемый новый тег `0.18.0`. Старые теги 0.17.0, 0.17.0-preview.1 и v0.15.9 не перемещаются и не переиздаются. Никакой публикации при PR/push. Исторические флаги publish_release/publish_next_release выключены из Windows Preview; использовать только отдельный Stable Release после разрешения владельца.

Windows Preview (build.yml) выполняет полный Debug/Release core и NEXT tests, QA-02, сборку, проверку и загрузку обоих ZIP. Job release-package на Ubuntu только проверяет оба уже собранных Windows ZIP (стандартная библиотека Python), включает регрессии проверяющего скрипта. Не меняет Windows-first область поддержки.

Скачать артефакты одного успешного **push main** run:
- `Windows-NEXT-Preview-0.18.0-<full-sha>`: основной `ladder-next-0.18.0-windows-x64.zip` + `.sha256`.
- `Windows-Preview-0.18.0-<full-sha>`: дополнительный `cioprg-ladder-v0.18.0-windows-x64.zip` + `.sha256`.

Внешние Actions-архивы раскрыть в разные папки; сравнивать именно **внутренние ZIP**, не digest внешнего артефакта. Оба содержат BUILD.txt с version=0.18.0, core_version=0.18.0, role, target, sha, run, rustc. Проверка, например из папки с основным внутренним ZIP:

```powershell
$zip = ".\ladder-next-0.18.0-windows-x64.zip"
$expected = ((Get-Content -LiteralPath "$zip.sha256" -Raw).Trim() -split '\s+')[0]
if ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ine $expected) { throw "SHA256 mismatch" }
Expand-Archive -LiteralPath $zip -DestinationPath .\Ladder-0.18.0
Get-Content .\Ladder-0.18.0\BUILD.txt
```

Повторить для дополнительного ZIP в другой папке. В основном пакете ladder-next.exe + ladder.exe, в дополнительном ladder-gui.exe + ladder.exe; оба содержат согласованную документацию, критерии и исторические свидетельства FINAL, LICENSE, синтетические LST. Не копировать реальные производственные файлы, sidecars или локальные отчёты в ZIP. На чистой Windows x64 запуск не требует Rust, Build Tools или WebView2; возможна зависимость от системных драйверов/OpenGL, см. ограничения.

## Подтверждение релизного кандидата

FINAL.02: 16/16 FE PASS по сообщению владельца на Build #205 (0.17.0-preview.1). Это доказательство на другом SHA, не автоматический PASS для 0.18.0. Сравнить изменения между Build #205 и релизным main, повторить затронутые сценарии и автоматические проверки; владелец подтверждает FR-01–08 на конкретном SHA/run, включая чистую Windows и оба ZIP. См. [FINAL_ACCEPTANCE.md](FINAL_ACCEPTANCE.md) и [FINAL_ACCEPTANCE_RUNBOOK.md](FINAL_ACCEPTANCE_RUNBOOK.md).

## FINAL.05 — отдельная публикация (не выполняется на FINAL.04)

После слияния релизного PR и успешного push main run, подтверждения владельцем FR-01–08, версии и отдельного явного разрешения публикации:

1. Не изменять main после приёмки. Зафиксировать полный SHA, ID run, SHA-256 каждого **внутреннего** ZIP, Windows build и решение ACCEPTED в протоколе (например комментарий к релизному PR, не меняющий принятый SHA).
2. Actions → **Stable Release** → Run workflow → main. Ввести `accepted_sha`, `accepted_run_id`, `primary_sha256`, `legacy_sha256`, `confirmation` = `RELEASE 0.18.0 FR-01-08 PASS`.
3. Workflow допускает только точный текущий main, полный SHA, успешный push main Windows Preview run того же SHA, SUCCESS всех трёх jobs и отсутствие тегов 0.18.0/v0.18.0. Скачивает артефакты именно этого run, без пересборки. Проверяет SHA-256 владельца, sidecar, BUILD.txt, состав и CRC. Ручные FR проверяет владелец, workflow не может доказать их сам.
4. После повторной проверки main и тегов создаётся новый lightweight tag на принятом SHA и стабильный Release 0.18.0 как Latest с двумя ZIP и двумя .sha256. Существующие теги/релизы не заменяются. При частичном сбое после создания тега остановиться; не перемещать/удалять тег и не обходить защиту автоматически, согласовать восстановление отдельно.
5. Проверить публичный Release, тег, SHA, четыре assets и контрольные суммы; подтвердить переход к сопровождению. Публикация не заменяет инженерную сверку исходной логики.

Если принятые артефакты истекли или main изменился — не публиковать, выбрать новый успешный main push run и повторить требуемую приёмку. Исторический preview 0.17.0-preview.1 остаётся отдельным выпуском.
