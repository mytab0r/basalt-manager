# Spec delta: ui (новая capability)

## Requirements

- REQ-ui-001: кнопка «Логи» в нижней статус-строке на всех вкладках;
  drawer-dialog (focus trap, Escape/закрытие возвращают фокус на кнопку,
  aria-expanded/aria-controls). Polling get_logs всегда активен; ошибка poll
  -> logsError в drawer с Повторить, без console.error. Merge Map по id,
  key=id, сортировка/trim 2000 по seq, курсор max(seq) не сбрасывается
  clear. Состояния loading, empty (нет логов / внешний Basalt), error.
  Автоскролл только у низа. Строка `[source/stream] text` + ` (повтор x N)`;
  copy копирует видимые строки в том же формате.

- REQ-ui-002: 5 под-вкладок Settings с mapping в settingsGroups.ts; dirty по
  группе и общий; маркер "изменено"; ошибка на вкладке; при Save с
  клиентскими ошибками переход в первую группу и фокус в первое поле,
  aria-invalid/aria-describedby. Уникальные id subtab/subpanel, aria-связи,
  roving tabindex, стрелки/Home/End, flex-wrap на 280px без обрезки и
  overflow; draft сохраняется.

- REQ-ui-003: feedback-цвета UI: @theme inline `--color-error/warning/
  success/info` = var(--color-feedback-*-text); badge/icon используют свои
  токены. Dark overrides feedback text/bg/border; border.strong essential
  (--color-strong в @theme), border.default декоративный; dark tertiary
  #8b8b94 >=4.5; light tertiary остаётся advisory (честно). Плотность:
  build_tokens эмитит spacing.semantic и dark `--shadow-sm/md/lg...: none`
  в том же namespace; sizing md 32/sm 28; @utility классы h-control-md,
  h-control-sm, w-control-md, p-card, p-card-lg, p-card-sm, gap-card,
  gap-section, px-page, px-page-lg, rounded-card (border-strong — цветовая
  утилита от --color-strong в @theme inline); компоненты заменены
  (button.tsx, input.tsx, card.tsx, App.tsx); тени только
  shadow-[var(--shadow-*)]. validate_contrast.py PAIRS расширены (feedback
  text на bg и page, border.strong на page/card; DARK_PAIRS tertiary),
  `python3 scripts/validate_contrast.py` проходит, вывод приложен.
  `node scripts/build_tokens.mjs --out src/tokens.css` + `git diff
  --exit-code src/tokens.css` чистый.

- REQ-ui-004: статус-строка внизу вне scrollable области (Basalt, туннель с
  "Подключение...", модель, Логи). Туннель: optimistic tunnelStarting,
  Stop доступен; cancel без error-тоста. Тосты showEvent key/count (xN),
  таймер продлевается; tunnel-restarting одно событие без xN. Health: не
  пишет в backend-лог и не пишет console.error; переход online->offline ->
  один тост key health-offline + бейдж; повтор offline без тоста; online
  сбрасывает.

- REQ-ui-005 (подробный статус и live-логи): Server-карточка и нижняя
  статус-строка показывают Basalt (онлайн/внешний/не отвечает/остановлен,
  PID, uptime, модель, URL, last_error) и туннель (Подключение.../Запущен
  PID и uptime/Перезапуск через N с, попытка X/Ошибка last_error/Остановлен)
  из get_server_info и get_tunnel_state. Poll 1 с, пока туннель starting или
  restarting либо сервер переходный/занят, иначе 3 с; логи poll 1 с всегда.
  Источник строк отображается Basalt/SSH/Приложение (и в copy). Пустое
  состояние внешнего Basalt поясняет недоступность stdout/stderr. Логи live
  на всех вкладках; toast не спамит, постоянный статус restarting с таймером
  берётся из get_tunnel_state.

## Acceptance examples
- Given 20 перезапусков туннеля. Then одно событие/тост без xN, ssh-строки
  в логе с count>1.
- Given клик Start и сразу Stop в первые 2 с. Then UI показывает
  Подключение... и Stop, отмена без error-тоста, статус stopped.
- Given health переход online->offline 5 тиков. Then один тост, лог не
  растёт.
- Given `python3 scripts/validate_contrast.py`. Then PASS включая dark
  feedback/tertiary/border.strong; вывод в отчёте.
- Given туннель в backoff 10 с. Then карточка/строка: "Перезапуск через N с
  (попытка X)", таймер убывает с poll 1 с; один toast, без x20.
- Given ssh упал и восстановился. Then open drawer: старые и новые строки
  SSH + app-строки "соединение потеряно"/"восстановлен (PID N)" видны live
  без переключения вкладки.
- Given Windows Start Basalt и туннеля. Then окно консоли не появляется.
