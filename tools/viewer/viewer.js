// ?tiles=<archive>&look=<folder>&venues=<folder>&view=<country code>&light=<0..1>&pins=<zoom>&languages=<tag,tag>&glows=<count>, and #<lon>,<lat>,<zoom>,<bearing>[,<tilt>].
import { MapView } from "../../sdk/typescript/dist/mosaic.js";

/** @typedef {import("../../sdk/typescript/dist/mosaic.js").Pin} Pin */
/** @typedef {import("../../sdk/typescript/dist/mosaic.js").PinImage} PinImage */
/** @typedef {import("../../sdk/typescript/dist/mosaic.js").Bubble} Bubble */
/** @typedef {{ images: Record<string, { anchor: [number, number], margin?: [number, number, number, number], size?: number }>, bubble: Bubble, pins: Pin[] }} Venues */

const query = new URLSearchParams(location.search);
const folder = (/** @type {string} */ url) => new URL(url.endsWith("/") ? url : `${url}/`, location.href).href;
const tiles = new URL(query.get("tiles") ?? "tiles/rome.pmtiles", location.href).href;
const look = folder(query.get("look") ?? "../../examples/look/");
const venues = folder(query.get("venues") ?? "../venues/out/");
const light = Number.parseFloat(query.get("light") ?? "");
const pinsFrom = Number.parseFloat(query.get("pins") ?? "4");
const languages = query.has("languages")
  ? (query.get("languages") ?? "").split(",").filter(Boolean)
  : [...navigator.languages];
const scale = Math.min(3, Math.max(1, Math.round(devicePixelRatio || 1)));
const SLOW_MS = 2000;

const notes = {
  /** @type {string} */ tap: "",
  pictures: { asked: 0, handed: 0, missing: 0 },
  /** @type {string[]} */ reports: [],
};
const notesElement = /** @type {HTMLElement} */ (document.getElementById("notes"));
const canvas = /** @type {HTMLCanvasElement} */ (document.querySelector("canvas"));

const view = new MapView(canvas);

const show = () => {
  const { asked, handed, missing } = notes.pictures;
  notesElement.textContent = [
    view.backend || "starting",
    languages.length > 0 ? `languages: ${languages.join(", ")}` : "languages: local names",
    notes.tap,
    `pictures: ${asked} asked, ${handed} handed over, ${missing} missing`,
    ...notes.reports,
  ]
    .filter(Boolean)
    .join("\n");
};
const report = (/** @type {string} */ text) => {
  console.warn(`mosaic: ${text}`);
  notes.reports = [...notes.reports, text].slice(-6);
  show();
};

view.onReport = (/** @type {string} */ _kind, /** @type {string} */ message) => report(message);
view.onPinTap = (id) => {
  notes.tap = `tap: pin ${id}`;
  show();
};
view.onMapTap = (lon, lat) => {
  notes.tap = `tap: map ${lon.toFixed(5)},${lat.toFixed(5)}`;
  show();
};
let hashTimer = 0;
view.onCameraMove = () => {
  show();
  clearTimeout(hashTimer);
  hashTimer = setTimeout(() => {
    const { lon, lat, zoom, bearing, tilt = 0 } = view.camera;
    history.replaceState(null, "", `#${lon.toFixed(6)},${lat.toFixed(6)},${zoom.toFixed(2)},${bearing.toFixed(1)},${tilt.toFixed(1)}`);
  }, 200);
};
view.onPictureWanted = (name) => {
  notes.pictures.asked += 1;
  show();
  void answer(name);
};

const answer = async (/** @type {string} */ name) => {
  const bitmap = await image(`${venues}pictures/${encodeURIComponent(name)}@${scale}x.png`);
  if (bitmap === null) {
    notes.pictures.missing += 1;
    show();
    return;
  }
  if (name.endsWith("-slow")) await new Promise((done) => setTimeout(done, SLOW_MS));
  view.setPicture(name, bitmap);
  bitmap.close();
  notes.pictures.handed += 1;
  show();
};

const image = async (/** @type {string} */ url) => {
  try {
    const res = await fetch(url);
    if (!res.ok) return null;
    return await createImageBitmap(await res.blob());
  } catch {
    return null;
  }
};

const fromHash = () => {
  const [lon, lat, zoom, bearing = 0, tilt = 0] = location.hash.slice(1).split(",").map(Number);
  if (lon === undefined || lat === undefined || zoom === undefined) return;
  if ([lon, lat, zoom, bearing, tilt].every(Number.isFinite)) view.camera = { lon, lat, zoom, bearing, tilt };
};
fromHash();
addEventListener("hashchange", fromHash);
view.borderView = query.get("view");
if (Number.isFinite(light)) view.light = light;
view.pinsFromZoom = pinsFrom;
view.languages = languages;
view.look = look;
view.tiles = tiles;
show();

// Spread over the window at the camera, closer together in the middle.
const colours = ["#ff9e40", "#ff5973", "#66a6ff", "#ffd98c"];
const { lon: middleLon, lat: middleLat, zoom: middleZoom } = view.camera;
const point = 360 / (512 * 2 ** middleZoom);
view.glows = Array.from({ length: Number.parseInt(query.get("glows") ?? "0", 10) || 0 }, (_, i) => {
  const out = (((i * 0.7548776662466927) % 1) ** 0.7 / 2) * point;
  const turn = ((i * 0.5698402909980532) % 1) * 2 * Math.PI;
  return {
    id: `${i}`,
    lon: middleLon + out * Math.cos(turn) * innerWidth,
    lat: Math.min(Math.max(middleLat + out * Math.sin(turn) * innerHeight * Math.cos((middleLat * Math.PI) / 180), -85), 85),
    colour: colours[Math.floor(((i * i * 0.618) % 1) * 4)] ?? "white",
    size: 5 + ((i * 7) % 9),
  };
});

const loadVenues = async () => {
  /** @type {Venues} */
  let data;
  try {
    const res = await fetch(`${venues}venues.json`);
    if (!res.ok) throw new Error(`${res.status} ${res.statusText}`);
    data = await res.json();
  } catch (e) {
    report(`venues ${venues}: ${e instanceof Error ? e.message : e}`);
    return;
  }
  /** @type {Map<string, PinImage>} */
  const images = new Map();
  const loaded = await Promise.all(
    Object.entries(data.images).map(async ([name, { anchor, margin: [top, left, bottom, right] = [0, 0, 0, 0], size }]) => {
      const bitmap = await image(`${venues}images/${encodeURIComponent(name)}@${scale}x.png`);
      if (bitmap === null) report(`venues: image ${name}@${scale}x is missing`);
      return { name, anchor, margin: { top, left, bottom, right }, size, bitmap };
    }),
  );
  for (const { name, anchor, margin, size, bitmap } of loaded) {
    if (bitmap !== null) images.set(name, { image: bitmap, anchorX: anchor[0], anchorY: anchor[1], margin, ...(size === undefined ? {} : { size }) });
  }
  view.images = images;
  for (const { image } of images.values()) image.close();
  view.bubble = data.bubble;
  view.pins = data.pins;
};
void loadVenues();

const stamp = async (/** @type {string} */ url) => {
  try {
    const res = await fetch(url, { method: "HEAD", cache: "no-store" });
    if (!res.ok) return `missing ${res.status}`;
    const h = (/** @type {string} */ name) => res.headers.get(name);
    return h("ETag") ?? `${h("Last-Modified")} ${h("Content-Length")}`;
  } catch {
    return "unreachable";
  }
};
const seen = { look: await stamp(`${look}style.toml`), tiles: await stamp(tiles) };
const watch = async () => {
  const [s, t] = await Promise.all([stamp(`${look}style.toml`), stamp(tiles)]);
  if (s !== seen.look) {
    seen.look = s;
    notes.reports = [];
    view.look = look;
  }
  if (t !== seen.tiles) {
    seen.tiles = t;
    notes.reports = [];
    view.tiles = tiles;
  }
  show();
  setTimeout(watch, 1000);
};
setTimeout(watch, 1000);
