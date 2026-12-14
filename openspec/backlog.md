# Backlog

## Findings from audits

Из use-case audit 2026-12-14 (`openspec/changes/archive/2026-12-14-ux-fixes-round3/reviews/usecase-audit-2026-12-14.md`). Формат: суть, id (audit-file:line).

### Server

- get_settings падает на вкладке Server: Start навсегда disabled, error/retry видимы только в Settings. F4 (usecase-audit-server-2026-12-14.md:22, App.tsx:1011)
- Preview команды запуска нет в Server-карточке, только в Settings. F5 (usecase-audit-server-2026-12-14.md:23, App.tsx:1439-1462)
- Warning о fallback при незакрытой кавычке только в Settings, Server запускает молча. F6 (usecase-audit-server-2026-12-14.md:24, App.tsx:1448-1452)
- Нет состояния "запускается": до ответа health показывается danger "Сервер не отвечает". F7 (usecase-audit-server-2026-12-14.md:25, App.tsx:856-859)

### Models

- Empty state и ошибка рендерятся одновременно, loading-флага нет (empty state мигает). A04 (usecase-audit-models-2026-12-14.md:31, App.tsx:1124-1133)
- При сбое загрузки списка остаются данные прошлой папки: caption может быть от новой папки, список от старой. A05 (usecase-audit-models-2026-12-14.md:32, App.tsx:391-403)
- local_file добавляет `.gguf` к `Model.GGUF`: на case-sensitive диске путь не существует. A06 (usecase-audit-models-2026-12-14.md:33, lib.rs:781)
- ModelGroup.downloaded считается и сортирует, но в заголовке группы не рендерится. A07 (usecase-audit-models-2026-12-14.md:34, App.tsx:1252-1268)
- Пустой каталог (0 групп) рендерится без empty state. A08 (usecase-audit-models-2026-12-14.md:35, App.tsx:1250-1280)
- Параллельные download делят один прогресс/статус: вторая загрузка перетирает первую. A09 (usecase-audit-models-2026-12-14.md:36, App.tsx:714-743)
- Сбой get_selected_model только в console, "Выбрана" молча не появляется. A10 (usecase-audit-models-2026-12-14.md:37, App.tsx:454)
- Дубль текста ошибки: modelsDirError и localScanError с одной и той же причиной. A11 (usecase-audit-models-2026-12-14.md:38, App.tsx:1124, 1218)
- Скан файлов максимум в 3 вложенных каталогах, спека говорит "до 4". A12 (usecase-audit-models-2026-12-14.md:39, lib.rs:1139-1141)

### Settings

- flattenLeaves возвращает [] для пустого объекта/массива: `models: []` не виден. F-06 (usecase-audit-settings-2026-12-14.md:114, App.tsx:167-178)
- Двойной клик Save: configSaving вступает позже, два invoke с одним stamp. F-07 (usecase-audit-settings-2026-12-14.md:115, App.tsx:618-634)
- Whitespace-only exe/dir не trim-ится: строка из пробелов становится exe или cwd. F-08 (usecase-audit-settings-2026-12-14.md:116, lib.rs:1205-1206)
- isSecretKey ищет подстроку: `model.tokenizer` тоже маскируется. F-09 (usecase-audit-settings-2026-12-14.md:117, App.tsx:217-220)
- `.bak` на наносекундах, спека REQ-015 говорит unix_secs. F-10 (usecase-audit-settings-2026-12-14.md:118, lib.rs:1490)

### Tunnel-systems

- SSH порт без inline-ошибки: ошибка только тостом, `22.5` молча режется до `22`. TUN-06 (usecase-audit-tunnel-system-2026-12-14.md:47, App.tsx:1633-1639)
- Start при пустом remote_spec: кнопка disabled только по ssh_host, падает тостом в start_tunnel. TUN-07 (usecase-audit-tunnel-system-2026-12-14.md:48, App.tsx:1071)
- parse_ssh_config берёт только первый алиас Host, Include/Match игнорируются. TUN-08 (usecase-audit-tunnel-system-2026-12-14.md:49, lib.rs:1754-1768)
- Сообщение об обновлении обещает перезапуск, app.restart() нигде нет. SYS-01 (usecase-audit-tunnel-system-2026-12-14.md:50, lib.rs:622)
- Тост "восстановлен из бэкапа" при config-corrupted: фактически копия .bak, настройки записаны заново. SYS-02 (usecase-audit-tunnel-system-2026-12-14.md:51, App.tsx:445-448)

## Known gaps

- Shard-only HF repo выбирает крупнейший shard, а не полный файл (usecase-audit-models-2026-12-14.md A01: siblings без size, fallback-имя даёт 404).
- Монитор Basalt после успешного авто-рестарта завершается: второй crash не наблюдается.
- get_model_info не используется фронтом и кодирует `/` как `%2F`.
- Windows-ветка записи конфига (two-phase rename, `.old`) и finalize download не исполняются в CI: тесты на Linux, реальный Windows не прогонялся.
- Живой basalt-server не проверялся: все находки подтверждены кодом и юнит-тестами, не runtime-прогоном.
- Проверка схемы конфига шла по публичной доке, не по бинарю владельца.