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
  timestamp: 0,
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

// Format + copy use the same visible format with readable source labels and a leading [HH:MM:SS].
const ts = Date.UTC(2026, 11, 16, 3, 4, 5);
assert.match(formatLogLine(line(1, 1, { timestamp: ts })), /^\[\d{2}:\d{2}:\d{2}\] \[SSH\/stderr\] line 1$/);
assert.match(
  formatLogLine(line(1, 1, { timestamp: ts, source: "basalt", stream: "stdout", text: "serve up" })),
  /^\[\d{2}:\d{2}:\d{2}\] \[Basalt\/stdout\] serve up$/,
);
assert.match(
  formatLogLine(line(1, 1, { timestamp: ts, source: "app", stream: "stdout", text: "app up", count: 4 })),
  /^\[\d{2}:\d{2}:\d{2}\] \[Приложение\/stdout\] app up \(повтор x 4\)$/,
);
assert.match(
  formatLogsForCopy([line(1, 1), line(2, 2, { count: 2, text: "repeat" })]),
  /^\[\d{2}:\d{2}:\d{2}\] \[SSH\/stderr\] line 1\n\[\d{2}:\d{2}:\d{2}\] \[SSH\/stderr\] repeat \(повтор x 2\)$/,
);

console.log("logs merge OK");
