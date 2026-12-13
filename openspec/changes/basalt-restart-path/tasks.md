# Tasks: basalt-restart-path

Фикс уже применён в working tree. Остаётся публикация и архив.

## Done
- [x] Фикс в src-tauri/src/lib.rs:151-152, 205-210 (working tree, не закоммичен)
- [x] Gate#1 (analyze-2026-12-14.md): FAIL → MAJOR-1 tunnel keepalive закрыт, MAJOR-2 unit-тесты resolve_basalt_launch добавлены (9 passed)
- [x] Tunnel restart parity: keepalive + validate перед spawn + emit tunnel-restart-failed при битом конфиге (lib.rs:392-410)
- [x] `cargo test`: 9 passed (tester gate#1 перезапустил сам, evidence в reviews/)
- [x] `tsc` + build OK

## Publish
- [ ] Коммит фикса с `Change: basalt-restart-path` в теле сообщения
- [ ] PR в main
- [ ] Bump 0.2.2 в трёх местах: package.json:4, src-tauri/Cargo.toml:3,
      src-tauri/tauri.conf.json:4 (сейчас везде 0.2.1)
- [ ] Tag v0.2.2

## Archive
- [ ] Создать openspec/specs/basalt/spec.md из дельты specs/basalt/spec.md
      (существующих specs в репозитории нет, переносить нечего: это новый домен
      одним требованием)
- [ ] Перенести change в openspec/archive/basalt-restart-path или пометить archived
- [ ] `git status` просмотрен, лишние артефакты (src-tauri/gen/) не попали в коммит
