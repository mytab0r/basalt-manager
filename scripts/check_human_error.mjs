import assert from "node:assert/strict";
import { humanError } from "../src/lib/utils.ts";

const ctx = "Не удалось запустить туннель";
const conflict = "Туннель не запущен: 172.19.0.1:8090:127.0.0.1:8080 уже используется ssh процессом (PID 120064). Возьмите его под управление в списке туннелей или остановите.";
assert.equal(humanError(new Error(conflict), ctx), `${ctx}: ${conflict}`);
assert.equal(humanError(new Error("Туннель уже запущен"), ctx), `${ctx}: Туннель уже запущен`);
assert.equal(
  humanError(new Error("TypeError: Cannot read properties of undefined (reading 'x')\n    at foo (app.js:1:2)"), ctx),
  `${ctx}: произошла ошибка приложения. Попробуйте ещё раз или перезапустите приложение.`,
);
assert.equal(
  humanError(new Error("Error: boom\n    at foo (app.js:1:2)"), ctx),
  `${ctx}: произошла неожиданная ошибка. Попробуйте ещё раз.`,
);
console.log("humanError checks OK");
