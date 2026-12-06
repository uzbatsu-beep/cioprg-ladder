undefined
## FINAL.04

Windows Debug/Release, NEXT и QA-02 сохраняются. Дополнительно verify primary/Legacy ZIP, пакетный CLI smoke, release-package: `python3 -m unittest discover -s scripts -p 'test_verify_release.py' -v`, проверка обоих фактических ZIP по SHA256/BUILD.txt/составу/CRC. Негативные тесты: подмена ZIP или хеша владельца, некорректный manifest, пропущенная документация, лишняя/дублированная запись, неверные поля BUILD.txt. Stable Release запускается только после отдельного разрешения; не тестировать реальной публикацией. Повторная приёмка нового main SHA обязательна, Preview #205 не переносится автоматически.
