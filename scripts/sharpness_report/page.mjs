// The series page: one row per series, marks „Najostrzejsze” / „Mniej
// ostre” as the slider moves, the user's own marks, and a photo at 100 %
// with ←/→ within its series at the same spot.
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

const data = JSON.parse(document.getElementById("data").textContent);
const seriesList = groupSeries(data.photos);
const storageKey = `sito-sharpness-series:${data.folder}`;
const slider = document.getElementById("threshold");
const output = document.getElementById("value");
const viewer = document.getElementById("viewer");
const viewerImg = document.getElementById("viewer-img");
const viewerScroll = document.getElementById("viewer-scroll");
const viewerTitle = document.getElementById("viewer-title");

const saved = load();
const marks = saved.marks ?? {};
slider.value = String(Math.round((saved.threshold ?? 1.3) * 100));
// The open photo: its series' index in seriesList and its place in the row.
let current = null;

function load() {
  try {
    return JSON.parse(localStorage.getItem(storageKey) ?? "{}");
  } catch {
    return {};
  }
}

function save() {
  try {
    localStorage.setItem(
      storageKey,
      JSON.stringify({ marks, threshold: threshold() }),
    );
  } catch {
    // Storage blocked: marks last until the page is closed.
  }
}

const threshold = () => Number(slider.value) / 100;
const name = (file) => file.split("/").pop();
const PHOTOS = ["zdjęcie", "zdjęcia", "zdjęć"];
const SERIES = ["seria", "serie", "serii"];
const relativeText = (photo) =>
  photo.relative === null ? (photo.unjudged ?? "–") : photo.relative.toFixed(2);

function span(className, text = "") {
  const element = document.createElement("span");
  element.className = className;
  element.textContent = text;
  return element;
}

function makeTile(photo, seriesIndex, index) {
  const tile = document.createElement("button");
  tile.type = "button";
  tile.className = "tile";
  tile.title = photo.file;
  const img = document.createElement("img");
  img.loading = "lazy";
  img.alt = "";
  if (photo.thumb) img.src = photo.thumb;
  const meta = span("meta");
  const width =
    photo.edge_width === null ? "" : `${photo.edge_width.toFixed(2)} px`;
  meta.append(span("score", relativeText(photo)), span("name", width));
  tile.append(img, span("badge auto"), span("badge own"), meta);
  tile.addEventListener("click", () => open(seriesIndex, index, "centre"));
  return tile;
}

function makeRow(entry, seriesIndex) {
  const section = document.createElement("section");
  section.className = "row";
  const first = entry.photos[0];
  const most = spread(entry.photos);
  const parts = [
    `Seria ${entry.series}`,
    first.taken_at,
    first.camera ?? "aparat nieznany",
    plural(entry.photos.length, PHOTOS),
    most === null ? "bez oceny" : `rozrzut ${most.toFixed(2)}`,
  ];
  const heading = document.createElement("h2");
  heading.textContent = parts.join(" · ");
  const grid = document.createElement("div");
  grid.className = "grid";
  const tiles = entry.photos.map((p, i) => makeTile(p, seriesIndex, i));
  grid.append(...tiles);
  section.append(heading, grid);
  return { section, tiles };
}

const rows = seriesList.map(makeRow);
document.getElementById("rows").append(...rows.map((r) => r.section));

const AUTO_LABELS = { sharpest: "Najostrzejsze", less: "Mniej ostre" };
const OWN_LABELS = { sharp: "S", blurry: "B" };

function decorateTile(tile, photo, autoMark, wrong) {
  const own = marks[photo.file];
  const auto = tile.querySelector(".badge.auto");
  auto.textContent = AUTO_LABELS[autoMark] ?? "";
  auto.dataset.kind = autoMark ?? "";
  tile.querySelector(".badge.own").textContent = OWN_LABELS[own] ?? "";
  if (own) tile.dataset.mark = own;
  else delete tile.dataset.mark;
  tile.toggleAttribute("data-wrong", wrong);
}

function decorateRow(seriesIndex) {
  const entry = seriesList[seriesIndex];
  const autoMarks = seriesMarks(entry.photos, threshold());
  const wrong = wrongFiles([entry], marks, threshold());
  entry.photos.forEach((photo, i) =>
    decorateTile(
      rows[seriesIndex].tiles[i],
      photo,
      autoMarks[photo.file],
      wrong.has(photo.file),
    ),
  );
}

function render() {
  output.value = threshold().toFixed(2);
  seriesList.forEach((_, i) => decorateRow(i));
  renderStats();
}

function renderStats() {
  const photoCount = seriesList.reduce((n, s) => n + s.photos.length, 0);
  const parts = [
    `${plural(seriesList.length, SERIES)}, ${plural(photoCount, PHOTOS)}`,
    `oznaczone przez Ciebie: ${Object.keys(marks).length}`,
  ];
  const best = bestThreshold(seriesList, marks);
  if (best !== null) {
    const now = mistakes(seriesList, marks, threshold());
    parts.push(`błędy przy ${threshold().toFixed(2)}: ${now}`);
    parts.push(
      `najmniej błędów przy ${best.threshold.toFixed(2)} (${best.mistakes} z ${best.of})`,
    );
  }
  document
    .getElementById("stats")
    .replaceChildren(
      ...parts.flatMap((text, i) => (i ? [" · ", text] : [text])),
    );
}

// Keeps the spot of the frame when stepping; centres it on a fresh open.
function open(seriesIndex, index, scroll) {
  const photo = seriesList[seriesIndex].photos[index];
  current = { seriesIndex, index };
  const left = viewerScroll.scrollLeft;
  const top = viewerScroll.scrollTop;
  viewerImg.onload = () => {
    if (scroll === "centre") {
      viewerScroll.scrollTo(
        (viewerScroll.scrollWidth - viewerScroll.clientWidth) / 2,
        (viewerScroll.scrollHeight - viewerScroll.clientHeight) / 2,
      );
    } else {
      viewerScroll.scrollTo(left, top);
    }
  };
  viewerImg.src = photo.view;
  const position = `${index + 1}/${seriesList[seriesIndex].photos.length}`;
  viewerTitle.replaceChildren(
    `${relativeText(photo)} · seria ${seriesList[seriesIndex].series} (${position}) · ${name(photo.file)} · ${photo.taken_at}`,
  );
  for (const button of viewer.querySelectorAll("[data-mark]")) {
    const pressed = (marks[photo.file] ?? "") === button.dataset.mark;
    button.setAttribute("aria-pressed", String(pressed));
  }
  if (!viewer.open) viewer.showModal();
}

function step(delta) {
  if (current === null) return;
  const next = current.index + delta;
  if (next < 0 || next >= seriesList[current.seriesIndex].photos.length) return;
  open(current.seriesIndex, next, "keep");
}

function setMark(mark) {
  if (current === null) return;
  const { seriesIndex, index } = current;
  const file = seriesList[seriesIndex].photos[index].file;
  if (mark) marks[file] = mark;
  else delete marks[file];
  save();
  decorateRow(seriesIndex);
  renderStats();
  // Marking goes on to the next photo of the series; clearing and the last
  // photo stay.
  const last = index + 1 >= seriesList[seriesIndex].photos.length;
  open(seriesIndex, mark && !last ? index + 1 : index, "keep");
}

async function copyResult() {
  const button = document.getElementById("copy");
  await navigator.clipboard.writeText(
    resultText(seriesList, marks, threshold()),
  );
  button.textContent = "Skopiowano";
  setTimeout(() => (button.textContent = "Kopiuj wynik"), 1500);
}

slider.addEventListener("input", () => {
  render();
  save();
});
document.getElementById("copy").addEventListener("click", copyResult);
document
  .getElementById("close")
  .addEventListener("click", () => viewer.close());
document
  .getElementById("fit")
  .addEventListener("click", () => viewerScroll.classList.toggle("fit"));
for (const button of viewer.querySelectorAll("[data-mark]")) {
  button.addEventListener("click", () => setMark(button.dataset.mark));
}
viewer.addEventListener("keydown", (event) => {
  const actions = {
    ArrowRight: () => step(1),
    ArrowLeft: () => step(-1),
    s: () => setMark("sharp"),
    b: () => setMark("blurry"),
    0: () => setMark(""),
  };
  const action = actions[event.key];
  if (action) {
    event.preventDefault();
    action();
  }
});

render();
