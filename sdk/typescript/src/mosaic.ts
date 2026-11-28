import init, { MapViewCore, type CoreEvent } from "./mosaic_web.js";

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
  importance: number;
}

export interface PinImage {
  image: ImageBitmap;
  anchorX: number;
  anchorY: number;
}

export interface Bubble {
  image: string;
  digits: string[];
}

export interface MapViewOptions {
  backend?: "auto" | "webgl2";
}

interface ImageColumns {
  names: Uint8Array;
  nameEnds: Uint32Array;
  sizes: Uint32Array;
  anchors: Float32Array;
  pixels: Uint8Array;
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
const FONT_WANTED = 6;
const ICON_WANTED = 7;
const DEVICE_FONT_WANTED = 8;
const MODEL_WANTED = 9;
const MAX_ICON_SCALE = 3;
const LINE_POINTS = 16;
const RETRY_MS = 1000;

let loaded: Promise<unknown> | undefined;
const encoder = new TextEncoder();

export class MapView {
  onPinTap: ((id: string) => void) | null = null;
  onMapTap: ((lon: number, lat: number) => void) | null = null;
  onCameraMove: ((camera: Camera) => void) | null = null;
  onPictureWanted: ((name: string) => void) | null = null;
  onReport: ((message: string) => void) | null = null;

  readonly #canvas: HTMLCanvasElement;
  readonly #touchAction: string;
  readonly #backendOption: string;
  readonly #stop = new AbortController();
  readonly #resizes: ResizeObserver;
  readonly #down = new Set<number>();
  #core: MapViewCore | null = null;
  #backend = "";
  #starting = false;
  #failedSize: [number, number, number] | null = null;
  #destroyed = false;
  #frame = 0;
  #resized = true;
  #size: [number, number, number] = [0, 0, 0];
  #scratch: OffscreenCanvasRenderingContext2D | null = null;

  #tiles: string | null = null;
  #tilesUrl: URL | null = null;
  #tilesGeneration = 0;
  #tilesReported = false;
  #look: string | null = null;
  #lookFolder: URL | null = null;
  #lookGeneration = 0;
  #style: string | null = null;
  #borderView: string | null = null;
  #light = 1;
  #camera: Camera | null = null;
  #images = new Map<string, PinImage>();
  #imageColumns: ImageColumns | null = null;
  #pins: Pin[] = [];
  #bubble: Bubble | null = null;
  #pinsFromZoom = 0;
  #languages: string[] = [];

  constructor(canvas: HTMLCanvasElement, options: MapViewOptions = {}) {
    this.#canvas = canvas;
    this.#touchAction = canvas.style.touchAction;
    this.#backendOption = options.backend ?? "auto";
    canvas.style.touchAction = "none";
    this.#listen();
    this.#watchScale();
    this.#resizes = new ResizeObserver(() => this.#sized());
    this.#resizes.observe(canvas);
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
    this.#tilesGeneration += 1;
    this.#tilesReported = false;
    this.#tilesUrl = url === null ? null : this.#url(url, "tiles");
    this.#core?.resetTiles();
    this.#request();
  }

  get look(): string | null {
    return this.#look;
  }

  set look(url: string | null) {
    this.#look = url;
    this.#lookGeneration += 1;
    if (url !== null) void this.#loadLook(url, this.#lookGeneration);
  }

  get borderView(): string | null {
    return this.#borderView;
  }

  set borderView(country: string | null) {
    this.#borderView = country;
    this.#core?.setBorderView(country);
    this.#request();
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

  flyTo(camera: Camera): void {
    const core = this.#core;
    if (core === null) this.#camera = { ...camera };
    else core.flyTo(camera.lon, camera.lat, camera.zoom, camera.bearing, camera.tilt ?? 0);
    this.#request();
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
      this.#report(`picture ${name}: the image cannot be read`);
      return;
    }
    core.setPicture(name, image.width, image.height, pixels);
    this.#request();
  }

  destroy(): void {
    if (this.#destroyed) return;
    this.#destroyed = true;
    this.#stop.abort();
    this.#resizes.disconnect();
    if (this.#frame !== 0) cancelAnimationFrame(this.#frame);
    this.#frame = 0;
    this.#tilesGeneration += 1;
    this.#lookGeneration += 1;
    this.#core?.free();
    this.#core = null;
    this.#canvas.style.touchAction = this.#touchAction;
  }

  async #start(): Promise<void> {
    const size = this.#measure();
    this.#canvas.width = size[0];
    this.#canvas.height = size[1];
    this.#starting = true;
    let core: MapViewCore;
    try {
      await (loaded ??= init());
      core = await MapViewCore.create(this.#canvas, this.#backendOption);
    } catch (e) {
      this.#starting = false;
      this.#failedSize = size;
      if (!this.#destroyed) this.#report(`map: ${message(e)}`);
      return;
    }
    this.#starting = false;
    this.#failedSize = null;
    if (this.#destroyed) {
      core.free();
      return;
    }
    this.#core = core;
    this.#backend = core.backend();
    if (this.#style !== null) core.setStyle(this.#style);
    core.setBorderView(this.#borderView);
    core.setLight(this.#light);
    const camera = this.#camera;
    if (camera !== null) core.setCamera(camera.lon, camera.lat, camera.zoom, camera.bearing, camera.tilt ?? 0);
    core.setPinsFromZoom(this.#pinsFromZoom);
    this.#sendLanguages();
    this.#sendImages();
    this.#sendBubble();
    this.#sendPins();
    this.#sized();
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
    core.setImages(c.names, c.nameEnds, c.sizes, c.anchors, c.pixels);
    this.#request();
  }

  #sendPins(): void {
    const core = this.#core;
    if (core === null) return;
    const pins = this.#pins;
    const lon = new Float64Array(pins.length);
    const lat = new Float64Array(pins.length);
    const importance = new Float32Array(pins.length);
    pins.forEach((pin, i) => {
      lon[i] = pin.lon;
      lat[i] = pin.lat;
      importance[i] = pin.importance;
    });
    const [ids, idEnds] = strings(pins.map((p) => p.id));
    const [images, imageEnds] = strings(pins.map((p) => p.image));
    const [pictures, pictureEnds] = strings(pins.map((p) => p.picture ?? ""));
    const [titles, titleEnds] = strings(pins.map((p) => p.title ?? ""));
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
      importance,
    );
    this.#request();
  }

  #sendBubble(): void {
    const core = this.#core;
    if (core === null) return;
    const bubble = this.#bubble;
    const [digits, digitEnds] = strings(bubble?.digits ?? []);
    core.setBubble(bubble?.image ?? "", digits, digitEnds);
    this.#request();
  }

  #imageColumnsOf(images: Map<string, PinImage>): ImageColumns | null {
    const sizes = new Uint32Array(images.size * 2);
    const anchors = new Float32Array(images.size * 2);
    const all: Uint8Array[] = [];
    let i = 0;
    for (const [name, { image, anchorX, anchorY }] of images) {
      const pixels = this.#pixelsOf(image);
      if (pixels === null) {
        this.#report(`images: ${name} cannot be read`);
        return null;
      }
      all.push(pixels);
      sizes.set([image.width, image.height], i * 2);
      anchors.set([anchorX, anchorY], i * 2);
      i += 1;
    }
    const pixels = new Uint8Array(all.reduce((n, p) => n + p.length, 0));
    all.reduce((at, p) => {
      pixels.set(p, at);
      return at + p.length;
    }, 0);
    const [names, nameEnds] = strings([...images.keys()]);
    return { names, nameEnds, sizes, anchors, pixels };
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

  async #loadLook(url: string, generation: number): Promise<void> {
    let text: string;
    try {
      const folder = new URL(url, document.baseURI);
      if (!folder.pathname.endsWith("/")) folder.pathname += "/";
      this.#lookFolder = folder;
      const res = await fetch(new URL("style.toml", folder), { cache: "no-cache" });
      if (!res.ok) throw new Error(`${res.status} ${res.statusText}`);
      text = await res.text();
    } catch (e) {
      if (generation === this.#lookGeneration) this.#report(`look ${url}: ${message(e)}`);
      return;
    }
    if (generation !== this.#lookGeneration) return;
    this.#style = text;
    this.#core?.setStyle(text);
    this.#request();
  }

  async #answerFont(name: string, generation: number): Promise<void> {
    const folder = this.#lookFolder;
    let bytes: Uint8Array | undefined;
    if (folder !== null) {
      try {
        const res = await fetch(new URL(`fonts/${encodeURIComponent(name)}`, folder));
        if (!res.ok) throw new Error(`${res.status} ${res.statusText}`);
        bytes = new Uint8Array(await res.arrayBuffer());
      } catch {
        bytes = undefined;
      }
    }
    if (generation !== this.#lookGeneration) return;
    this.#core?.setFont(name, bytes);
    this.#request();
  }

  async #answerModel(name: string, generation: number): Promise<void> {
    const folder = this.#lookFolder;
    let bytes: Uint8Array | undefined;
    if (folder !== null) {
      try {
        const res = await fetch(new URL(`models/${encodeURIComponent(name)}`, folder));
        if (!res.ok) throw new Error(`${res.status} ${res.statusText}`);
        bytes = new Uint8Array(await res.arrayBuffer());
      } catch {
        bytes = undefined;
      }
    }
    if (generation !== this.#lookGeneration) return;
    this.#core?.setModel(name, bytes);
    this.#request();
  }

  async #answerIcon(name: string, generation: number): Promise<void> {
    const folder = this.#lookFolder;
    let pixels: Uint8Array | undefined;
    let size = [0, 0];
    if (folder !== null) {
      const scale = Math.round(this.#size[2] || devicePixelRatio || 1);
      const n = Math.min(MAX_ICON_SCALE, Math.max(1, scale));
      try {
        const res = await fetch(new URL(`icons/${name}@${n}x.png`, folder));
        if (!res.ok) throw new Error(`${res.status} ${res.statusText}`);
        const image = await createImageBitmap(await res.blob(), { premultiplyAlpha: "none" });
        pixels = this.#pixelsOf(image) ?? undefined;
        size = [image.width, image.height];
        image.close();
      } catch {
        pixels = undefined;
      }
    }
    if (generation !== this.#lookGeneration) return;
    this.#core?.setIcon(name, size[0] ?? 0, size[1] ?? 0, pixels);
    this.#request();
  }

  async #fetchRange(url: URL, offset: number, len: number, generation: number): Promise<void> {
    let bytes = new Uint8Array(0);
    if (len > 0) {
      try {
        const res = await fetch(url, { headers: { Range: `bytes=${offset}-${offset + len - 1}` } });
        if (!res.ok) throw new Error(`${res.status} ${res.statusText}`);
        bytes = new Uint8Array(await res.arrayBuffer());
        if (res.status !== 206) bytes = bytes.subarray(offset, offset + len);
      } catch (e) {
        if (generation !== this.#tilesGeneration) return;
        if (!this.#tilesReported) {
          this.#tilesReported = true;
          this.#report(`tiles ${url.href} bytes ${offset}+${len}: ${message(e)}`);
        }
        setTimeout(() => {
          if (generation !== this.#tilesGeneration) return;
          this.#core?.fail(offset, len);
          this.#request();
        }, RETRY_MS);
        return;
      }
    }
    if (generation !== this.#tilesGeneration) return;
    this.#core?.deliver(offset, len, bytes);
    this.#request();
  }

  #request(): void {
    if (this.#frame !== 0 || this.#core === null) return;
    this.#frame = requestAnimationFrame((time) => this.#tick(time));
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
    const ranges = core.requests();
    const url = this.#tilesUrl;
    for (let i = 0; url !== null && i + 1 < ranges.length; i += 2) {
      void this.#fetchRange(url, ranges[i] ?? 0, ranges[i + 1] ?? 0, this.#tilesGeneration);
    }
    for (let e = this.#core?.nextEvent(); e !== undefined; e = this.#core?.nextEvent()) {
      this.#dispatch(e);
    }
  }

  #dispatch(e: CoreEvent): void {
    switch (e.kind) {
      case PIN_TAP:
        this.onPinTap?.(e.text);
        break;
      case MAP_TAP:
        this.onMapTap?.(e.lon, e.lat);
        break;
      case CAMERA:
        this.onCameraMove?.({ lon: e.lon, lat: e.lat, zoom: e.zoom, bearing: e.bearing, tilt: e.tilt });
        break;
      case REPORT:
        this.#report(e.text);
        break;
      case PICTURE_WANTED:
        this.onPictureWanted?.(e.text);
        break;
      case FONT_WANTED:
        void this.#answerFont(e.text, this.#lookGeneration);
        break;
      case ICON_WANTED:
        void this.#answerIcon(e.text, this.#lookGeneration);
        break;
      case MODEL_WANTED:
        void this.#answerModel(e.text, this.#lookGeneration);
        break;
      case DEVICE_FONT_WANTED:
        this.#core?.setDeviceFont(e.lon);
        this.#request();
        break;
    }
  }

  #report(text: string): void {
    if (this.onReport === null) console.warn(`mosaic: ${text}`);
    else this.onReport(text);
  }

  #url(url: string, what: string): URL | null {
    try {
      return new URL(url, document.baseURI);
    } catch {
      this.#report(`${what}: ${url} is not a URL`);
      return null;
    }
  }

  #sized(): void {
    this.#resized = true;
    this.#request();
    const failed = this.#failedSize;
    if (this.#core !== null || this.#starting || this.#destroyed || failed === null) return;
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
    addEventListener("resize", () => this.#sized(), { signal: this.#stop.signal });
  }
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
