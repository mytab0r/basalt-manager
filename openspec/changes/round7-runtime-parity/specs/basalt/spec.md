# Spec delta: basalt / round7-runtime-parity

База: канон openspec/specs/basalt/spec.md (REQ-basalt-001..024).
MODIFIED: REQ-basalt-020, REQ-basalt-019. ADDED: REQ-basalt-027.

## MODIFIED requirements

- REQ-basalt-020: `LogLine` дополняется полем `timestamp: u64` (unix ms,
  `SystemTime::now()` в момент `LogBuffer::push`; агрегация повторов не
  обновляет timestamp строки). UI рендерит и «Копировать» со строками
  `[HH:MM:SS] [source/stream] text` (локаль машины), порядок = seq.

- REQ-basalt-019 (запуск вместо start-basalt.ps1): Stop доступен для
  app-spawned процесса в любом состоянии, включая crash-loop
  (`spawned && !health_ok`); при внешнем процессе (health OK, не spawn)
  Stop по-прежнему недоступен. Crash-loop останавливается Stop-ом без
  ожидания (backoff-цикл проверяет active/manually_stopped).

## ADDED requirements

- REQ-basalt-027 (предпросмотр и редактор конфига): предпросмотр аргументов
  (`preview_basalt_launch`) пересчитывается на каждое изменение любого поля
  формы настроек после загрузки (не только пяти launch-полей); редактор
  «Конфиг Basalt» по умолчанию показывает все ключи схемы (включая
  отсутствующие в файле) с типизированными контролами и описанием; поиск
  фильтрует по ключу/лейблу/подсказке; «Скрыть пустые» скрывает недостающие.
