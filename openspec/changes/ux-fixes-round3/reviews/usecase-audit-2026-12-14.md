# Use-case audit: ux-fixes-round3 (2026-12-14)

Прогон feature-map-audit по ветке `feat/ux-fixes-round3`. Четыре поверхности,
225 юзкейсов, evidence по коду и тестам ветки. Детали по поверхностям:

- [Server](usecase-audit-server-2026-12-14.md) (29 юзкейсов)
- [Models](usecase-audit-models-2026-12-14.md) (49)
- [Settings](usecase-audit-settings-2026-12-14.md) (75)
- [Tunnel + системные](usecase-audit-tunnel-system-2026-12-14.md) (72)

## Blockers (чинятся в этом change)

| # | Surface | Проблема |
|---|---------|----------|
| TUN-01 / F1 | tunnel | статус туннеля `running:` vs `online` в parseStatus: Start вечен, Stop недостижим |
| SYS-03 | server | child забирается из state монитором: Stop/статус/guard двойного старта/tray quit не работают |
| A01 | models | HF API без `?blobs=true` не отдаёт size: gguf-файл не находится, fallback-имя даёт 404, загрузка не работает |
| F-01 | settings | панель конфига не читает файл, если папку задали в этой же сессии |
| F-02 | settings | Save панели пишет в старый target, поле показывает новый путь |
| F-03 | settings | Save настроек откатывает свежий selected_model (нарушен REQ-basalt-005 merge) |
| F-04 | settings | поля без программных имён (a11y P0) |

## Majors (чинятся в этом change)

| # | Surface | Проблема |
|---|---------|----------|
| A02 | models | family_key срезает размер модели (`qwen3-30b-a3b` -> `qwen3`), ложные бейджи и слипшиеся группы |
| A03/F-05 | models/settings | models_dir перезагружает список на каждый символ, применяет несохранённый путь |
| TUN-02 | tunnel | супервизор выходит после первого успешного relaunch, 10 попыток и tunnel-restart-failed недостижимы |
| TUN-03 | tunnel | статус без try_wait: мёртвый child показывается running |
| TUN-04 | tunnel | Start в backoff создаёт второй супервизор и второй ssh |
| TUN-05/F2/FLOW-01 | server/tunnel | Start из формы, poll/start_tunnel с диска: несохранённые значения дают старый хост и ложный статус |

## Minors/enhancements -> openspec/backlog.md

Server: F4 (get_settings error без retry), F6 (warn о кавычках только в Settings), F5 (preview нет на Server), F7 (нет состояния "запускается").
Models: A04 (empty+error одновременно, нет loading), A05 (данные прошлой папки при сбое), A06 (local_file добавляет .gguf к .GGUF), A07 (ModelGroup.downloaded не рендерится), A08 (пустой каталог без empty state), A09 (параллельные download делят прогресс), A10 (get_selected_model console-only), A11 (дубль текста ошибки), A12 (глубина скана 3 vs "до 4" в спеке).
Settings: F-06 (пустые объект/массив исчезают), F-07 (двойной Save с одним stamp), F-08 (whitespace-only exe/dir не trim), F-09 (isSecretKey по подстроке), F-10 (.bak на наносекундах vs unix_secs в спеке).
Tunnel/системные: TUN-06 (порт без inline-ошибки, 22.5 -> 22 молча), TUN-07 (Start при пустом remote_spec), TUN-08 (ssh config: только первый алиас, нет Include/Match), SYS-01 (сообщение об обновлении обещает перезапуск, app.restart() нет), SYS-02 (тост "восстановлен из бэкапа", фактически копия).

## Map delta

Обновить `openspec/feature-map.md`: новые ST-07 preview, ST-08 exe-picker, ST-09 папка моделей, ST-10 панель конфига, ST-11 парсер args; обновить M-01/M-03/M-05, ST-02/ST-04/ST-06, S-01/S-03/S-05/S-06, T-01/T-04/T-07/T-09/T-10, A-01, SYS-01/SYS-02, Flows 2/3/5/6 + новые Flow 9 (preview -> Start) и Flow 10 (правка basalt_config.json).
