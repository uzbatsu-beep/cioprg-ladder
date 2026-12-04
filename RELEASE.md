# 📦 Windows Preview и публикация

## Preview

GitHub Actions → Windows Preview → успешный run нужной ветки/SHA → Artifacts → Windows-Preview-<version>-<sha>. Внешний архив Actions содержит ZIP и файл .sha256. Распакуйте ZIP в отдельный каталог.

```powershell
Get-FileHash .\cioprg-ladder-v0.15.9-windows-x64.zip -Algorithm SHA256
Get-Content .\cioprg-ladder-v0.15.9-windows-x64.zip.sha256
```

Сверить хеши; в BUILD.txt доступны версия, SHA, номер run, target и rustc. Preview не является публичным Release. Если Actions отключены на fork, включить их во вкладке Actions.

## Публикация v0.15.9 только по запросу владельца

```mermaid
flowchart TD
 A["PR кандидата"] --> B["CI + Windows Preview"]
 B --> C{"Ручная приёмка"}
 C -->|FAIL| A
 C -->|PASS| D["Слияние владельцем"]
 D --> E["CI main + проверка SHA"]
 E --> F["Run workflow: publish_release=true"]
 F --> G["Повторные тесты + SHA-256"]
 G --> H["GitHub Release v0.15.9"]
```

1. Проверить CI PR и ручную матрицу WB-QA; зафиксировать результаты.
2. Владелец сливает PR кандидата в main. Проверить CI main и SHA итогового коммита; при необходимости повторить приёмку на сборке main.
3. Actions → Windows Preview → Run workflow, ветка main. Выбрать publish_release=true и указать полный принятый SHA main в accepted_sha.
4. Workflow заново выполнит все автоматические проверки, соберёт и проверит ZIP. Публикация допускается только после успешного job windows, на main и при совпадении SHA.
5. Проверить Releases: тег v0.15.9 и два файла ZIP + SHA256. При несовпадении SHA или FAIL не публиковать.

Ручное указание publish_release и accepted_sha является подтверждением владельца о завершении приёмки; workflow не способен самостоятельно проверить ручные испытания. Автоматическая публикация при push/merge отключена.

**Регламент:** успешная приёмка и merge не являются запросом на публичный релиз. Preview формируется автоматически; publish_release запускается только по отдельному требованию владельца.

## GUI-NEXT Preview (отдельно от Legacy release)

NEXT 0.17.0-preview.1: артефакт Windows-NEXT-Preview-<version>-<sha>, содержит ZIP, SHA256 и BUILD.txt. Версия не различает все исправления; использовать точный SHA и Run ID. PR #21 прошёл CI 47320794689, merge 2581fae1b44d; использовать успешную сборку main либо подтверждённый SHA PR для SF-A01–07. Не смешивать с Windows-Preview ядра/Legacy 0.15.9. Публичный publish workflow по-прежнему относится к Legacy; для NEXT публичную публикацию отдельно согласовать после D-08. Не запускать publish в рамках аудита.
