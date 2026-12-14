# Recheck critic gate#1 (2026-12-14)

Вердикт: FAIL. Прочитаны proposal/design/tasks/specs после первой пересборки.
Все 17 tester-findings и 8 critic-findings первого раунда закрыты по тексту; ранее
заявленный blocker (модели не видны) закрыт, остальные дыры ниже.

| # | Severity | Finding | Fix |
|---|----------|---------|-----|
| 1 | blocker | exact-badge недостижим: exact_key(local stem `Qwen3-30B-A3B-Q4_K_M.gguf`) != last segment repo `Qwen3-30B-A3B-GGUF`; acceptance spec:265-269 ждёт "Скачано" | объявить repo-level badge = family-match; exact только при совпадении stem с last segment минус `.gguf`/`-GGUF`; переписать acceptance и тест |
| 2 | major | family tag с org (`Qwen/Qwen3-30B`) не нормализуется; merge после группировки теряет tags | нормализовать обе стороны (last segment, lowercase); merge до потери tags; тест "tag с org + sharded локальный файл" |
| 3 | major | повторный Download перезаписывает файл (POSIX) или падает на finalize (Windows, `fs::rename` не перезаписывает; `.part` остаётся) | exists-check + подтверждение или "уже скачано"; чистить `.part` при ошибке; acceptance |
| 4 | major | `write_basalt_config` не возвращает новый stamp; второй Save отклоняется mtime-guard | возвращать новый `ConfigStamp` (или файл) и обновлять состояние; acceptance "два Save подряд проходят" |
| 5 | major | read-only target и права файла: rename поверх 0444 успешен, tmp 0644 затирает исходные 0600 | pre-check `permissions().readonly()` -> отказ; копировать permissions исходника на tmp; тесты 0600/readonly |
| 6 | major | Models tab не обновляет путь/список после смены `models_dir` (load на mount до settings) | триггеры: settingsLoaded, смена models_dir, успешный Save; QA-шаг "сменить папку -> caption и список обновились" |
| 7 | minor | подпапки не сканируются (раскладка hf CLI `models--repo/snapshots/<sha>/...`) | рекурсивный скан с depth cap и без симлинков, либо явная подпись "только верхний уровень" |
| 8 | minor | гонка "последний ввод -> Start" в пределах debounce: Start уйдёт с новыми настройками, на экране старый display | пока preview pending — Start disabled; либо Start возвращает фактический display |
| 9 | minor | симлинк на конфиг заменяется обычным файлом | писать в canonicalize(path) цель; backup рядом с целью |
| 10 | minor | Windows two-phase: оставшийся `.old` блокирует Save; краш между rename -> файла нет, восстановления нет | уникальное `.old` имя; при чтении отсутствующего файла с `.old` — восстановить и продолжить |
| 11 | minor | нет acceptance на `#` и одинарную кавычку, хотя требование заявляет | добавить один пример или убрать ссылку |
| 12 | minor | mtime+size пропускает перезапись тем же размером в пределах тика | задокументировать как ограничение (hash опционально) |

Проверено сходится: секреты маскируются в панели, в логи не пишутся; парсер
кавычек (`""`, `a"b c"`, backslash/# обычны, unbalanced->fallback) согласован
кроме #11; preview==launch реализуемо без смены семантики спавна; дельта против
канона согласована; новых зависимостей нет; версия 0.2.4 -> 0.2.5 в трёх файлах.
