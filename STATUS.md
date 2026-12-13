# Basalt Manager

Tauri v2 desktop приложение для управления Basalt сервером с системным треем и автоматическим перезапуском.

## Что реализовано

✅ **Backend (Rust)** — [src-tauri/src/lib.rs](src-tauri/src/lib.rs)
- Tauri v2 + системный трей с цветными иконками статусов
- Process management: запуск/остановка Basalt и 9Router туннеля
- Отличие manual stop от crash (`manually_stopped` флаг)
- Авто-перезапуск при падении с exponential backoff (1s → 2s → ... → 60s, до 10 попыток)
- Смена иконки трея по статусу: `tray-running.ico` / `tray-stopped.ico` / `tray-restarting.ico`
- Hide-to-tray: закрытие окна скрывает его, а не завершает приложение
- Events во frontend: `basalt-crashed`, `basalt-restarted`, `basalt-restart-failed`

✅ **Frontend (React + TypeScript)**
- Tailwind CSS v4 + UI компоненты (Button, Card, Badge, Separator) в стиле shadcn/ui
- Карточки статусов Basalt и туннеля с uptime
- Polling статуса каждые 2с + слушатель crash-событий
- `npm run build` — собирается без ошибок ✅

✅ **Иконки трея** — сгенерированы PIL: зелёная/красная/жёлтая точка, multi-size .ico

## Команды Backend

- `start_basalt()` / `stop_basalt()` / `get_basalt_status()`
- `start_tunnel()` / `stop_tunnel()` / `get_tunnel_status()`

## ⚠️ Блокер сборки Rust

На этой машине **невозможно собрать Rust-часть** — отсутствуют системные тулчейны:

1. **MSVC**: нет Visual Studio Build Tools (нет `link.exe` от MSVC).
   На PATH вместо него — GNU coreutils `link`, rustc падает с "extra operand".
2. **GNU**: тулчейн `stable-x86_64-pc-windows-gnu` установлен неполно —
   нет `crtend.o` и `liblto_plugin.dll`; gcc-линковка падает.
3. **winget**: сеть недоступна (`InternetOpenUrl() failed 0x80072eff`) —
   автоматическая установка VS Build Tools не прошла.

### Решение (на машине с доступом в интернет)

```powershell
winget install --id Microsoft.VisualStudio.2022.BuildTools -h "--add Microsoft.VisualStudio.Workload.VCTools --includeRecommended" --accept-package-agreements --accept-source-agreements
```

Затем перезапустить терминал и:

```powershell
cd src-tauri; cargo check
```

Или альтернативно — полный MinGW-w64 (например, MSYS2) и `rustup override set stable-x86_64-pc-windows-gnu`.

## Development

```bash
npm install          # выполнено, работает
npm run build        # frontend собирается
npm run tauri dev    # требует рабочий Rust-тулчейн (см. выше)
```

## TODO

- [ ] Реальная команда запуска Basalt вместо плейсхолдера `Command::new("basalt-server")` — нужен путь к бинарю/сервису
- [ ] Реальная команда туннеля 9Router (сейчас `echo` плейсхолдер)
- [ ] System notifications при падении
- [ ] Конфигурация (путь к Basalt, команда туннеля) через файл/настройки UI
- [ ] OpenDesign: пакет `open-design-ui@0.0.1` существует (предрелиз от 2026-12-11): Button/IconButton/Slider + токены, peer `@base-ui/react ^1.7.0`. API минимален и не зрелый; текущие shadcn-style компоненты покрывают UI.

## Статус-иконки трея

- 🟢 `tray-running.ico` — сервер работает
- 🔴 `tray-stopped.ico` — остановлен (в т.ч. manual stop — не перезапускается)
- 🟡 `tray-restarting.ico` — crashed, идёт авто-перезапуск

## Технологии

- **Rust**: Tauri v2 (tray-icon feature), tokio::process, serde
- **TypeScript**: React 18, Vite 6, Tailwind CSS v4
- **UI**: lucide-react, class-variance-authority, clsx, tailwind-merge