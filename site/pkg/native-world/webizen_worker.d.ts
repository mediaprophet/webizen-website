/* tslint:disable */
/* eslint-disable */

/**
 * Inspect a KTX 2.0 header, supercompression scheme, and mip level index.
 */
export function inspect_ktx2(raw: Uint8Array): any;

/**
 * Verify SHA-256 fail-closed and inspect `.10d` header, sections, `HOLO 0x0306`, mesh, and materials.
 */
export function verify_and_inspect_10d(raw: Uint8Array, expected_sha256: string): any;

/**
 * Verify SHA-256 fail-closed and validate `.hmc` (`QBDL`) manifest, CRC-32C, and per-entry digests.
 */
export function verify_and_inspect_hmc(raw: Uint8Array, expected_sha256: string): any;

/**
 * Verify SHA-256 fail-closed and validate bounds & header invariants for an HTTP `206` ranged slice.
 */
export function verify_and_inspect_ranged_slice(slice: Uint8Array, expected_sha256: string, range_start: bigint, range_end: bigint, total_length: bigint): any;

/**
 * Return static capability metadata for `webizen_worker_bg.wasm`.
 */
export function worker_chunk_info(): any;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly inspect_ktx2: (a: number, b: number, c: number) => void;
    readonly verify_and_inspect_10d: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly verify_and_inspect_hmc: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly verify_and_inspect_ranged_slice: (a: number, b: number, c: number, d: number, e: number, f: bigint, g: bigint, h: bigint) => void;
    readonly worker_chunk_info: () => number;
    readonly __wbindgen_export: (a: number) => void;
    readonly __wbindgen_add_to_stack_pointer: (a: number) => number;
    readonly __wbindgen_export2: (a: number, b: number) => number;
    readonly __wbindgen_export3: (a: number, b: number, c: number, d: number) => number;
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
