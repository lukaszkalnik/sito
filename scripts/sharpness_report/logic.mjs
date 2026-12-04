// Pure logic of the series page: the marks a drop threshold gives within each
// series, how many of the user's own marks it gets wrong, and the text to
// copy. Relative values are a photo's edge width divided by the narrowest of
// its series (1.0 for the sharpest photo).

/** Photos within this factor of the sharpest are all „Najostrzejsze”. */
export const TIE = 1.05;

/** Thresholds the slider and the search for the best one cover, in hundredths. */
export const LOWEST = 101;
export const HIGHEST = 300;

// Relative values come from f32 widths; a tiny slack keeps 1.3 at 1.30.
const SLACK = 1e-9;

const judged = (photo) => photo.relative !== null;

/**
 * The photos grouped by series, in the order the series first appear, each
 * series' photos in time order.
 */
export function groupSeries(photos) {
  const bySeries = new Map();
  for (const photo of photos) {
    if (!bySeries.has(photo.series)) bySeries.set(photo.series, []);
    bySeries.get(photo.series).push(photo);
  }
  return [...bySeries].map(([series, list]) => ({
    series,
    photos: [...list].sort(
      (a, b) =>
        a.taken_at.localeCompare(b.taken_at) || a.file.localeCompare(b.file),
    ),
  }));
}

/** Whether a series has enough judged photos to compare. */
const comparable = (photos) => photos.filter(judged).length >= 2;

/** Whether a judged photo of a comparable series is at least the threshold. */
const isLess = (photo, threshold) => photo.relative >= threshold - SLACK;

/**
 * The marks of one series' photos at `threshold`: "less" for photos whose
 * relative value is at least the threshold, "sharpest" for those within
 * `tie` of the sharpest, but only when the series has a "less" photo; none
 * with fewer than two judged photos.
 */
export function seriesMarks(photos, threshold, tie = TIE) {
  const marks = {};
  if (!comparable(photos)) return marks;
  const less = photos.filter((p) => judged(p) && isLess(p, threshold));
  if (less.length === 0) return marks;
  for (const photo of photos.filter(judged)) {
    if (isLess(photo, threshold)) marks[photo.file] = "less";
    else if (photo.relative <= tie + SLACK) marks[photo.file] = "sharpest";
  }
  return marks;
}

/** The largest relative value of a series, null without judged photos. */
export function spread(photos) {
  const values = photos.filter(judged).map((p) => p.relative);
  return values.length ? Math.max(...values) : null;
}

/** The user's marks that count: on judged photos of comparable series. */
function countedMarks(seriesList, marks) {
  return seriesList
    .filter((s) => comparable(s.photos))
    .flatMap((s) => s.photos)
    .filter((p) => judged(p) && marks[p.file] !== undefined);
}

/**
 * The files of marked photos the threshold gets wrong: marked "blurry"
 * (clearly less sharp) but below it, or marked "sharp" but at or above it.
 */
export function wrongFiles(seriesList, marks, threshold) {
  return new Set(
    countedMarks(seriesList, marks)
      .filter((p) => isLess(p, threshold) !== (marks[p.file] === "blurry"))
      .map((p) => p.file),
  );
}

/** How many marked photos the threshold gets wrong (see `wrongFiles`). */
export function mistakes(seriesList, marks, threshold) {
  return wrongFiles(seriesList, marks, threshold).size;
}

/**
 * The threshold (1.01–3.00) with the fewest mistakes on the user's marks,
 * the middle of the first best range when several tie; null without marks
 * that count.
 */
export function bestThreshold(seriesList, marks) {
  const of = countedMarks(seriesList, marks).length;
  if (of === 0) return null;
  const counts = [];
  for (let t = LOWEST; t <= HIGHEST; t += 1) {
    counts.push(mistakes(seriesList, marks, t / 100));
  }
  const fewest = Math.min(...counts);
  const first = counts.indexOf(fewest);
  let last = first;
  while (last + 1 < counts.length && counts[last + 1] === fewest) last += 1;
  const middle = LOWEST + Math.round((first + last) / 2);
  return { threshold: middle / 100, mistakes: fewest, of };
}

const polishPlural = new Intl.PluralRules("pl");

/** `count` with the Polish form of its noun: forms for one, few and many. */
export function plural(count, [one, few, many]) {
  const form = { one, few }[polishPlural.select(count)] ?? many;
  return `${count} ${form}`;
}

/** The text „Kopiuj wynik” puts on the clipboard. */
export function resultText(seriesList, marks, threshold) {
  const listed = (mark) =>
    seriesList
      .flatMap((s) =>
        s.photos
          .filter((p) => marks[p.file] === mark)
          .map(
            (p) =>
              `${s.series}/${p.file.split("/").pop()} (${p.relative?.toFixed(2) ?? "–"})`,
          ),
      )
      .join(", ") || "–";
  const lines = [`Próg: ${threshold.toFixed(2)}`];
  const best = bestThreshold(seriesList, marks);
  if (best !== null) {
    lines.push(
      `Najmniej błędów: przy ${best.threshold.toFixed(2)} (${best.mistakes} z ${best.of}); przy ${threshold.toFixed(2)}: ${mistakes(seriesList, marks, threshold)}`,
    );
  }
  lines.push(`Moje ostre: ${listed("sharp")}`);
  lines.push(`Moje mniej ostre: ${listed("blurry")}`);
  return lines.join("\n");
}
