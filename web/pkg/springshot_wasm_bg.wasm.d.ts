/* tslint:disable */
/* eslint-disable */
export const memory: WebAssembly.Memory;
export const check: (a: number, b: number, c: any) => [number, number, number];
export const clear_assets: () => void;
export const clear_fonts: () => void;
export const info: () => [number, number];
export const register_font: (a: number, b: number) => void;
export const remove_asset: (a: number, b: number) => number;
export const render: (a: number, b: number, c: any, d: number) => [number, number, number];
export const render_png: (a: number, b: number, c: any) => [number, number, number, number];
export const render_svg: (a: number, b: number, c: any, d: number) => [number, number, number, number];
export const set_asset: (a: number, b: number, c: number, d: number) => void;
export const __wbindgen_malloc: (a: number, b: number) => number;
export const __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
export const __wbindgen_free: (a: number, b: number, c: number) => void;
export const __wbindgen_exn_store: (a: number) => void;
export const __externref_table_alloc: () => number;
export const __wbindgen_externrefs: WebAssembly.Table;
export const __externref_table_dealloc: (a: number) => void;
export const __wbindgen_start: () => void;
