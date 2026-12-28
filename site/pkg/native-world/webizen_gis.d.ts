/* tslint:disable */
/* eslint-disable */

/**
 * Return static capability metadata for `webizen_gis_bg.wasm`.
 */
export function chunk_capabilities(): any;

/**
 * Decode ASPRS LAS 1.1–1.4 or LASzip LAZ point cloud bytes with fail-closed bounds.
 */
export function decode_lidar_points(raw: Uint8Array): any;

/**
 * Decode a PMTiles v3 tile at `(z, x, y)` using full Gzip, Brotli, and Zstd support.
 */
export function decode_pmtiles_tile(pmtiles_bytes: Uint8Array, z: number, x: number, y: number): any;

/**
 * Inspect a Cloud Optimized GeoTIFF (COG) header, IFD chain, GeoKeys, and tile offsets.
 */
export function inspect_cog_geotiff(raw: Uint8Array): any;

/**
 * Solve DEM priority-flood conditioning, D8 flow accumulation, and lacustrine lake fill.
 */
export function solve_dem_hydrology(heights_f32: Float32Array, width: number, height: number, water_floor_m: number): any;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly chunk_capabilities: () => number;
    readonly decode_lidar_points: (a: number, b: number, c: number) => void;
    readonly decode_pmtiles_tile: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly inspect_cog_geotiff: (a: number, b: number, c: number) => void;
    readonly solve_dem_hydrology: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly __wbindgen_export: (a: number) => void;
    readonly __wbindgen_add_to_stack_pointer: (a: number) => number;
    readonly __wbindgen_export2: (a: number, b: number) => number;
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
