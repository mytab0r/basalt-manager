# Use-case audit: Server + launch (feature-map-audit)

Дата: 2026-12-14. Ветка: feat/ux-fixes-round3 (worktree). Роль: tester.
Поверхность: вкладка Server (Basalt start/stop/status, авто-рестарт, выбранная
модель, кнопки туннеля) + строка предпросмотра запуска и обязательный набор
"запуск". Источники: `openspec/feature-map.md` (Server, Flows),
`openspec/changes/ux-fixes-round3/{proposal,design,tasks,specs}`,
`git diff main...HEAD`, `src/App.tsx`, `src-tauri/src/lib.rs`.

Реальный прогон: `cargo test --manifest-path src-tauri/Cargo.toml` ->
`test result: ok. 57 passed; 0 failed` (парсер extra-args, preview_matches_launch,
resolve_basalt_launch, validate_*). Живой `basalt-server` не запускался (вне
scope). Фронтовых тестов в репо нет: находки ниже подтверждены кодом (file:line).

## Findings

| # | Severity | Surface | Use case | Expected | Actual (file:line) | Fix |
|---|----------|---------|----------|----------|--------------------|-----|
| F1 | blocker | Server / tunnel card | Запустить туннель -> статус "Активен", кнопка "Остановить" | `get_tunnel_status` даёт `running:Ns`, бейдж "Активен", доступна остановка | `get_tunnel_status` возвращает `"running:{s}"` (`src-tauri/src/lib.rs:575`), но `parseStatus` превращает `running:` в `{status:"online"}` (`src/App.tsx:109`); потребители сравнивают `tunnelStatus.status === "running"` (`src/App.tsx:852`, `862-866`) -> всегда false -> "Не запущен", кнопка Start остаётся, Stop недостижима; повторный Start -> Err "Туннель уже запущен" (`lib.rs:410`). Предсуществовало в main, не регрессия этой ветки | Развести парсер статуса: для туннеля `running:` -> `{status:"running"}` (или сравнивать `basaltOnline`-подобное поле `online`). Один `parseStatus` на оба статуса - причина |
| F2 | major | Server / tunnel card | Правка ssh_host в Settings без Save -> Server -> Start | Что в форме, то и уходит (контракт R1 как у Basalt), либо кнопка отражает сохранённое | Включение Start читает несохранённый `tunnel.ssh_host` (`src/App.tsx:1071`), а бэкенд `start_tunnel` читает `load_config()` с диска (`lib.rs:406`, хост `415-420`) -> молчаливый коннект к старому сохранённому хосту, либо Err "Укажите SSH-хост" при пустом сохранённом | Передавать tunnel-объект с фронта как `start_basalt(config)`; или gating по сохранённым значениям + подпись "используются сохранённые настройки" |
| F3 | minor | Server / status | Изменить `basalt_url` без Save -> Start | Status опрашивает тот же URL, что Start проверил и запустил | `start_basalt` берёт URL из переданного config (`lib.rs:161-166`), а `get_basalt_status` перечитывает диск `load_config()` (`lib.rs:377-382`) -> устаревший URL -> "не отвечает"/"остановлен", хотя сервер отвечает на новом | Один источник URL: передавать эффективный URL в `get_basalt_status` или сохранять его при старте |
| F4 | minor | Server / start first-run | `get_settings` падает (битый/нечитаемый config) на вкладке Server | Видимая ошибка + повтор, не вечное "Загрузка настроек..." | `settingsLoaded=false` -> Start навсегда disabled (`src/App.tsx:1011`, label `1021`, hint `1024-1026`); retry и `settingsError` есть только во вкладке Settings (`src/App.tsx:1286-1293`), на Server невидимы | Показать `settingsError` + кнопку повтора в Server-карточке или ссылку на Settings |
| F5 | enhancement | Server / launch | Нажать Start на Server и увидеть точную команду запуска | Командная строка, которую реально выполнит Start, видна там, где Start нажимают (исходная боль #1) | Preview рендерится только в Settings (`src/App.tsx:1439-1462`); в Server-карточке команды нет (`src/App.tsx:967-1037`) | Показать `preview.display` (свернуто) в Server-карточке: тот же бэкенд, расхождения нет |
| F6 | minor | Server / launch | Незакрытая кавычка в extra-args -> Start с Server | Предупреждение о fallback видно в точке запуска (REQ-basalt-003(е)) | Баннер `preview.used_fallback` только в Settings (`src/App.tsx:1448-1452`); Server запускает молча по `split_whitespace` | Показать fallback-предупреждение в Server-карточке (общий компонент с F5) |
| F7 | enhancement | Server / status | Start только что нажатым, сервер ещё поднимается | Отдельное "запускается", не красная ошибка при нормальном старте | Пока health не ответил, статус `offline` -> danger "Сервер не отвечает" (`src/App.tsx:856-859`, `975`, `1098`); "запускается" состояния нет | Кратковременный "запускается" пока spawned и health не готов (например первые N секунд после Start) |

## Проверенные юзкейсы (29)

Состояние: PASS - совпало с ожидаемым; FAIL - см. находку.

Start (S-01): happy из настроек без Save (PASS, `App.tsx:644`+`lib.rs:155-199`);
пустой exe -> fallback `basalt-server` (PASS, `lib.rs:1205`, тест
`resolve_basalt_launch_defaults`); относительный exe + dir -> подпись про Windows
(PASS, `App.tsx:1457`); exe с пробелами -> квотинг в display, spawn без shell
(PASS); несуществующий exe -> Err "Не удалось запустить Basalt (<exe>)" (PASS,
`lib.rs:199`); пустая папка конфига -> без `cd`, "cwd наследуется" (PASS,
`App.tsx:1456`); несуществующая папка конфига -> spawn Err (PASS); пустые args ->
`[]` (PASS); args с пробелами/кавычками -> токены, `--api-key "sk-a b"` -> 2
токена (PASS, тест `parse_extra_args_quoted_spaces`); Windows-путь с `\`
сохранён (PASS); `#`/одинарная кавычка обычны (PASS); `""` -> пустой токен (PASS);
незакрытая кавычка -> fallback (PASS по логике, FAIL-presentation F6); API-key arg
(PASS); `--config` не подставляется, показан `cd` + подпись (PASS, REQ-008,
`App.tsx:1453`); preview пересчёт на каждое из 3 полей + sequence guard (PASS,
`App.tsx:497-517`); Start disabled пока preview pending (PASS, `App.tsx:1011`);
повторный Start при running -> disabled + backend guard (PASS, `lib.rs:183`).

Stop (S-02): running -> stop + `manually_stopped`, авто-рестарт не срабатывает
(PASS, `lib.rs:309-322`, `236-243`); external -> disabled + hint (PASS,
`App.tsx:995-1036`); offline (spawned, не отвечает) -> stop доступен (PASS);
stop при уже остановленном -> Err-тост (PASS-presentation).

Status (S-03): online/offline/external/stopped маппинг Basalt (PASS,
`lib.rs:387-401`, `App.tsx:105-111`); ошибка poll -> console-only (учтено, обычно
недостижимо). URL-источник расходится со Start (F3).

Selected model (S-05): пусто -> блок скрыт (PASS, `App.tsx:982`); показана +
подсказка про `--model` (PASS, `App.tsx:984-988`, footer `1101-1106`).

Tunnel card: start happy (FAIL F1); пустой ssh_host -> disabled + hint (PASS,
`App.tsx:1071`, `1084-1088`); stop активного через UI (FAIL F1, недостижим);
повторный start (FAIL F1 следствие); enablement по несохранённой форме, бэкенд по
диску (FAIL F2). Keepalive - только в Settings, в Server не отображается (нет
строки - не находка, но и не входит в Server-карточку).

Первый запуск (Flow 1/2): Start disabled до загрузки настроек (PASS); при ошибке
загрузки - тупик на Server (F4); авто-рестарт повторяет захваченные exe/args/dir
(PASS, `lib.rs:270-276`).

## Map delta (openspec/feature-map.md)

- S-01: точка входа устарела -> `App.tsx:640-652` (handler), `1009-1023`
  (кнопка). Start больше НЕ читает config с диска: передаётся объект настроек
  (`lib.rs:153-155`), Start и preview используют `launch_config`. Лимит про
  `split_whitespace` и сломанные кавычки СНЯТ: свой парсер, кавычки/`#`/`\`
  поддерживаются (`lib.rs:1218-1251`, REQ-003). Описание "--config не
  передаётся" - уже так. Добавить: "Start disabled, пока preview pending".
- S-03: точка входа `App.tsx:354-365`; добавить лимит "URL health-check для poll
  берётся с диска, а Start - из переданных настроек (расхождение при несохранённом
  `basalt_url`)" (F3).
- S-05: строки сдвинуты -> `App.tsx:982-990`, footer `1101-1106`.
- S-06 (footer): строки `App.tsx:1096-1107`.
- Новая фича S-07 "Предпросмотр команды запуска" (REQ-basalt-008): вход
  `App.tsx:497-517` (effect) + `1439-1462` (render); источник - бэкенд
  `preview_basalt_launch`/`launch_config`; состояния: pending "вычисляется",
  error `role=alert`, `used_fallback` предупреждение. Живёт только в Settings.
- Новая фича S-08 "Обзор исполняемого файла" (REQ-basalt-009): кнопка у
  `basalt_path` `App.tsx:1316-1333`; фильтр `exe` по `navigator.userAgent`.
- T-09 "Статус туннеля": карта утверждает "видно, активен ли туннель" - ФАКТИЧЕСКИ
  не работает (F1, `App.tsx:109`+`852`). Внести как известный дефект до фикса.
- Flows: Flow 2 шаг 3 "Сохранить настройки" больше не обязателен для Start
  (старт из несохранённого), а шаг 6 "старт читает диск" неверен - править после
  F2/F3. Flow 6 (туннель) фактически не показывает активный статус (F1).

## Итог

Проверено 29 юзкейсов. Находки: F1 blocker (tunnel status), F2 major
(tunnel start: форма vs диск), F3/F4/F6 minor, F5/F7 enhancement.
`cargo test`: 57/57 PASS. Код не менялся (только этот отчёт).
