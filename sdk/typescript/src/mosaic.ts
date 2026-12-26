import init, {
  MapViewCore,
  cameraForSight,
  placeAtSight,
  pointOfSight,
  type CoreAccessible,
  type CoreEvent,
  type CoreFetch,
  type CoreJob,
} from "./mosaic_web.js";

export interface Camera {
  lon: number;
  lat: number;
  zoom: number;
  bearing: number;
  tilt?: number;
}

export interface Pin {
  id: string;
  lon: number;
  lat: number;
  image: string;
  picture?: string;
  title?: string;
  // A second text right under the title; none is drawn without a title.
  detail?: string;
  // Draws the title and the detail in the look's quiet colours.
  quiet?: boolean;
  importance: number;
  accessibilityLabel?: string;
  // Drawn this many times its picture's size, about its anchor, 1 when absent; a change animates on the feel's pin curve.
  scale?: number;
  // False keeps it out of bubbles and crowding: it is always drawn on its own, with `image`; true when absent.
  groups?: boolean;
  // Names of smaller images, largest first, for when there are no bubbles and `image` has no room; with none of them free the pin hides.
  smaller?: string[];
}

// A cubic Bezier from (0, 0) to (1, 1), or a spring of mass 1 that takes its own time and ignores a duration.
export type Curve =
  | { kind: "bezier"; x1: number; y1: number; x2: number; y2: number }
  | { kind: "spring"; stiffness: number; damping: number };

export const Curve = {
  // Smoothstep, exactly.
  smooth: { kind: "bezier", x1: 1 / 3, y1: 0, x2: 2 / 3, y2: 1 } as Curve,
};

// The most tilt at a zoom; between stops it runs straight, and past the ends it holds.
export interface TiltStop {
  zoom: number;
  degrees: number;
}

// Every gesture, inertia, camera-move and transition value, set whole; points, seconds, degrees and zoom levels. An absent field keeps its default; 0 turns off what is new.
export interface Feel {
  tapTime?: number;
  tapSlop?: number;
  doubleTapTime?: number;
  doubleTapReach?: number;
  doubleTapZoom?: number;
  doubleTapZoomTime?: number;
  tapTarget?: number;
  panDeceleration?: number;
  flingFrom?: number;
  flingTo?: number;
  flingWindow?: number;
  tiltSlop?: number;
  tiltWait?: number;
  tiltRate?: number;
  turnSlop?: number;
  maxTilt?: TiltStop[];
  wheelZoomRate?: number;
  trackpadZoomRate?: number;
  flySpeed?: number;
  flyCurvature?: number;
  longestMove?: number;
  moveCurve?: Curve;
  labelFade?: number;
  bubbleSlide?: number;
  bubbleHysteresis?: number;
  markerGlide?: number;
  markerGrow?: number;
  pinGrow?: number;
  glowFade?: number;
  transitionCurve?: Curve;
  pinCurve?: Curve;
}

export interface PinImage {
  image: ImageBitmap;
  anchorX: number;
  anchorY: number;
  // Drawn, as a shadow or a glow, but takes no room; none when absent.
  margin?: Padding;
  // Its width in points, drawn from however many pixels it holds; absent: a screen pixel for each.
  size?: number;
}

// `accessibilityLabel` is what assistive technology reads for a bubble, `{count}` replaced by its count; none: the count.
export interface Bubble {
  image: string;
  digits: string[];
  accessibilityLabel?: string;
}

// Degrees; `west` past `east` crosses the date line.
export interface Bounds {
  west: number;
  south: number;
  east: number;
  north: number;
}

// A box covering what is on screen, and whether the whole globe shows; a pole in view reaches ±90 all round.
export interface Region {
  bounds: Bounds;
  whole: boolean;
}

export type Cause = "person" | "app";

export interface CameraMove {
  camera: Camera;
  region: Region;
  cause: Cause;
  settled: boolean;
}

export interface Place {
  lon: number;
  lat: number;
}

export interface ScreenPoint {
  x: number;
  y: number;
}

export interface Padding {
  top: number;
  left: number;
  bottom: number;
  right: number;
}

// Colours are CSS colours and keep their alpha; a circle's radius is in metres and its outline width in points.
export type MarkerShape =
  | { kind: "image"; name: string }
  | { kind: "model"; name: string }
  | { kind: "circle"; radius: number; fill: string; outline: string; outlineWidth: number };

export type MarkerUnit = "points" | "metres";

// `size`: width of an image or widest side of a model in `unit`, absent: its own (metres lie on the ground, points face the screen); `heading` degrees clockwise from north, absent: it turns with the camera, so an image in points stays upright; `glides`: a glide of the feel's marker glide to a new place.
export interface Marker {
  id: string;
  lon: number;
  lat: number;
  shape: MarkerShape;
  size?: number;
  unit?: MarkerUnit;
  heading?: number;
  glides?: boolean;
  accessibilityLabel?: string;
}

// A small point of light that faces the screen; where glows overlap they are stronger. `colour`: a CSS colour; `size`: its width in points, times the map's glow scale; `brightness`: 0 to 1, absent: 1, a change fades over the feel's glow fade.
export interface Glow {
  id: string;
  lon: number;
  lat: number;
  colour: string;
  size: number;
  brightness?: number;
}

// Times a glow's size at a camera zoom; between stops it runs straight, and past the ends it holds.
export interface GlowStop {
  zoom: number;
  scale: number;
}

// One source's credit, from the archive: its text and an https link.
export interface Credit {
  text: string;
  link: string;
}

export type ReportKind = "tiles" | "look" | "view" | "languages" | "camera" | "pins" | "markers" | "glows" | "gpu" | "map";

interface ImageColumns {
  names: Uint8Array;
  nameEnds: Uint32Array;
  sizes: Uint32Array;
  anchors: Float32Array;
  margins: Float32Array;
  widths: Float32Array;
  pixels: Uint8Array;
}

// A Worker that decodes tiles and models, and the cores of its jobs still to be answered, oldest first.
interface Decoder {
  worker: Worker;
  cores: MapViewCore[];
}

interface GestureLike {
  clientX: number;
  clientY: number;
  scale: number;
  rotation: number;
}

const PIN_TAP = 1;
const MAP_TAP = 2;
const CAMERA = 3;
const REPORT = 4;
const PICTURE_WANTED = 5;
const LOST = 6;
const MARKER_TAP = 7;
const LINE_POINTS = 16;
const MARKER_NUMBERS = 9;
const GLOW_NUMBERS = 5;
const FEEL: Required<Feel> = {
  tapTime: 0.3,
  tapSlop: 8,
  doubleTapTime: 0.3,
  doubleTapReach: 24,
  doubleTapZoom: 1,
  doubleTapZoomTime: 0.25,
  tapTarget: 44,
  panDeceleration: 0.998,
  flingFrom: 100,
  flingTo: 10,
  flingWindow: 0.05,
  tiltSlop: 8,
  tiltWait: 0.12,
  tiltRate: 0.3,
  turnSlop: 15,
  maxTilt: [
    { zoom: 4, degrees: 0 },
    { zoom: 10, degrees: 40 },
    { zoom: 16, degrees: 60 },
  ],
  wheelZoomRate: 1 / 450,
  trackpadZoomRate: 1 / 100,
  flySpeed: 1.2,
  flyCurvature: Math.SQRT2,
  longestMove: 4,
  moveCurve: Curve.smooth,
  labelFade: 0.25,
  bubbleSlide: 0.25,
  bubbleHysteresis: 0.6,
  markerGlide: 1,
  markerGrow: 0,
  pinGrow: 0,
  glowFade: 0.25,
  transitionCurve: Curve.smooth,
  pinCurve: Curve.smooth,
};
const LOSS_WINDOW = 60;
const MOST_LOSSES = 3;
const WORKERS = 2;

let compiled: Promise<WebAssembly.Module> | undefined;
let loaded: Promise<unknown> | undefined;
let ready = false;
const encoder = new TextEncoder();

export class MapView {
  onPinTap: ((id: string) => void) | null = null;
  onMarkerTap: ((id: string) => void) | null = null;
  onMapTap: ((lon: number, lat: number) => void) | null = null;
  onCameraMove: ((move: CameraMove) => void) | null = null;
  onPictureWanted: ((name: string) => void) | null = null;
  onCredits: ((credits: Credit[]) => void) | null = null;
  onReport: ((kind: ReportKind, message: string) => void) | null = null;

  readonly #canvas: HTMLCanvasElement;
  readonly #touchAction: string;
  readonly #stop = new AbortController();
  readonly #resizes: ResizeObserver;
  readonly #down = new Set<number>();
  readonly #fetching = new Map<number, AbortController>();
  readonly #overlay: HTMLDivElement;
  readonly #buttons = new Map<string, HTMLButtonElement>();
  readonly #items = new Map<string, CoreAccessible>();
  #accessibilityLabel = "";
  #credits: Credit[] = [];
  #core: MapViewCore | null = null;
  #backend = "";
  #starting = false;
  #failedSize: [number, number, number] | null = null;
  #contextLost = false;
  #destroyed = false;
  #losses: number[] = [];
  #resting = false;
  #rebuild = 0;
  #paused: boolean;
  #frame = 0;
  #wake = 0;
  #resized = true;
  #size: [number, number, number] = [0, 0, 0];
  #scratch: OffscreenCanvasRenderingContext2D | null = null;
  #decoders: Decoder[] = [];
  #decoding: AbortController | null = null;

  #tiles: string | null = null;
  #tilesUrl: string | null = null;
  #look: string | null = null;
  #lookUrl: string | null = null;
  #borderView: string | null = null;
  #light = 1;
  #ground: string | null = null;
  #camera: Camera | null = null;
  #interactive = true;
  #rotates = true;
  #tilts = true;
  #minZoom = 0;
  #maxZoom = 22;
  #cameraBounds: Bounds | null = null;
  #feel: Feel = {};
  #images = new Map<string, PinImage>();
  #imagePixels = new Map<string, { image: ImageBitmap; pixels: Uint8Array }>();
  #imageColumns: ImageColumns | null = null;
  #pins: Pin[] = [];
  #markers: Marker[] = [];
  #glows: Glow[] = [];
  #glowScale: GlowStop[] = [];
  #models = new Map<string, Uint8Array>();
  #bubble: Bubble | null = null;
  #pinsFromZoom = 0;
  #placedShadowsFrom: number | undefined = undefined;
  #raisedTriangleLimit = 2_000_000;
  #languages: string[] = [];

  constructor(canvas: HTMLCanvasElement) {
    this.#canvas = canvas;
    this.#overlay = document.createElement("div");
    this.#overlay.setAttribute("role", "group");
    Object.assign(this.#overlay.style, { position: "absolute", pointerEvents: "none", overflow: "hidden" });
    this.#touchAction = canvas.style.touchAction;
    canvas.style.touchAction = "none";
    this.#listen();
    this.#watchScale();
    this.#resizes = new ResizeObserver(() => this.#sized());
    this.#resizes.observe(canvas);
    this.#paused = this.#hidden();
    void this.#start();
  }

  // What the device gave: "webgpu" or "webgl2"; empty until the GPU is ready.
  get backend(): string {
    return this.#backend;
  }

  get tiles(): string | null {
    return this.#tiles;
  }

  set tiles(url: string | null) {
    this.#tiles = url;
    this.#tilesUrl = url === null ? null : this.#absolute(url, "tiles");
    if (this.#resting) this.#tryAgain();
    else this.#core?.setTiles(this.#tilesUrl);
    this.#request();
  }

  get look(): string | null {
    return this.#look;
  }

  set look(url: string | null) {
    this.#look = url;
    this.#lookUrl = url === null ? null : this.#absolute(url, "look");
    if (this.#resting) this.#tryAgain();
    else this.#core?.setLook(this.#lookUrl);
    this.#request();
  }

  get borderView(): string | null {
    return this.#borderView;
  }

  set borderView(country: string | null) {
    this.#borderView = country;
    this.#core?.setBorderView(country);
    this.#request();
  }

  // A CSS colour, shown until the look has loaded, then where no tile has come yet; until set, black and then the look's globe.
  get ground(): string {
    return this.#ground ?? "black";
  }

  set ground(colour: string) {
    this.#ground = colour;
    this.#canvas.style.backgroundColor = colour;
    this.#sendGround();
  }

  get light(): number {
    return this.#light;
  }

  set light(light: number) {
    this.#light = light;
    this.#core?.setLight(light);
    this.#request();
  }

  get camera(): Camera {
    const core = this.#core;
    if (core === null) return { ...(this.#camera ?? { lon: 0, lat: 0, zoom: 0, bearing: 0, tilt: 0 }) };
    const [lon = 0, lat = 0, zoom = 0, bearing = 0, tilt = 0] = core.camera();
    return { lon, lat, zoom, bearing, tilt };
  }

  set camera(camera: Camera) {
    this.#camera = { ...camera };
    this.#core?.setCamera(camera.lon, camera.lat, camera.zoom, camera.bearing, camera.tilt ?? 0);
    this.#request();
  }

  // `duration` in seconds, at most the feel's longest move; 0 moves at once; none takes a time from the distance. `curve` for this move, none: the feel's move curve.
  flyTo(camera: Camera, duration?: number, curve?: Curve): void {
    const core = this.#core;
    const shape = new Float64Array(curve === undefined ? [] : curveNumbers(curve));
    if (core === null) this.#camera = { ...camera };
    else core.flyTo(camera.lon, camera.lat, camera.zoom, camera.bearing, camera.tilt ?? 0, duration, shape);
    this.#request();
  }

  // Every gesture, inertia, camera-move and transition value, set whole; one that is not valid is reported and the one before kept.
  get feel(): Feel {
    return { ...this.#feel };
  }

  set feel(feel: Feel) {
    this.#feel = { ...feel };
    this.#sendFeel();
  }

  get interactive(): boolean {
    return this.#interactive;
  }

  set interactive(on: boolean) {
    this.#interactive = on;
    this.#core?.setInteractive(on);
  }

  get rotates(): boolean {
    return this.#rotates;
  }

  set rotates(on: boolean) {
    this.#rotates = on;
    this.#core?.setRotates(on);
  }

  get tilts(): boolean {
    return this.#tilts;
  }

  set tilts(on: boolean) {
    this.#tilts = on;
    this.#core?.setTilts(on);
  }

  get minZoom(): number {
    return this.#minZoom;
  }

  set minZoom(zoom: number) {
    this.#minZoom = zoom;
    this.#sendLimits();
  }

  get maxZoom(): number {
    return this.#maxZoom;
  }

  set maxZoom(zoom: number) {
    this.#maxZoom = zoom;
    this.#sendLimits();
  }

  get cameraBounds(): Bounds | null {
    return this.#cameraBounds;
  }

  set cameraBounds(bounds: Bounds | null) {
    this.#cameraBounds = bounds;
    this.#sendLimits();
  }

  // In points from the top left, with the camera the map draws with; null off the globe or before the view has a size.
  placeAt(x: number, y: number): Place | null {
    const core = this.#core;
    const sight = core === null ? this.#sight() : null;
    const at = core !== null ? core.placeAt(x, y) : sight !== null ? placeAtSight(sight, x, y) : undefined;
    return at === undefined || at[0] === undefined || at[1] === undefined ? null : { lon: at[0], lat: at[1] };
  }

  // In points from the top left; null out of sight, or before the view has a size and the module has loaded.
  pointOf(lon: number, lat: number): ScreenPoint | null {
    const core = this.#core;
    const sight = core === null ? this.#sight() : null;
    const at = core !== null ? core.pointOf(lon, lat) : sight !== null ? pointOfSight(sight, lon, lat) : undefined;
    return at === undefined || at[0] === undefined || at[1] === undefined ? null : { x: at[0], y: at[1] };
  }

  // The camera that shows the box or places inside the view less `padding`, at the current bearing and tilt unless given; moves nothing.
  cameraFor(target: Bounds | Place[], padding?: Padding, bearing?: number, tilt?: number): Camera | null {
    const core = this.#core;
    const sight = core === null ? this.#sight() : null;
    if (core === null && sight === null) return null;
    const places = Array.isArray(target) ? new Float64Array(target.flatMap((p) => [p.lon, p.lat])) : new Float64Array(0);
    const bounds = Array.isArray(target)
      ? new Float64Array(0)
      : new Float64Array([target.west, target.south, target.east, target.north]);
    const p = padding ?? { top: 0, left: 0, bottom: 0, right: 0 };
    const pad = new Float64Array([p.top, p.left, p.bottom, p.right]);
    const c =
      core !== null
        ? core.cameraFor(places, bounds, pad, bearing, tilt)
        : sight !== null
          ? cameraForSight(sight, places, bounds, pad, bearing, tilt)
          : undefined;
    if (c === undefined) return null;
    const [lon = 0, lat = 0, zoom = 0, b = 0, t = 0] = c;
    return { lon, lat, zoom, bearing: b, tilt: t };
  }

  get images(): Map<string, PinImage> {
    return this.#images;
  }

  set images(images: Map<string, PinImage>) {
    this.#images = images;
    const columns = this.#imageColumnsOf(images);
    if (columns === null) return;
    this.#imageColumns = columns;
    this.#sendImages();
  }

  get pins(): Pin[] {
    return this.#pins;
  }

  set pins(pins: Pin[]) {
    this.#pins = pins;
    this.#sendPins();
  }

  get markers(): Marker[] {
    return this.#markers;
  }

  set markers(markers: Marker[]) {
    this.#markers = markers;
    this.#sendMarkers();
  }

  // Drawn over the ground, under labels, pins and markers.
  get glows(): Glow[] {
    return this.#glows;
  }

  set glows(glows: Glow[]) {
    this.#glows = glows;
    this.#sendGlows();
  }

  // Times every glow's size by the camera's zoom; empty: 1.
  get glowScale(): GlowStop[] {
    return this.#glowScale;
  }

  set glowScale(stops: GlowStop[]) {
    this.#glowScale = stops;
    this.#sendGlowScale();
  }

  // Binary glTF files by name, for model markers.
  get models(): Map<string, Uint8Array> {
    return this.#models;
  }

  set models(models: Map<string, Uint8Array>) {
    this.#models = models;
    this.#sendModels();
  }

  get bubble(): Bubble | null {
    return this.#bubble;
  }

  set bubble(bubble: Bubble | null) {
    this.#bubble = bubble;
    this.#sendBubble();
  }

  get pinsFromZoom(): number {
    return this.#pinsFromZoom;
  }

  set pinsFromZoom(zoom: number) {
    this.#pinsFromZoom = zoom;
    this.#core?.setPinsFromZoom(zoom);
    this.#request();
  }

  // The zoom at placed models (trees) from which they cast shadows, 0 to 24; undefined takes the look's.
  get placedShadowsFrom(): number | undefined {
    return this.#placedShadowsFrom;
  }

  set placedShadowsFrom(zoom: number | undefined) {
    this.#placedShadowsFrom = zoom;
    this.#core?.setPlacedShadowsFrom(zoom);
    this.#request();
  }

  // The most triangles a frame draws of the tiles' raised layers, nearest first; a whole number from 0 to 2³² − 1.
  get raisedTriangleLimit(): number {
    return this.#raisedTriangleLimit;
  }

  set raisedTriangleLimit(limit: number) {
    this.#raisedTriangleLimit = limit;
    this.#sendRaisedTriangleLimit();
    this.#request();
  }

  get languages(): string[] {
    return this.#languages;
  }

  set languages(languages: string[]) {
    this.#languages = languages;
    this.#sendLanguages();
  }

  // Hands over one own picture at once; the map keeps it only while it has room, and asks again when it needs it.
  setPicture(name: string, image: ImageBitmap): void {
    const core = this.#core;
    if (core === null) return;
    const pixels = this.#pixelsOf(image);
    if (pixels === null) {
      this.#report("pins", `picture ${name}: the image cannot be read`);
      return;
    }
    core.setPicture(name, image.width, image.height, pixels);
    this.#request();
  }

  // The archive's credits, one per source its bake used; empty until it arrives.
  get credits(): Credit[] {
    return this.#credits;
  }

  // What assistive technology reads for the map as a whole.
  get accessibilityLabel(): string {
    return this.#accessibilityLabel;
  }

  set accessibilityLabel(label: string) {
    this.#accessibilityLabel = label;
    this.#overlay.setAttribute("aria-label", label);
  }

  destroy(): void {
    if (this.#destroyed) return;
    this.#destroyed = true;
    clearTimeout(this.#rebuild);
    this.#rebuild = 0;
    this.#stop.abort();
    this.#resizes.disconnect();
    this.#drop();
    this.#stopDecoders();
    this.#canvas.style.touchAction = this.#touchAction;
    this.#overlay.remove();
  }

  async #start(): Promise<void> {
    const size = this.#measure();
    this.#canvas.width = size[0];
    this.#canvas.height = size[1];
    this.#starting = true;
    let core: MapViewCore;
    let kind: ReportKind = "map";
    try {
      const module = await (compiled ??= compile());
      if (this.#destroyed) throw new Error("the view is destroyed");
      await Promise.all([
        (loaded ??= init({ module_or_path: module }).then(() => {
          ready = true;
        })),
        this.#startDecoders(module),
      ]);
      if (this.#destroyed) throw new Error("the view is destroyed");
      kind = "gpu";
      core = await MapViewCore.create(this.#canvas);
    } catch (e) {
      if (kind === "map") this.#stopDecoders();
      this.#starting = false;
      this.#failedSize = size;
      if (!this.#destroyed && !this.#resting) this.#report(kind, `map: ${message(e)}`);
      return;
    }
    this.#starting = false;
    this.#failedSize = null;
    if (this.#destroyed || this.#contextLost || this.#resting || this.#decoders.length === 0) {
      core.free();
      return;
    }
    this.#core = core;
    this.#backend = core.backend();
    this.#size = [0, 0, 0];
    core.setTiles(this.#tilesUrl);
    core.setLook(this.#lookUrl);
    core.setBorderView(this.#borderView);
    core.setLight(this.#light);
    this.#sendGround();
    core.setInteractive(this.#interactive);
    core.setRotates(this.#rotates);
    core.setTilts(this.#tilts);
    this.#sendFeel();
    this.#sendLimits();
    const camera = this.#camera;
    if (camera !== null) core.setCamera(camera.lon, camera.lat, camera.zoom, camera.bearing, camera.tilt ?? 0);
    core.setPinsFromZoom(this.#pinsFromZoom);
    core.setPlacedShadowsFrom(this.#placedShadowsFrom);
    this.#sendRaisedTriangleLimit();
    this.#sendLanguages();
    this.#sendImages();
    this.#sendBubble();
    this.#sendPins();
    this.#sendModels();
    this.#sendMarkers();
    this.#sendGlowScale();
    this.#sendGlows();
    this.#sized();
  }

  // Resolves once every Worker has its module; rejects when one cannot start.
  #startDecoders(module: WebAssembly.Module): Promise<unknown> {
    if (this.#decoders.length > 0) return Promise.resolve();
    this.#stopDecoders();
    const decoding = new AbortController();
    this.#decoding = decoding;
    const { signal } = decoding;
    for (let i = 0; i < WORKERS; i++) {
      this.#decoders.push({ worker: new Worker(new URL("./decode.js", import.meta.url), { type: "module" }), cores: [] });
    }
    return Promise.all(
      this.#decoders.map(
        (d) =>
          new Promise<void>((resolve, reject) => {
            let started = false;
            signal.addEventListener("abort", () => reject(new Error("the decoding workers are stopped")), { once: true });
            d.worker.addEventListener(
              "message",
              (e: MessageEvent<Uint8Array | null>) => {
                if (e.data !== null) this.#decoded(d, e.data);
                else {
                  started = true;
                  resolve();
                }
              },
              { signal },
            );
            d.worker.addEventListener(
              "error",
              (e) => {
                e.preventDefault();
                const why = e instanceof ErrorEvent ? e.message : "its script cannot load";
                if (started) this.#decoderFailed(why);
                else reject(new Error(`a decoding worker cannot start: ${why}`));
              },
              { signal },
            );
            d.worker.addEventListener("messageerror", () => this.#decoderFailed("its answer cannot be read"), { signal });
            d.worker.postMessage(module);
          }),
      ),
    );
  }

  #stopDecoders(): void {
    this.#decoding?.abort();
    this.#decoding = null;
    for (const d of this.#decoders) d.worker.terminate();
    this.#decoders = [];
  }

  #decoderFailed(why: string): void {
    this.#stopDecoders();
    this.#report("map", `map: a decoding worker failed: ${why}`);
    this.#lost();
  }

  #post(core: MapViewCore, { bytes, all }: CoreJob): void {
    if (all) {
      for (const d of this.#decoders) d.worker.postMessage(bytes);
      return;
    }
    const d = this.#decoders.reduce<Decoder | undefined>((a, b) => (a === undefined || b.cores.length < a.cores.length ? b : a), undefined);
    if (d === undefined) return;
    d.cores.push(core);
    d.worker.postMessage(bytes, [bytes.buffer]);
  }

  #decoded(d: Decoder, bytes: Uint8Array): void {
    const core = d.cores.shift();
    if (core === undefined || core !== this.#core) return;
    core.done(bytes);
    this.#request();
  }

  #drop(): void {
    const core = this.#core;
    if (core === null) return;
    this.#camera = this.camera;
    this.#halt();
    for (const fetching of this.#fetching.values()) fetching.abort();
    this.#fetching.clear();
    this.#core = null;
    this.#backend = "";
    this.#accessibles([]);
    core.free();
  }

  #accessibles(list: CoreAccessible[]): void {
    const canvas = this.#canvas;
    const overlay = this.#overlay;
    if (overlay.parentNode !== canvas.parentNode && canvas.parentNode !== null) canvas.after(overlay);
    Object.assign(overlay.style, {
      left: `${canvas.offsetLeft}px`,
      top: `${canvas.offsetTop}px`,
      width: `${canvas.offsetWidth}px`,
      height: `${canvas.offsetHeight}px`,
    });
    const ordered: HTMLButtonElement[] = [];
    this.#items.clear();
    for (const a of list) {
      const key = `${a.kind} ${a.id}`;
      this.#items.set(key, a);
      let button = this.#buttons.get(key);
      if (button === undefined) {
        button = document.createElement("button");
        button.type = "button";
        Object.assign(button.style, { position: "absolute", background: "none", border: "0", padding: "0", color: "transparent" });
        button.dataset.testid = a.id;
        button.addEventListener("click", () => {
          const now = this.#items.get(key);
          if (now !== undefined) this.#activate(now);
        });
        this.#buttons.set(key, button);
      }
      button.setAttribute("aria-label", a.label);
      const [x0 = 0, y0 = 0, x1 = 0, y1 = 0] = a.rect;
      Object.assign(button.style, { left: `${x0}px`, top: `${y0}px`, width: `${x1 - x0}px`, height: `${y1 - y0}px` });
      ordered.push(button);
    }
    for (const [key, button] of this.#buttons) {
      if (this.#items.has(key)) continue;
      button.remove();
      this.#buttons.delete(key);
    }
    if (ordered.every((b, i) => overlay.children[i] === b)) return;
    // A button that is moved loses the focus, so the others are placed around the focused one.
    const { activeElement } = overlay.getRootNode() as Document | ShadowRoot;
    const at = ordered.findIndex((b) => b === activeElement);
    const focused = ordered[at];
    if (focused === undefined) {
      overlay.replaceChildren(...ordered);
      return;
    }
    focused.before(...ordered.slice(0, at));
    focused.after(...ordered.slice(at + 1));
  }

  #activate(a: CoreAccessible): void {
    if (a.kind === 0) this.onPinTap?.(a.id);
    else if (a.kind === 2) this.onMarkerTap?.(a.id);
    else {
      this.#core?.openBubble(a.lon, a.lat, a.zoom);
      this.#request();
    }
  }

  #restart(): void {
    this.#drop();
    if (!this.#destroyed && !this.#contextLost && !this.#starting) void this.#start();
  }

  #lost(): void {
    this.#drop();
    const now = performance.now() / 1000;
    this.#losses = [...this.#losses.filter((t) => now - t < LOSS_WINDOW), now];
    this.#resting = true;
    const count = this.#losses.length;
    if (count >= MOST_LOSSES) {
      this.#report(
        "gpu",
        `gpu: the device was lost ${count} times within a minute, so the map stops until tiles or look is set again or the view comes back to the page`,
      );
      return;
    }
    this.#rebuild = setTimeout(() => {
      this.#rebuild = 0;
      this.#resting = false;
      this.#restart();
    }, 1000 * 2 ** (count - 1));
  }

  #tryAgain(): void {
    if (!this.#resting || this.#rebuild !== 0 || this.#destroyed) return;
    this.#losses = [];
    this.#resting = false;
    this.#restart();
  }

  #sight(): Float64Array | null {
    const rect = this.#canvas.getBoundingClientRect();
    if (!ready || rect.width === 0 || rect.height === 0) return null;
    const [width, height, scale] = this.#measure();
    const c = this.#camera ?? { lon: 0, lat: 0, zoom: 0, bearing: 0, tilt: 0 };
    const b = this.#cameraBounds;
    return new Float64Array([
      c.lon,
      c.lat,
      c.zoom,
      c.bearing,
      c.tilt ?? 0,
      this.#minZoom,
      this.#maxZoom,
      b?.west ?? NaN,
      b?.south ?? 0,
      b?.east ?? 0,
      b?.north ?? 0,
      width,
      height,
      scale,
      ...this.#feelNumbers(),
    ]);
  }

  #sendLimits(): void {
    const core = this.#core;
    if (core === null) return;
    const b = this.#cameraBounds;
    const bounds = b === null ? new Float64Array(0) : new Float64Array([b.west, b.south, b.east, b.north]);
    core.setLimits(this.#minZoom, this.#maxZoom, bounds);
    this.#request();
  }

  #sendFeel(): void {
    const core = this.#core;
    if (core === null) return;
    core.setFeel(new Float64Array(this.#feelNumbers()));
    this.#request();
  }

  // The feel in the order the core reads.
  #feelNumbers(): number[] {
    const f: Required<Feel> = { ...FEEL, ...this.#feel };
    return [
      f.tapTime,
      f.tapSlop,
      f.doubleTapTime,
      f.doubleTapReach,
      f.doubleTapZoom,
      f.doubleTapZoomTime,
      f.tapTarget,
      f.panDeceleration,
      f.flingFrom,
      f.flingTo,
      f.flingWindow,
      f.tiltSlop,
      f.tiltWait,
      f.tiltRate,
      f.turnSlop,
      f.maxTilt.length,
      ...f.maxTilt.flatMap((s) => [s.zoom, s.degrees]),
      f.wheelZoomRate,
      f.trackpadZoomRate,
      f.flySpeed,
      f.flyCurvature,
      f.longestMove,
      ...curveNumbers(f.moveCurve),
      f.labelFade,
      f.bubbleSlide,
      f.bubbleHysteresis,
      f.markerGlide,
      f.markerGrow,
      f.pinGrow,
      f.glowFade,
      ...curveNumbers(f.transitionCurve),
      ...curveNumbers(f.pinCurve),
    ];
  }

  #sendRaisedTriangleLimit(): void {
    const core = this.#core;
    if (core === null) return;
    const limit = this.#raisedTriangleLimit;
    if (!Number.isInteger(limit) || limit < 0 || limit > 0xffffffff) {
      this.#report("map", `map: the raised triangle limit ${limit} is not a whole number from 0 to ${0xffffffff}, so the one before is kept`);
      return;
    }
    core.setRaisedTriangleLimit(limit);
  }

  #sendLanguages(): void {
    const core = this.#core;
    if (core === null) return;
    core.setLanguages(...strings(this.#languages));
    this.#request();
  }

  #sendImages(): void {
    const core = this.#core;
    const c = this.#imageColumns;
    if (core === null || c === null) return;
    core.setImages(c.names, c.nameEnds, c.sizes, c.anchors, c.margins, c.widths, c.pixels);
    this.#request();
  }

  #sendPins(): void {
    const core = this.#core;
    if (core === null) return;
    const pins = this.#pins;
    const lon = new Float64Array(pins.length);
    const lat = new Float64Array(pins.length);
    const importance = new Float32Array(pins.length);
    const scales = new Float32Array(pins.length);
    const flags = new Uint8Array(pins.length);
    pins.forEach((pin, i) => {
      lon[i] = pin.lon;
      lat[i] = pin.lat;
      importance[i] = pin.importance;
      scales[i] = pin.scale ?? 1;
      flags[i] = (pin.groups === false ? 0 : 1) | (pin.quiet === true ? 2 : 0);
    });
    const [ids, idEnds] = strings(pins.map((p) => p.id));
    const [images, imageEnds] = strings(pins.map((p) => p.image));
    const [pictures, pictureEnds] = strings(pins.map((p) => p.picture ?? ""));
    const [titles, titleEnds] = strings(pins.map((p) => p.title ?? ""));
    const [details, detailEnds] = strings(pins.map((p) => p.detail ?? ""));
    const [labels, labelEnds] = strings(pins.map((p) => p.accessibilityLabel ?? ""));
    const [smaller, smallerEnds] = strings(pins.flatMap((p) => p.smaller ?? []));
    const smallerCounts = Uint32Array.from(pins, (p) => p.smaller?.length ?? 0);
    core.setPins(
      ids,
      idEnds,
      lon,
      lat,
      images,
      imageEnds,
      pictures,
      pictureEnds,
      titles,
      titleEnds,
      details,
      detailEnds,
      importance,
      scales,
      flags,
      labels,
      labelEnds,
      smaller,
      smallerEnds,
      smallerCounts,
    );
    this.#request();
  }

  #sendMarkers(): void {
    const core = this.#core;
    if (core === null) return;
    const markers = this.#markers;
    const numbers = new Float64Array(markers.length * MARKER_NUMBERS);
    for (const [i, m] of markers.entries()) {
      const s = m.shape;
      const kind = s.kind === "image" ? 0 : s.kind === "model" ? 1 : 2;
      const flags = kind | (m.unit === "metres" ? 4 : 0) | (m.glides === true ? 8 : 0);
      let circle = [0, 0, 0, 0];
      if (s.kind === "circle") {
        const fill = this.#rgba(s.fill);
        const outline = this.#rgba(s.outline);
        if (fill === null || outline === null) {
          this.#report("markers", `markers: ${JSON.stringify(m.id)}: ${s.fill} or ${s.outline} is not a CSS colour`);
          return;
        }
        circle = [s.radius, s.outlineWidth, fill, outline];
      }
      numbers.set([m.lon, m.lat, m.size ?? NaN, m.heading ?? NaN, ...circle, flags], i * MARKER_NUMBERS);
    }
    const [ids, idEnds] = strings(markers.map((m) => m.id));
    const [names, nameEnds] = strings(markers.map((m) => (m.shape.kind === "circle" ? "" : m.shape.name)));
    const [labels, labelEnds] = strings(markers.map((m) => m.accessibilityLabel ?? ""));
    core.setMarkers(ids, idEnds, names, nameEnds, labels, labelEnds, numbers);
    this.#request();
  }

  #sendGround(): void {
    const core = this.#core;
    if (core === null || this.#ground === null) return;
    const colour = this.#rgba(this.#ground);
    if (colour === null) {
      this.#report("map", `map: the ground ${this.#ground} is not a CSS colour, so the one before is kept`);
      return;
    }
    core.setGround(colour);
    this.#request();
  }

  #sendGlows(): void {
    const core = this.#core;
    if (core === null) return;
    const glows = this.#glows;
    const numbers = new Float64Array(glows.length * GLOW_NUMBERS);
    const colours = new Map<string, number | null>();
    for (const [i, g] of glows.entries()) {
      let colour = colours.get(g.colour);
      if (colour === undefined) {
        colour = this.#rgba(g.colour);
        colours.set(g.colour, colour);
      }
      if (colour === null) {
        this.#report("glows", `glows: ${JSON.stringify(g.id)}: ${g.colour} is not a CSS colour`);
        return;
      }
      numbers.set([g.lon, g.lat, g.size, g.brightness ?? 1, colour], i * GLOW_NUMBERS);
    }
    core.setGlows(...strings(glows.map((g) => g.id)), numbers);
    this.#request();
  }

  #sendGlowScale(): void {
    const core = this.#core;
    if (core === null) return;
    core.setGlowScale(new Float64Array(this.#glowScale.flatMap((s) => [s.zoom, s.scale])));
    this.#request();
  }

  #sendModels(): void {
    const core = this.#core;
    if (core === null) return;
    const files = [...this.#models.values()];
    const bytes = new Uint8Array(files.reduce((n, f) => n + f.length, 0));
    const ends = new Uint32Array(files.length);
    files.reduce((at, f, i) => {
      bytes.set(f, at);
      ends[i] = at + f.length;
      return at + f.length;
    }, 0);
    const [names, nameEnds] = strings([...this.#models.keys()]);
    core.setMarkerModels(names, nameEnds, bytes, ends);
    this.#request();
  }

  #sendBubble(): void {
    const core = this.#core;
    if (core === null) return;
    const bubble = this.#bubble;
    const [digits, digitEnds] = strings(bubble?.digits ?? []);
    core.setBubble(bubble?.image ?? "", digits, digitEnds, bubble?.accessibilityLabel ?? "");
    this.#request();
  }

  #imageColumnsOf(images: Map<string, PinImage>): ImageColumns | null {
    const sizes = new Uint32Array(images.size * 2);
    const anchors = new Float32Array(images.size * 2);
    const margins = new Float32Array(images.size * 4);
    const widths = new Float32Array(images.size).fill(NaN);
    const all: Uint8Array[] = [];
    let i = 0;
    const next = new Map<string, { image: ImageBitmap; pixels: Uint8Array }>();
    for (const [name, { image, anchorX, anchorY, margin, size }] of images) {
      const held = this.#imagePixels.get(name);
      const pixels = held?.image === image ? held.pixels : this.#pixelsOf(image);
      if (pixels === null) {
        this.#report("pins", `images: ${name} cannot be read`);
        return null;
      }
      next.set(name, { image, pixels });
      all.push(pixels);
      sizes.set([image.width, image.height], i * 2);
      anchors.set([anchorX, anchorY], i * 2);
      if (margin !== undefined) margins.set([margin.top, margin.left, margin.bottom, margin.right], i * 4);
      if (size !== undefined) widths[i] = size;
      i += 1;
    }
    const pixels = new Uint8Array(all.reduce((n, p) => n + p.length, 0));
    all.reduce((at, p) => {
      pixels.set(p, at);
      return at + p.length;
    }, 0);
    this.#imagePixels = next;
    const [names, nameEnds] = strings([...images.keys()]);
    return { names, nameEnds, sizes, anchors, margins, widths, pixels };
  }

  #rgba(colour: string): number | null {
    if (!CSS.supports("color", colour)) return null;
    try {
      this.#scratch ??= new OffscreenCanvas(1, 1).getContext("2d", { willReadFrequently: true });
      const scratch = this.#scratch;
      if (scratch === null) return null;
      scratch.canvas.width = 1;
      scratch.canvas.height = 1;
      scratch.globalCompositeOperation = "copy";
      scratch.fillStyle = colour;
      scratch.fillRect(0, 0, 1, 1);
      scratch.globalCompositeOperation = "source-over";
      const [r = 0, g = 0, b = 0, a = 0] = scratch.getImageData(0, 0, 1, 1, { colorSpace: "srgb" }).data;
      return ((r << 24) | (g << 16) | (b << 8) | a) >>> 0;
    } catch {
      return null;
    }
  }

  #pixelsOf(image: ImageBitmap): Uint8Array | null {
    const { width, height } = image;
    if (width === 0 || height === 0) return null;
    try {
      this.#scratch ??= new OffscreenCanvas(1, 1).getContext("2d", { willReadFrequently: true });
      const scratch = this.#scratch;
      if (scratch === null) return null;
      if (scratch.canvas.width !== width || scratch.canvas.height !== height) {
        scratch.canvas.width = width;
        scratch.canvas.height = height;
      }
      scratch.clearRect(0, 0, width, height);
      scratch.drawImage(image, 0, 0);
      const data = scratch.getImageData(0, 0, width, height, { colorSpace: "srgb" }).data;
      return new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
    } catch {
      return null;
    }
  }

  #run(core: MapViewCore, { id, url, range, fresh, ifRange }: CoreFetch): void {
    const fetching = new AbortController();
    const signal = fetching.signal;
    this.#fetching.set(id, fetching);
    const headers: Record<string, string> = {};
    if (range !== null) headers.Range = `bytes=${range.offset}-${range.offset + range.len - 1}`;
    if (ifRange !== null) headers["If-Range"] = ifRange;
    const finish = (answer: () => void): void => {
      if (signal.aborted || this.#core !== core) return;
      this.#fetching.delete(id);
      answer();
      this.#request();
    };
    void (async () => {
      try {
        const res = await fetch(url, { headers, signal, cache: fresh ? "no-cache" : "default" });
        if (range !== null && res.status === 200) {
          void res.body?.cancel();
          finish(() => core.whole(id));
        } else if (!res.ok) {
          void res.body?.cancel();
          const lasting = res.status >= 400 && res.status < 500 && res.status !== 408 && res.status !== 429;
          const why = `${res.status} ${res.statusText}`.trim();
          if (res.status === 404) finish(() => core.missing(id, why));
          else finish(() => core.fail(id, !lasting, why));
        } else {
          const bytes = new Uint8Array(await res.arrayBuffer());
          const tag = res.headers.get("ETag");
          finish(() => core.deliver(id, bytes, tag));
        }
      } catch (e) {
        finish(() => core.fail(id, true, message(e)));
      }
    })();
  }

  #request(): void {
    if (this.#frame !== 0 || this.#core === null || this.#paused) return;
    this.#frame = requestAnimationFrame((time) => this.#tick(time));
  }

  #halt(): void {
    if (this.#frame !== 0) cancelAnimationFrame(this.#frame);
    this.#frame = 0;
    clearTimeout(this.#wake);
    this.#wake = 0;
  }

  #tick(time: number): void {
    this.#frame = 0;
    const core = this.#core;
    if (core === null) return;
    if (this.#resized) {
      this.#resized = false;
      const size = this.#measure();
      if (size.some((v, i) => v !== this.#size[i])) {
        this.#size = size;
        core.resize(...size);
      }
    }
    if (core.frame(time / 1000)) this.#request();
    for (const job of core.jobs()) this.#post(core, job);
    for (const f of core.fetches()) this.#run(core, f);
    for (const id of core.cancels()) {
      this.#fetching.get(id)?.abort();
      this.#fetching.delete(id);
    }
    const credits = core.credits();
    if (credits !== undefined) {
      this.#credits = credits.map(({ text, link }) => ({ text, link }));
      this.onCredits?.(this.#credits);
    }
    const accessibles = core.accessibles();
    if (accessibles !== undefined) this.#accessibles(accessibles);
    while (this.#core === core) {
      const e = core.nextEvent();
      if (e === undefined) break;
      this.#dispatch(e);
    }
    if (this.#core !== core || this.#paused) return;
    clearTimeout(this.#wake);
    this.#wake = 0;
    const at = core.wakeAt();
    if (at !== undefined) {
      this.#wake = setTimeout(() => {
        this.#wake = 0;
        this.#request();
      }, Math.max(0, at * 1000 - performance.now()));
    }
  }

  #dispatch(e: CoreEvent): void {
    const n = e.numbers;
    switch (e.kind) {
      case PIN_TAP:
        this.onPinTap?.(e.text);
        break;
      case MAP_TAP:
        this.onMapTap?.(n[0] ?? 0, n[1] ?? 0);
        break;
      case CAMERA: {
        const [lon = 0, lat = 0, zoom = 0, bearing = 0, tilt = 0, west = 0, south = 0, east = 0, north = 0, flags = 0] = n;
        this.onCameraMove?.({
          camera: { lon, lat, zoom, bearing, tilt },
          region: { bounds: { west, south, east, north }, whole: (flags & 1) !== 0 },
          cause: (flags & 2) !== 0 ? "app" : "person",
          settled: (flags & 4) !== 0,
        });
        break;
      }
      case REPORT:
        this.#report(e.detail as ReportKind, e.text);
        break;
      case PICTURE_WANTED:
        this.onPictureWanted?.(e.text);
        break;
      case MARKER_TAP:
        this.onMarkerTap?.(e.text);
        break;
      case LOST:
        this.#lost();
        break;
    }
  }

  #report(kind: ReportKind, text: string): void {
    if (this.onReport === null) console.warn(`mosaic: ${text}`);
    else this.onReport(kind, text);
  }

  #absolute(url: string, what: "tiles" | "look"): string | null {
    try {
      return new URL(url, document.baseURI).href;
    } catch {
      this.#report(what, `${what}: ${url} is not a URL`);
      return null;
    }
  }

  #hidden(): boolean {
    return document.visibilityState !== "visible" || !this.#canvas.isConnected;
  }

  #pauseOrResume(): void {
    const paused = this.#hidden();
    if (paused === this.#paused) return;
    this.#paused = paused;
    if (paused) this.#halt();
    else {
      this.#tryAgain();
      this.#request();
    }
  }

  #sized(): void {
    this.#resized = true;
    this.#pauseOrResume();
    this.#request();
    const failed = this.#failedSize;
    if (this.#core !== null || this.#starting || this.#destroyed || this.#resting || failed === null) return;
    if (this.#measure().some((v, i) => v !== failed[i])) void this.#start();
  }

  #watchScale(): void {
    const scale = matchMedia(`(resolution: ${devicePixelRatio || 1}dppx)`);
    scale.addEventListener(
      "change",
      () => {
        this.#sized();
        this.#watchScale();
      },
      { once: true, signal: this.#stop.signal },
    );
  }

  #measure(): [number, number, number] {
    const scale = devicePixelRatio || 1;
    const rect = this.#canvas.getBoundingClientRect();
    return [
      Math.max(1, Math.round(rect.width * scale)),
      Math.max(1, Math.round(rect.height * scale)),
      scale,
    ];
  }

  #at(e: { clientX: number; clientY: number }): [number, number] {
    const rect = this.#canvas.getBoundingClientRect();
    const scale = this.#size[2] || devicePixelRatio || 1;
    return [(e.clientX - rect.left) * scale, (e.clientY - rect.top) * scale];
  }

  #listen(): void {
    const options = { passive: false, signal: this.#stop.signal };
    const canvas = this.#canvas;
    canvas.addEventListener(
      "pointerdown",
      (e) => {
        const core = this.#core;
        if (core === null) return;
        e.preventDefault();
        canvas.setPointerCapture(e.pointerId);
        this.#down.add(e.pointerId);
        const turning = e.button === 2 || e.shiftKey || e.altKey || e.ctrlKey || e.metaKey;
        core.press(e.pointerId, ...this.#at(e), turning, e.timeStamp / 1000);
        this.#request();
      },
      options,
    );
    canvas.addEventListener(
      "pointermove",
      (e) => {
        const core = this.#core;
        if (core === null || !this.#down.has(e.pointerId)) return;
        core.drag(e.pointerId, ...this.#at(e), e.timeStamp / 1000);
        this.#request();
      },
      options,
    );
    canvas.addEventListener(
      "pointerup",
      (e) => {
        const core = this.#core;
        if (!this.#down.delete(e.pointerId) || core === null) return;
        core.release(e.pointerId, ...this.#at(e), e.timeStamp / 1000);
        this.#request();
      },
      options,
    );
    canvas.addEventListener(
      "pointercancel",
      (e) => {
        if (!this.#down.delete(e.pointerId)) return;
        this.#core?.cancel(e.pointerId);
        this.#request();
      },
      options,
    );
    canvas.addEventListener(
      "wheel",
      (e) => {
        const core = this.#core;
        if (core === null) return;
        e.preventDefault();
        const unit =
          e.deltaMode === WheelEvent.DOM_DELTA_PIXEL
            ? 1
            : e.deltaMode === WheelEvent.DOM_DELTA_LINE
              ? LINE_POINTS
              : canvas.getBoundingClientRect().height;
        core.wheel(...this.#at(e), e.deltaY * unit, e.ctrlKey);
        this.#request();
      },
      options,
    );
    canvas.addEventListener("contextmenu", (e) => e.preventDefault(), options);
    canvas.addEventListener(
      "gesturestart",
      (e) => {
        e.preventDefault();
        this.#core?.gestureStart();
      },
      options,
    );
    canvas.addEventListener(
      "gesturechange",
      (e) => {
        const core = this.#core;
        if (core === null) return;
        e.preventDefault();
        const g = e as unknown as GestureLike;
        core.gesture(...this.#at(g), g.scale, g.rotation);
        this.#request();
      },
      options,
    );
    canvas.addEventListener(
      "gestureend",
      (e) => {
        e.preventDefault();
        this.#core?.gestureEnd();
      },
      options,
    );
    canvas.addEventListener(
      "webglcontextlost",
      (e) => {
        e.preventDefault();
        this.#contextLost = true;
        this.#drop();
        this.#report("gpu", "gpu: the WebGL context is lost");
      },
      options,
    );
    canvas.addEventListener(
      "webglcontextrestored",
      () => {
        this.#contextLost = false;
        this.#restart();
      },
      options,
    );
    document.addEventListener("visibilitychange", () => this.#pauseOrResume(), { signal: this.#stop.signal });
    addEventListener("resize", () => this.#sized(), { signal: this.#stop.signal });
  }
}

// Compiled once, for the page's module and every decoding Worker.
async function compile(): Promise<WebAssembly.Module> {
  const res = await fetch(new URL("mosaic_web_bg.wasm", import.meta.url));
  if (!res.ok) throw new Error(`the wasm module: ${res.status} ${res.statusText}`.trim());
  return res.headers.get("Content-Type") === "application/wasm"
    ? WebAssembly.compileStreaming(res)
    : WebAssembly.compile(await res.arrayBuffer());
}

function strings(list: readonly string[]): [Uint8Array, Uint32Array] {
  const bytes = new Uint8Array(list.reduce((n, s) => n + s.length * 3, 0));
  const ends = new Uint32Array(list.length);
  let at = 0;
  list.forEach((s, i) => {
    at += encoder.encodeInto(s, bytes.subarray(at)).written;
    ends[i] = at;
  });
  return [bytes.subarray(0, at), ends];
}

function message(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

// A curve's five numbers in the order the core reads.
function curveNumbers(c: Curve): number[] {
  return c.kind === "bezier" ? [0, c.x1, c.y1, c.x2, c.y2] : [1, c.stiffness, c.damping, 0, 0];
}
