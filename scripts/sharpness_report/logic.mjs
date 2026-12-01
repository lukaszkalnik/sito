// Pure logic of the threshold page: which column a photo falls in, how many
// of the user's own marks a threshold gets wrong, and the text to copy.

/** A photo is blurry when its score is below the threshold. */
export function columnOf(photo, threshold) {
  if (photo.score === null) return "unjudged";
  return photo.score < threshold ? "blurry" : "sharp";
}

/**
 * The photos in their three columns, those closest to the threshold first:
 * sharp ones by rising score, blurry ones by falling score.
 */
export function columns(photos, threshold) {
  const result = { sharp: [], blurry: [], unjudged: [] };
  for (const photo of photos) result[columnOf(photo, threshold)].push(photo);
  const byFile = (a, b) => a.file.localeCompare(b.file);
  result.sharp.sort((a, b) => a.score - b.score || byFile(a, b));
  result.blurry.sort((a, b) => b.score - a.score || byFile(a, b));
  result.unjudged.sort(byFile);
  return result;
}

/** How many photos the user marked ("sharp" / "blurry") land in the other column. */
export function mistakes(photos, marks, threshold) {
  let count = 0;
  for (const photo of photos) {
    const mark = marks[photo.file];
    if (mark === undefined || photo.score === null) continue;
    if (columnOf(photo, threshold) !== mark) count += 1;
  }
  return count;
}

/**
 * The threshold (0–101) with the fewest mistakes on the user's marks, the
 * middle of the best range when several tie; null without judged marks.
 */
export function bestThreshold(photos, marks) {
  const marked = photos.filter(
    (p) => p.score !== null && marks[p.file] !== undefined,
  );
  if (marked.length === 0) return null;
  const counts = Array.from({ length: 102 }, (_, t) =>
    mistakes(marked, marks, t),
  );
  const fewest = Math.min(...counts);
  const first = counts.indexOf(fewest);
  let last = first;
  while (last + 1 < counts.length && counts[last + 1] === fewest) last += 1;
  return {
    threshold: Math.round((first + last) / 2),
    mistakes: fewest,
    of: marked.length,
  };
}

/** The text „Kopiuj wynik” puts on the clipboard. */
export function resultText(photos, marks, threshold) {
  const name = (file) => file.split("/").pop();
  const listed = (mark) =>
    photos
      .filter((p) => marks[p.file] === mark)
      .map((p) => `${name(p.file)} (${p.score ?? "–"})`)
      .join(", ") || "–";
  const lines = [`Próg: ${threshold}`];
  const best = bestThreshold(photos, marks);
  if (best !== null) {
    lines.push(
      `Najmniej błędów: przy ${best.threshold} (${best.mistakes} z ${best.of}); przy ${threshold}: ${mistakes(photos, marks, threshold)}`,
    );
  }
  lines.push(`Moje ostre: ${listed("sharp")}`);
  lines.push(`Moje nieostre: ${listed("blurry")}`);
  return lines.join("\n");
}
