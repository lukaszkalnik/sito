// Run with: node --test scripts/sharpness_report/
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  bestThreshold,
  groupSeries,
  mistakes,
  plural,
  resultText,
  seriesMarks,
  spread,
  wrongFiles,
} from "./logic.mjs";

const photo = (file, series, relative, taken_at = "2024-06-01 12:00:00") => ({
  file,
  series,
  relative,
  taken_at,
});

// Series 0: a clear drop; series 1: all alike; series 2: one judged photo.
const photos = [
  photo("a.jpg", 0, 1.0, "2024-06-01 12:00:02"),
  photo("b.jpg", 0, 1.3, "2024-06-01 12:00:01"),
  photo("c.jpg", 0, 1.03, "2024-06-01 12:00:03"),
  photo("d.jpg", 0, 1.12, "2024-06-01 12:00:04"),
  photo("e.jpg", 0, null, "2024-06-01 12:00:05"),
  photo("f.jpg", 1, 1.0),
  photo("g.jpg", 1, 1.04),
  photo("h.jpg", 2, 1.0),
  photo("i.jpg", 2, null),
];
const seriesList = groupSeries(photos);
const series = (index) => seriesList[index].photos;

test("series keep their order and list their photos in time order", () => {
  assert.deepEqual(
    seriesList.map((s) => s.series),
    [0, 1, 2],
  );
  assert.deepEqual(
    series(0).map((p) => p.file),
    ["b.jpg", "a.jpg", "c.jpg", "d.jpg", "e.jpg"],
  );
  assert.deepEqual(groupSeries([]), []);
});

test("photos at or above the threshold are less sharp, ties are sharpest", () => {
  assert.deepEqual(seriesMarks(series(0), 1.3), {
    "a.jpg": "sharpest",
    "b.jpg": "less",
    "c.jpg": "sharpest",
  });
  assert.deepEqual(seriesMarks(series(0), 1.1), {
    "a.jpg": "sharpest",
    "b.jpg": "less",
    "c.jpg": "sharpest",
    "d.jpg": "less",
  });
  assert.deepEqual(seriesMarks(series(0), 1.31), {}, "just above the drop");
  assert.deepEqual(seriesMarks(series(0), 1.3, 1.0), {
    "a.jpg": "sharpest",
    "b.jpg": "less",
  });
});

test("series without a clear drop or with one judged photo get no marks", () => {
  assert.deepEqual(seriesMarks(series(1), 1.04), {
    "f.jpg": "sharpest",
    "g.jpg": "less",
  });
  assert.deepEqual(seriesMarks(series(1), 1.05), {});
  assert.deepEqual(seriesMarks(series(2), 1.01), {});
  assert.deepEqual(seriesMarks([], 1.01), {});
});

test("the spread is the largest relative value", () => {
  assert.equal(spread(series(0)), 1.3);
  assert.equal(spread([photo("x", 3, null)]), null);
});

test("mistakes count marks on the wrong side of the threshold", () => {
  const marks = { "b.jpg": "blurry", "d.jpg": "sharp", "a.jpg": "sharp" };
  assert.equal(mistakes(seriesList, marks, 1.3), 0);
  assert.equal(mistakes(seriesList, marks, 1.1), 1); // d.jpg
  assert.equal(mistakes(seriesList, marks, 1.31), 1); // b.jpg
  assert.deepEqual([...wrongFiles(seriesList, marks, 1.1)], ["d.jpg"]);
  // Unjudged photos and series with one judged photo never count.
  assert.equal(
    mistakes(seriesList, { "e.jpg": "blurry", "h.jpg": "blurry" }, 1.5),
    0,
  );
});

test("the best threshold is the middle of the range with the fewest mistakes", () => {
  const marks = { "b.jpg": "blurry", "d.jpg": "sharp" };
  // Every threshold from 1.13 to 1.30 is right: the middle is 1.22.
  assert.deepEqual(bestThreshold(seriesList, marks), {
    threshold: 1.22,
    mistakes: 0,
    of: 2,
  });
  assert.equal(bestThreshold(seriesList, {}), null);
  assert.equal(bestThreshold(seriesList, { "h.jpg": "sharp" }), null);
  const conflicting = { "d.jpg": "blurry", "b.jpg": "sharp" };
  assert.equal(bestThreshold(seriesList, conflicting).mistakes, 1);
});

test("the copied result names the threshold and the marks with their series", () => {
  const marks = { "b.jpg": "blurry", "d.jpg": "sharp" };
  assert.equal(
    resultText(seriesList, marks, 1.3),
    "Próg: 1.30\nNajmniej błędów: przy 1.22 (0 z 2); przy 1.30: 0\nMoje ostre: 0/d.jpg (1.12)\nMoje mniej ostre: 0/b.jpg (1.30)",
  );
  assert.equal(
    resultText(seriesList, {}, 1.3),
    "Próg: 1.30\nMoje ostre: –\nMoje mniej ostre: –",
  );
});

test("counts use the three Polish plural forms", () => {
  const photos = ["zdjęcie", "zdjęcia", "zdjęć"];
  assert.equal(plural(1, photos), "1 zdjęcie");
  assert.equal(plural(4, photos), "4 zdjęcia");
  assert.equal(plural(5, photos), "5 zdjęć");
  assert.equal(plural(22, photos), "22 zdjęcia");
  assert.equal(plural(12, photos), "12 zdjęć");
  assert.equal(plural(0, photos), "0 zdjęć");
});
