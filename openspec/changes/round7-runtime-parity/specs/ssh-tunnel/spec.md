# Spec delta: ssh-tunnel / round7-runtime-parity

База: канон openspec/specs/ssh-tunnel/spec.md (REQ-tunnel-001..010).
MODIFIED: REQ-tunnel-009. ADDED: REQ-tunnel-011.

## MODIFIED requirements

- REQ-tunnel-009 (detailed tunnel status): `last_error` пишется только для
  сессии, прожитой >= TUNNEL_HEALTHY_SESSION (60 с), либо для терминального
  «попытки исчерпаны». Падение короче порога — неудачный запуск: счётчик
  attempts растёт, backoff работает, лог «Туннель: соединение потеряно» не
  делается, а stderr tail пишется в last_error как причина падения. Первая
  удачная сессия не логируется как «восстановлен»; «Туннель восстановлен
  (PID N)» — только после «потеряно» в этой сессии. Первая стабилизировавшаяся сессия, потом обрыв:
  ровно одно «потеряно» и one last_error из stderr tail.

## ADDED requirements

- REQ-tunnel-011 (UI error clears on recovery): карточка туннеля показывает
  `last_error` только пока состояние не `running`; после первой стабильной
  сессии бэкенд сам сбрасывает last_error (REQ-tunnel-009), UI не кэширует
  его отдельно. Shortcut: без таймера на фронте; upgrade: явное событие
  "tunnel-error-cleared", если понадобится показывать «ошибка была, устранена».
