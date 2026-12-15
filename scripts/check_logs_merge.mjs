import assert from "node:assert/strict";
import {
  mergeLogLines,
  maxLogSeq,
  formatLogLine,
  formatLogsForCopy,
} from "../src/lib/logs.ts";

const line = (id, seq, extra = {}) => ({
  id,
  seq,
  source: "ssh",
  stream: "stderr",
  text: `line ${id}`,
  count: 1,
  ...extra,
});

// Merge by id: an updated record replaces the old one even when seq moved.
const prev = [line(1, 1), line(2, 2)];
const updated = [line(2, 5, { count: 3 }), line(3, 6)];
assert.deepEqual(
  mergeLogLines(prev, updated).map((l) => [l.id, l.seq, l.count]),
  [
    [1, 1, 1],
    [2, 5, 3],
    [3, 6, 1],
  ],
);

// Sort by seq, not by insertion/id order.
const sorted = mergeLogLines(
  [line(10, 30), line(11, 10)],
  [line(12, 20)],
);
assert.deepEqual(sorted.map((l) => l.seq), [10, 20, 30]);

// Trim to limit by seq, keeping the newest.
const many = Array.from({ length: 10 }, (_, i) => line(i + 1, i + 1));
const trimmed = mergeLogLines(many, [line(11, 11)], 5);
assert.deepEqual(trimmed.map((l) => l.id), [7, 8, 9, 10, 11]);

// Same-id updates do not consume extra capacity.
const cap = mergeLogLines([line(1, 1), line(2, 2)], [line(1, 3)], 2);
assert.deepEqual(cap.map((l) => l.id), [2, 1]);

// Cursor helpers.
assert.equal(maxLogSeq([]), null);
assert.equal(maxLogSeq([line(1, 4), line(2, 9), line(3, 2)]), 9);

// Format + copy use the same visible format with readable source labels.
assert.equal(formatLogLine(line(1, 1)), "[SSH/stderr] line 1");
assert.equal(
  formatLogLine(line(1, 1, { source: "basalt", stream: "stdout", text: "serve up" })),
  "[Basalt/stdout] serve up",
);
assert.equal(
  formatLogLine(line(1, 1, { source: "app", stream: "stdout", text: "app up", count: 4 })),
  "[Приложение/stdout] app up (повтор x 4)",
);
assert.equal(
  formatLogsForCopy([line(1, 1), line(2, 2, { count: 2, text: "repeat" })]),
  "[SSH/stderr] line 1\n[SSH/stderr] repeat (повтор x 2)",
);

console.log("logs merge OK");
