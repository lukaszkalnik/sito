// Run with: node --test scripts/sharpness_report/
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  bestThreshold,
  columnOf,
  columns,
  mistakes,
  resultText,
} from "./logic.mjs";

const photo = (file, score) => ({ file, score });
const photos = [
  photo("a.jpg", 10),
  photo("b.jpg", 45),
  photo("c.jpg", 50),
  photo("d.jpg", 90),
  photo("e.jpg", null),
];
const files = (list) => list.map((p) => p.file);

test("a score below the threshold is blurry, at it sharp", () => {
  assert.equal(columnOf(photo("x", 49), 50), "blurry");
  assert.equal(columnOf(photo("x", 50), 50), "sharp");
  assert.equal(columnOf(photo("x", null), 50), "unjudged");
});

test("columns put the photos closest to the threshold first", () => {
  const at50 = columns(photos, 50);
  assert.deepEqual(files(at50.sharp), ["c.jpg", "d.jpg"]);
  assert.deepEqual(files(at50.blurry), ["b.jpg", "a.jpg"]);
  assert.deepEqual(files(at50.unjudged), ["e.jpg"]);
  assert.deepEqual(files(columns(photos, 0).blurry), []);
  assert.deepEqual(files(columns(photos, 101).sharp), []);
});

test("mistakes count marked photos in the other column", () => {
  const marks = {
    "a.jpg": "blurry",
    "c.jpg": "blurry",
    "d.jpg": "sharp",
    "e.jpg": "sharp",
  };
  assert.equal(mistakes(photos, marks, 50), 1); // c.jpg is 50, so sharp
  assert.equal(mistakes(photos, marks, 51), 0);
  assert.equal(mistakes(photos, marks, 95), 1); // d.jpg
});

test("the best threshold is the middle of the range with the fewest mistakes", () => {
  const marks = { "a.jpg": "blurry", "c.jpg": "blurry", "d.jpg": "sharp" };
  assert.deepEqual(bestThreshold(photos, marks), {
    threshold: 71,
    mistakes: 0,
    of: 3,
  });
  assert.equal(bestThreshold(photos, {}), null);
  assert.equal(bestThreshold(photos, { "e.jpg": "sharp" }), null);
});

test("the copied result names the threshold and the marks by file name", () => {
  const sub = [photo("dir/a.jpg", 10), photo("d.jpg", 90)];
  assert.equal(
    resultText(sub, { "dir/a.jpg": "blurry", "d.jpg": "sharp" }, 40),
    "Próg: 40\nNajmniej błędów: przy 51 (0 z 2); przy 40: 0\nMoje ostre: d.jpg (90)\nMoje nieostre: a.jpg (10)",
  );
  assert.equal(
    resultText(photos, {}, 40),
    "Próg: 40\nMoje ostre: –\nMoje nieostre: –",
  );
});
