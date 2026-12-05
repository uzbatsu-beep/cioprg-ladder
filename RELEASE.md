# 📦 Windows Preview и публикация

## Preview

GitHub Actions → Windows Preview → успешный run нужной ветки/SHA → Artifacts → основной `Windows-NEXT-Preview-<version>-<sha>`; дополнительный `Windows-Preview-<version>-<sha>` — Legacy. Внешний архив Actions содержит ZIP и файл .sha256. Распакуйте ZIP в отдельный каталог.

```powershell
Get-FileHash .\ladder-next-0.17.0-preview.1-windows-x64.zip -Algorithm SHA256
Get-Content .\ladder-next-0.17.0-preview.1-windows-x64.zip.sha256
```

Сверить хеши; в BUILD.txt доступны версия, SHA, номер run, target и rustc. Preview не является публичным Release. Если Actions отключены на fork, включить их во вкладке Actions.

## Исторический механизм публикации Legacy v0.15.9 (только по запросу владельца)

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

## Cutover / CO-01–07

Основной пакет NEXT 0.17.0-preview.1 включает ladder-next.exe и ladder.exe, BUILD.txt с role=primary, core_version, target, SHA, run и rustc. Дополнительный Legacy ZIP сохраняет существующее имя/состав, role=legacy и прежний механизм публикации. Проверка первичного ZIP: SHA256, состав, BUILD.txt, запуск упакованного CLI check и NEXT --audit на demo.lst; только после PASS загрузка артефакта. Версии и имена бинарников не меняются, идентифицировать по SHA и run.

Приёмка SF/SP: Build 47344841308; CI main после QA-02: 47356220153. При cutover меняется упаковка, не исполняемый функционал. Публичная публикация NEXT выполняется отдельным явным запуском publish_next_release; существующий ручной Legacy publish не запускать без отдельного разрешения. Не путать Preview и Release.

## Публичный NEXT pre-release 0.17.0-preview.1

1. После принятия release PR и ручной приёмки TRACE (см. TRACE.md) проверить SUCCESS CI на main и полный SHA текущего main. Не считать автоматическое тестирование подтверждением ручной приёмки.
2. Actions → Windows Preview → Run workflow, ветка main. Включить **publish_next_release**, оставить **publish_release=false** (Legacy), указать полный принятый SHA в accepted_sha. При обоих флагах true публикация не выполняется.
3. Повторяются оба Windows jobs, QA-02, проверка основного ZIP. publish-next запускается только после их успеха. Скачивается именно основной артефакт этого run; повторно проверяются SHA256, BUILD.txt, состав и точный main. Существующий тег не заменяется.
4. В Releases проверить публичный pre-release `0.17.0-preview.1`, основной ZIP и .sha256, привязку тега к принятому SHA. Legacy ZIP остаётся дополнительным Actions artifact. Публикация не выставляет Latest и не утверждает стабильность всех контроллеров.

Никакой публикации при обычном push/PR. Не запускать старый флаг publish_release для NEXT.
