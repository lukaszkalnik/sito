// The threshold page: sorts the photos into columns as the slider moves,
// keeps the user's own marks and shows a photo at 100 %.
import {
  bestThreshold,
  columnOf,
  columns,
  mistakes,
  resultText,
} from "./logic.mjs";

const data = JSON.parse(document.getElementById("data").textContent);
const photos = data.photos;
const storageKey = `sito-sharpness:${data.folder}`;
const slider = document.getElementById("threshold");
const output = document.getElementById("value");
const viewer = document.getElementById("viewer");
const viewerImg = document.getElementById("viewer-img");
const viewerScroll = document.getElementById("viewer-scroll");
const viewerTitle = document.getElementById("viewer-title");

const saved = load();
const marks = saved.marks ?? {};
slider.value = String(saved.threshold ?? 50);
let order = [];
let current = -1;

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

const threshold = () => Number(slider.value);
const name = (file) => file.split("/").pop();

function makeTile(photo, index) {
  const tile = document.createElement("button");
  tile.type = "button";
  tile.className = "tile";
  tile.title = photo.file;
  const img = document.createElement("img");
  img.loading = "lazy";
  img.alt = "";
  if (photo.thumb) img.src = photo.thumb;
  const meta = document.createElement("span");
  meta.className = "meta";
  const score = document.createElement("span");
  score.className = "score";
  score.textContent = photo.score ?? photo.unjudged ?? "–";
  const label = document.createElement("span");
  label.className = "name";
  label.textContent = name(photo.file);
  meta.append(score, label);
  const badge = document.createElement("span");
  badge.className = "badge";
  tile.append(img, badge, meta);
  tile.addEventListener("click", () => open(index));
  return tile;
}

const tiles = photos.map(makeTile);

function decorate(index) {
  const photo = photos[index];
  const tile = tiles[index];
  const mark = marks[photo.file];
  const badge = tile.querySelector(".badge");
  if (mark) {
    tile.dataset.mark = mark;
    badge.className = `badge ${mark}`;
    badge.textContent = mark === "sharp" ? "ostre" : "nieostre";
  } else {
    delete tile.dataset.mark;
    badge.className = "badge";
    badge.textContent = "";
  }
  const wrong =
    mark && photo.score !== null && columnOf(photo, threshold()) !== mark;
  tile.toggleAttribute("data-wrong", Boolean(wrong));
}

function render() {
  const t = threshold();
  output.value = String(t);
  const sorted = columns(photos, t);
  const indexOf = new Map(photos.map((p, i) => [p, i]));
  order = [];
  for (const column of ["sharp", "blurry", "unjudged"]) {
    const list = sorted[column].map((p) => indexOf.get(p));
    document
      .getElementById(column)
      .replaceChildren(...list.map((i) => tiles[i]));
    document.getElementById(`count-${column}`).textContent = `(${list.length})`;
    order.push(...list);
  }
  photos.forEach((_, i) => decorate(i));
  renderStats();
}

function renderStats() {
  const stats = document.getElementById("stats");
  const marked = Object.keys(marks).length;
  const best = bestThreshold(photos, marks);
  const parts = [`${photos.length} zdjęć`, `oznaczone przez Ciebie: ${marked}`];
  if (best !== null) {
    parts.push(
      `błędy przy ${threshold()}: ${mistakes(photos, marks, threshold())}`,
    );
    parts.push(
      `najmniej błędów przy ${best.threshold} (${best.mistakes} z ${best.of})`,
    );
  }
  stats.replaceChildren(
    ...parts.flatMap((text, i) => (i ? [" · ", text] : [text])),
  );
}

function open(index) {
  current = index;
  const photo = photos[index];
  viewerImg.src = photo.view;
  const source = photo.source;
  const parts = [
    `${photo.score ?? photo.unjudged ?? "–"} · ${photo.file} · ${photo.taken_at}`,
  ];
  viewerTitle.replaceChildren(parts[0]);
  if (source) {
    const link = document.createElement("a");
    link.href = source.page;
    link.target = "_blank";
    link.rel = "noopener noreferrer";
    link.textContent = `„${source.title}”, ${source.author}, ${source.license}`;
    viewerTitle.append(" · ", link);
  }
  for (const button of viewer.querySelectorAll("[data-mark]")) {
    button.setAttribute(
      "aria-pressed",
      String((marks[photo.file] ?? "") === button.dataset.mark),
    );
  }
  if (!viewer.open) viewer.showModal();
  viewerScroll.scrollTo(0, 0);
}

function step(delta) {
  const at = order.indexOf(current);
  const next = order[at + delta];
  if (next !== undefined) open(next);
}

function setMark(mark) {
  if (current < 0) return;
  const file = photos[current].file;
  if (mark) marks[file] = mark;
  else delete marks[file];
  save();
  decorate(current);
  renderStats();
  // Marking goes on to the next photo; clearing a mark and the last photo stay.
  const next = mark ? order[order.indexOf(current) + 1] : undefined;
  open(next ?? current);
}

slider.addEventListener("input", () => {
  render();
  save();
});
document.getElementById("copy").addEventListener("click", async () => {
  await navigator.clipboard.writeText(resultText(photos, marks, threshold()));
  document.getElementById("copy").textContent = "Skopiowano";
  setTimeout(
    () => (document.getElementById("copy").textContent = "Kopiuj wynik"),
    1500,
  );
});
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
