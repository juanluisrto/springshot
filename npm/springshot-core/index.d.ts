// Types of springshot-core. index.d.cts (for require) is generated from this
// file by tools/ship/build-core.mjs: keep every declaration above the
// "@entry" line a top-level `export interface` or `export type`.

/**
 * One Home Screen page. Every field is optional (`{}` is a valid scene).
 * The fields are described in
 * https://github.com/juanluisrto/springshot/blob/main/docs/SCENE.md and in the
 * JSON Schema at https://www.juanluis.me/springshot/schema/scene.schema.json.
 */
export interface Scene {
  [key: string]: unknown;
}

/**
 * A scene: an object, its JSON text, or its JSON text as UTF-8 bytes (what
 * `fs.readFileSync("scene.json")` returns).
 */
export type SceneInput = Scene | string | Uint8Array | ArrayBuffer;

/** The bytes of a file. A Node `Buffer` is a `Uint8Array`. */
export type Bytes = Uint8Array | ArrayBuffer | ArrayBufferView;

/**
 * A PNG file: a `Uint8Array` over an `ArrayBuffer` of its own (a copy, not a
 * view of the WebAssembly memory), so it can go straight into a `Blob`, a
 * `Response` or `fs.writeFile`. (Spelled this way so that it is
 * `Uint8Array<ArrayBuffer>` from TypeScript 5.7 on and `Uint8Array` before.)
 */
export type PngBytes = ReturnType<Uint8Array["slice"]>;

/**
 * The files a scene refers to, by the name the scene uses: wallpaper
 * `image`, widget `src`, app `icon`. A string value is SVG source. A key of
 * the form `appicon://<app-id>` replaces the drawn icon of a catalog app.
 */
export type Assets = Record<string, Bytes | string> | Map<string, Bytes | string>;

export interface AssetOptions {
  /** Files the scene refers to. They win over assets parked with `setAsset`. */
  assets?: Assets | null;
}

export interface RenderOptions extends AssetOptions {
  /**
   * Pixels per point, above 0 and at most 8. Default: the device's scale
   * (3 on current iPhones). 1 makes a fast preview.
   */
  scale?: number;
}

export interface SvgOptions extends AssetOptions {
  /**
   * Convert all text to paths, so the SVG looks the same in any viewer
   * without the fonts. Default false.
   */
  flattenText?: boolean;
}

export interface CheckResult {
  /** Width of the picture in points. */
  width: number;
  /** Height of the picture in points. */
  height: number;
  /** Pixels per point. */
  scale: number;
  /** What was drawn as a placeholder and why (unknown app id, missing file). */
  warnings: string[];
}

export interface RenderResult extends CheckResult {
  /** The PNG file. */
  png: PngBytes;
  pixelWidth: number;
  pixelHeight: number;
}

export interface DeviceInfo {
  /** The value of the scene's `device`, e.g. "iphone-17-pro". */
  id: string;
  name: string;
  /** Screen width in points. */
  width: number;
  /** Screen height in points. */
  height: number;
  /** Pixels per point. */
  scale: number;
  columns: number;
  rows: number;
  /** The other metrics of the device (grid, dock, widgets, status bar). */
  [metric: string]: unknown;
}

export interface AppInfo {
  /** The id used in a scene's `items` and `dock`. */
  id: string;
  /** The label under the icon. */
  name: string;
  aliases?: string[];
  bundleId?: string;
  appStoreId?: number;
  icon?: string;
  [key: string]: unknown;
}

export interface Info {
  /** The engine's version. */
  version: string;
  devices: DeviceInfo[];
  /** Wallpaper preset ids. */
  wallpapers: string[];
  apps: AppInfo[];
  widgetKinds: string[];
  /** The repository's example scenes; `scene` is JSON text. */
  examples: Array<{ name: string; scene: string }>;
}

/**
 * The engine, ready to render. Every method is synchronous. An invalid scene
 * throws an `Error` whose message says what is wrong and, for JSON errors,
 * where. Methods do not use `this`, so they can be destructured.
 */
export interface Springshot {
  /** The engine's version, e.g. "0.1.0". */
  readonly version: string;

  /** Renders the scene to a PNG file. */
  renderPng(scene: SceneInput, options?: RenderOptions): PngBytes;

  /** Like `renderPng`, with the sizes and the warnings. */
  render(scene: SceneInput, options?: RenderOptions): RenderResult;

  /** Renders the scene to one SVG document. */
  renderSvg(scene: SceneInput, options?: SvgOptions): string;

  /** Validates and lays out the scene without rasterizing it. */
  check(scene: SceneInput, options?: AssetOptions): CheckResult;

  /** What this build knows: devices, apps, wallpapers, widget kinds, examples. */
  info(): Info;

  /**
   * Adds a font file (TTF, OTF or TTC) next to the embedded Inter, for
   * example SF Pro where you are licensed to use it. Fonts stay registered
   * for the lifetime of the module.
   */
  registerFont(font: Bytes): void;

  /** Removes every font added with `registerFont`. */
  clearFonts(): void;

  /**
   * Parks a file inside the module, so that later calls need not pass it in
   * `assets`. Useful when the same wallpaper or icon is rendered many times.
   */
  setAsset(name: string, bytes: Bytes | string): void;

  /** Removes a parked asset; returns whether it existed. */
  removeAsset(name: string): boolean;

  /** Removes every parked asset. */
  clearAssets(): void;
}

export interface InitOptions {
  /**
   * Where the WebAssembly module comes from. Default: the
   * `springshot_core_bg.wasm` file next to the package's JavaScript (read
   * from disk in Node, fetched in browsers).
   *
   * Accepts a URL (or, in Node, a file path), a `Response`, the bytes, or a
   * compiled `WebAssembly.Module`, or a promise of one of them. Needed when
   * a bundler moved the JavaScript without the file (Rollup, esbuild).
   */
  wasm?: WasmSource | Promise<WasmSource>;
}

export type WasmSource = string | URL | Response | Uint8Array | ArrayBuffer | WebAssembly.Module;

// @entry

/**
 * Loads the engine (once: every call returns the same instance, and options
 * given to a later call are ignored).
 *
 * ```js
 * const s = await springshot();
 * const png = s.renderPng({ dock: ["phone", "safari", "mail", "music"] });
 * ```
 */
export function springshot(options?: InitOptions): Promise<Springshot>;

export default springshot;
