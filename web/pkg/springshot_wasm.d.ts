/* tslint:disable */
/* eslint-disable */

/**
 * Checks a scene without rasterizing it: returns
 * `{ width, height, scale, warnings: string[] }` or throws.
 */
export function check(scene_json: string, assets: any): any;

/**
 * Removes every parked asset.
 */
export function clear_assets(): void;

/**
 * Removes every font added with [`register_font`].
 */
export function clear_fonts(): void;

/**
 * What this build knows, as a JSON string:
 * `{ version, devices, wallpapers, apps, widgetKinds, examples }`.
 * `examples` is `[{ name, scene }]` with `scene` as JSON text.
 */
export function info(): string;

/**
 * Adds a font file (TTF/OTF/TTC bytes), e.g. SF Pro on hosts that are
 * licensed to use it. Registered families win when the scene's text names
 * them, which the built-in UI text does (`SF Pro Text`, `SF Pro Display`,
 * `SF Pro Rounded`) before falling back to the embedded Inter.
 */
export function register_font(bytes: Uint8Array | number[]): void;

/**
 * Removes a parked asset; returns whether it existed.
 */
export function remove_asset(name: string): boolean;

/**
 * Like [`render_png`], but returns
 * `{ png: Uint8Array, width, height, scale, pixelWidth, pixelHeight, warnings: string[] }`
 * (`width`/`height` in points, `scale` in pixels per point).
 *
 * `scale` overrides the device scale (3 on current iPhones): pass `1` for a
 * fast preview, `undefined` for the real screenshot size.
 */
export function render(scene_json: string, assets: any, scale?: number | null): any;

/**
 * Renders the scene to PNG bytes (`Uint8Array`). Throws an `Error` with a
 * readable message when the scene is invalid.
 */
export function render_png(scene_json: string, assets: any): Uint8Array;

/**
 * Renders the scene to one SVG document. With `flatten_text` every `<text>`
 * is converted to paths, so the file looks the same in any viewer without
 * the fonts installed.
 */
export function render_svg(scene_json: string, assets: any, flatten_text: boolean): string;

/**
 * Parks an asset inside the module so later calls can pass `null` assets.
 */
export function set_asset(name: string, bytes: Uint8Array | number[]): void;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly check: (a: number, b: number, c: any) => [number, number, number];
    readonly clear_assets: () => void;
    readonly clear_fonts: () => void;
    readonly info: () => [number, number];
    readonly register_font: (a: number, b: number) => void;
    readonly remove_asset: (a: number, b: number) => number;
    readonly render: (a: number, b: number, c: any, d: number) => [number, number, number];
    readonly render_png: (a: number, b: number, c: any) => [number, number, number, number];
    readonly render_svg: (a: number, b: number, c: any, d: number) => [number, number, number, number];
    readonly set_asset: (a: number, b: number, c: number, d: number) => void;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
