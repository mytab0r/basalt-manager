# Design: round7-runtime-parity

## 1. Failed launch vs lost connection (tunnel supervisor)

`TUNNEL_HEALTHY_SESSION` (60 с) уже был порогом «здоровой» сессии для счётчика
failures. Теперь он же решает, был ли это обрыв соединения вообще:

- сессия < порога: attempts/streak инкрементируются как раньше; лог
  «потеряно» пропускается, но рестарт (backoff, max_attempts) происходит, и
  stderr tail пишется в `last_error` как причина падения. Причина: ssh с
  `ExitOnForwardFailure=yes` на занятый remote-порт падает за <1 с; раньше
  каждый цикл давал «потеряно» + «восстановлен» + ошибку, то есть именно тот
  flapping со скриншота.
- сессия >= порога: как раньше (один «потеряно», tail -> last_error, рестарт).
- «восстановлен (PID N)»: только после хотя бы одного «потеряно» в этой
  сессии (флаг lost_seen); рестарт неустоявшейся первой сессии не логируется.
- Ошибка чистится бэкендом на первой стабилизировавшейся сессии
  (`guard.last_error = None` в ветке stable, уже было) - UI не кэширует.

Trade-off: обрыв в первые 60 с после старта виден только по attempt-счётчику и
stderr-строкам ssh в ящике логов, не как «потеряно». Это честнее: соединение
не «потерялось», оно не установилось.

## 2. Stop during Basalt crash loop

`deriveServerUi.canStop` был `spawned && !external`. Для app-spawned процесса
`external` всегда false, так что это `spawned`; для процесса, который уже упал
и не успел перезапуститься, `spawned` (=`active`) остаётся true всю
backoff-окно, но на границе окно `active=false` до следующего тика. Кнопка
не должна требовать health: `canStop = info.spawned`. Останов работает:
`stop_basalt` гасит child и `manually_stopped=true`, backoff-цикл выходит.

## 3. Timestamps

Одно поле `timestamp` в `LogBuffer::push` (единое место создания строк).
Агрегация повторов трогает только `seq`/`count`, время первой строки сохраняется.
Формат `[HH:MM:SS]` через `toLocaleTimeString` в `formatLogLine` - одна
функция для drawer и «Копировать».

## 4. Preview and config editor

Preview-эффект зависел от пяти отдельных полей; зависимость от объекта
`settings` целиком покрывает любое поле формы (и future поля) без списка.
Дебаунс 250 мс уже есть.

Редактор конфига: `schemaFields(configValue)` уже строит поля из вендоренной
схемы (все ключи), а не из файла; показывались только присутствующие в файле.
Флаг `configShowAll` теперь true по умолчанию: «редактор = документация».
Новые ключи добавляются в `RU_HINTS` по мере надобности (hint = описание схемы).

## 5. Tooltip flicker

Тултип в portals под курсором перехватывал enter/leave триггера.
`pointer-events-none` на тултипе - стандартное решение (Radix делает так же).

## 6. Not doing (out of scope)

- External tunnel detection/adopt, remote port probe: требует решений о
  том, что считать «нашим» туннелем (порт на VPS, чужой процесс); отдельный раунд.
- Capability checkboxes / computed max-context: нужен источник данных о
.support-флагах модели (safetensors/config модели), отдельный раунд.
- Логи внешнего процесса: физически только через его stdout/stderr, которые
  принадлежат скрипту; в приложении - честная подсказка (уже есть).
