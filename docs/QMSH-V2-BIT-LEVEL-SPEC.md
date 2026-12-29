# `QMSH v2` (`b"QMS2"`) — Bit-Level Mesh Compression & SIMD Decoder Specification

**Copyright (c) 2026 Timothy Charles Holborn**  
**https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com**  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)  
Preserving the moral and material interests of the author (UDHR Art. 27(2) / ICESCR Art. 15(1)(c)), human dignity, human agency, natural persons, sanctuary/selfhood, and Permissive Commons interoperability.

> **Scope Notice:** **DOCUMENTATION ONLY.** Companion normative specification to [RENDERING-PLAYER-AND-VIBESCRIPT-EFFECTS-PLAN.md](RENDERING-PLAYER-AND-VIBESCRIPT-EFFECTS-PLAN.md) (Revision 6, §7.3 & Locked Decision #10). No files inside any local ecosystem repository were modified.
>
> **Format Policy:** All multi-byte binary fields are **little-endian (`LE`)**, naturally aligned with **zero implicit padding**. Integrity uses shared Castagnoli **CRC-32C** (`qualia_core_db::container_10d::crc32c::crc32c`). Textual specifications and companion manifests obey the **No-ASCII Policy** (UTF-8/UTF-16 text; deterministic binary POD inside `.10d`).

---

## 1. Container Integration & `0.0.41.7` Compatibility

Verified against `origin/0.0.41.7` (`qualia-core-db/src/container_10d/{section.rs,meshlet_dag_v2/mod.rs}`):

| Existing `.10d` Item | Value / Limit | `QMSH v2` Relationship |
|---|---|---|
| **`SectionType::QuantizedMeshV2`** | **`25`** *(allocated from reserved slots `25–27` in `section.rs`)* | New optional section tag; **does not break** legacy readers expecting `QuantizedMesh = 1`. |
| `SectionType::QuantizedMesh` | `1` (`u16×3` positions + `u16`/`u32` indices) | Coexists during migration; `QMSH v2` replaces it once readers opt in. |
| `SectionType::ClusterDag` (`MSHL` v2) | `23` (`MSHL_V2_MAX_MESHLET_VERTS = 128`, `MSHL_V2_MAX_MESHLET_TRIS = 128`) | `QMS2` blocks reference `32..=64` spatially clustered `MSHL` v2 meshlets directly (`HAS_CDAG_MAP`). |
| `SectionType::Materials` | `13` (`MAT5` 576 B / future `MAT6` 64 B slabs) | Submesh material slots stay decoupled from vertex/index compression. |
| Checksum Routine | `container_10d::crc32c::crc32c` | Castagnoli CRC-32C for directory and per-block post-decode verification. |

**Key Meshlet Sizing Invariant:**
- Because `MSHL_V2_MAX_MESHLET_VERTS == 128 <= 255`, **every meshlet-local triangle index fits in `u8` (`3 B/tri`)**.
- Because `64 × 128 == 8,192 <= 65,535`, **every block-local triangle index fits in `u16` (`6 B/tri`)** even across a full 64-meshlet `CDAG` block.

---

## 2. Section Envelope (`QmshV2SectionHeader`, 64 B) & Byte-Range Block Directory (`QmshV2BlockDirEntry`, 32 B)

### 2.1 Section Binary Layout

```text
+-------------------------------------------------------------------+ offset 0
| QmshV2SectionHeader (64 bytes, align 16)                          |
+-------------------------------------------------------------------+ offset 64
| QmshV2BlockDirEntry[0 .. block_count] (32 bytes each, align 16)   |
+-------------------------------------------------------------------+ pad to (1 << block_alignment_shift)
| Block 0: QmshV2BlockHeader (32 B) + Payload (aligned)             |
+-------------------------------------------------------------------+ pad to (1 << block_alignment_shift)
| Block 1: QmshV2BlockHeader (32 B) + Payload (aligned)             |
+-------------------------------------------------------------------+ ...
```

### 2.2 `QmshV2SectionHeader` (64 Bytes, Zero Implicit Padding)

| Offset | Size | Field | Type | Constraints / Semantics |
|---|---|---|---|---|
| `0` | `4` | `magic` | `[u8; 4]` | Must equal `*b"QMS2"` (`0x3253_4D51` LE). |
| `4` | `2` | `version` | `u16` | Must equal `2`. |
| `6` | `2` | `section_flags` | `u16` | Bitflags (see below); unknown bits fail closed. |
| `8` | `4` | `block_count` | `u32` | `1..=65_536`. |
| `12` | `4` | `total_meshlet_count` | `u32` | Sum of `dir[i].meshlet_count`. |
| `16` | `4` | `total_vertex_count` | `u32` | `<= MAX_VERTEX_COUNT` (`4_194_304`). |
| `20` | `4` | `total_triangle_count` | `u32` | `<= MAX_TRIANGLE_COUNT` (`4_194_304`). |
| `24` | `12` | `aabb_min` | `[f32; 3]` | Finite local dequantization minimum (`pos = min + q * (max - min) / 65535`). |
| `36` | `12` | `aabb_max` | `[f32; 3]` | Finite local dequantization maximum; `max[i] >= min[i]`. |
| `48` | `4` | `dict_id_or_zero` | `u32` | Pre-shared Zstd dictionary ID for tiny `<= 16 KiB` Semantic Token Crests; `0` if none. |
| `52` | `1` | `block_alignment_shift` | `u8` | `6` (`64 B` local NVMe `mmap`) or `12` (`4 KiB` HTTP/QUIC `.hmc` Byte-Range). |
| `53` | `1` | `default_vertex_layout` | `u8` | `0 = Compact16B`, `1 = Standard24B`, `2 = Skinned32B`. |
| `54` | `2` | `reserved_u16` | `u16` | Must be `0`. |
| `56` | `4` | `directory_crc32c` | `u32` | CRC-32C over `QmshV2BlockDirEntry[0..block_count]`. |
| `60` | `4` | `reserved_u32` | `u32` | Must be `0`. |

`section_flags` bits:
- `0x0001` `HAS_CDAG_MAP` — `dir[i].first_meshlet` indexes `ClusterDag` (`MSHL` v2) directly.
- `0x0002` `HAS_SHARED_ZSTD_DICT` — requires `dict_id_or_zero != 0`.
- `0x0004` `HAS_SPARSE_NPR_BITS` — vertices carry non-zero `ink_crease` / `outline_suppress` hints (§4).
- `0x0008` `HAS_SKIN_MORPH_STREAM` — `Skinned32B` layout active with per-meshlet joint palettes.
- `0xFFF0` — reserved; must be `0`.

### 2.3 `QmshV2BlockDirEntry` (32 Bytes, Zero Implicit Padding)

| Offset | Size | Field | Type | Constraints / Semantics |
|---|---|---|---|---|
| `0` | `8` | `byte_offset` | `u64` | Relative to start of `SectionType::QuantizedMeshV2` payload; aligned to `1 << block_alignment_shift`. |
| `8` | `4` | `byte_length` | `u32` | Total bytes including 32 B `QmshV2BlockHeader` + block payload. |
| `12` | `4` | `first_meshlet` | `u32` | First `MSHL` v2 cluster index owned by this block. |
| `16` | `2` | `meshlet_count` | `u16` | `1..=64` (recommended `32..=64`, ~16–64 KiB uncompressed). |
| `18` | `1` | `klod_tier` | `u8` | `0..=3` (`KLOD0` finest → `KLOD3` coarsest). |
| `19` | `1` | `codec_mode` | `u8` | Mirrors `QmshV2BlockHeader.codec_flags[1:0]` (`0..=2`). |
| `20` | `8` | `bounds_sphere_f16` | `[u16; 4]` | IEEE-754 `f16` `(cx, cy, cz, radius)` for **pre-fetch frustum culling** before Range GET. |
| `28` | `4` | `reserved` | `u32` | Must be `0`. |

```rust
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QmshV2SectionHeader {
    pub magic: [u8; 4],
    pub version: u16,
    pub section_flags: u16,
    pub block_count: u32,
    pub total_meshlet_count: u32,
    pub total_vertex_count: u32,
    pub total_triangle_count: u32,
    pub aabb_min: [f32; 3],
    pub aabb_max: [f32; 3],
    pub dict_id_or_zero: u32,
    pub block_alignment_shift: u8,
    pub default_vertex_layout: u8,
    pub reserved_u16: u16,
    pub directory_crc32c: u32,
    pub reserved_u32: u32,
}
const _: () = assert!(core::mem::size_of::<QmshV2SectionHeader>() == 64);

#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QmshV2BlockDirEntry {
    pub byte_offset: u64,
    pub byte_length: u32,
    pub first_meshlet: u32,
    pub meshlet_count: u16,
    pub klod_tier: u8,
    pub codec_mode: u8,
    pub bounds_sphere_f16: [u16; 4],
    pub reserved: u32,
}
const _: () = assert!(core::mem::size_of::<QmshV2BlockDirEntry>() == 32);
```

---

## 3. Per-Block Header (`QmshV2BlockHeader`, 32 B) & 3-Mode Framing

### 3.1 `QmshV2BlockHeader` Byte Layout

| Offset | Size | Field | Type | Constraints / Semantics |
|---|---|---|---|---|
| `0` | `4` | `magic` | `[u8; 4]` | Must equal `*b"QMS2"`. |
| `4` | `2` | `codec_flags` | `u16` | See bitfield breakdown below. |
| `6` | `2` | `vertex_stride` | `u16` | `16`, `24`, or `32` (multiple of `4`; matches layout). |
| `8` | `2` | `meshlet_count` | `u16` | `1..=64`; must match directory entry. |
| `10` | `1` | `window_log2` | `u8` | `0` if `codec_mode != 2`; else `10..=17` (`1 KiB..=128 KiB` Zstd window). |
| `11` | `1` | `reserved` | `u8` | Must be `0`. |
| `12` | `4` | `vertex_count` | `u32` | `1..=65_535` (for `<= 64` meshlets × `128` verts, max `8_192`). |
| `16` | `4` | `triangle_count` | `u32` | `1..=65_535` (for `<= 64` meshlets × `128` tris, max `8_192`). |
| `20` | `4` | `compressed_vertices_len` | `u32` | Exact byte length of vertex stream (or raw vertex bytes for `RAW_MMAP`). |
| `24` | `4` | `compressed_indices_len` | `u32` | Exact byte length of triangle stream (or raw index bytes for `RAW_MMAP`). |
| `28` | `4` | `uncompressed_crc32c` | `u32` | CRC-32C over `out_vertices \|\| out_triangles` after full decode. |

```rust
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QmshV2BlockHeader {
    pub magic: [u8; 4],
    pub codec_flags: u16,
    pub vertex_stride: u16,
    pub meshlet_count: u16,
    pub window_log2: u8,
    pub reserved: u8,
    pub vertex_count: u32,
    pub triangle_count: u32,
    pub compressed_vertices_len: u32,
    pub compressed_indices_len: u32,
    pub uncompressed_crc32c: u32,
}
const _: () = assert!(core::mem::size_of::<QmshV2BlockHeader>() == 32);
```

### 3.2 `codec_flags: u16` Bitfield

| Bits | Name | Values |
|---|---|---|
| `[1:0]` | `CodecMode` | `0 = RAW_MMAP`, `1 = QMSH_GPU`, `2 = QMSH_ZSTD_WIRE`, `3 = Invalid (reject)` |
| `[2]` | `PostFilterOct` | `1` = Apply inverse octahedral unit-vector decode on normals after SIMD delta |
| `[3]` | `PostFilterQuat` | `1` = Apply inverse smallest-3 quaternion decode on tangents/`SKL2` |
| `[4]` | `PostFilterExp` | `1` = Apply inverse shared-exponent `.emf` `[c0, c1, c2]` redistribution |
| `[6:5]` | `IndexMode` | `0 = LocalU8PerMeshlet` (`3 B/tri`), `1 = BlockU16` (`6 B/tri`), `2..=3 = Invalid` |
| `[7]` | `DeltaMode` | `0 = ZigZagByteDelta16` (default), `1 = XorByteDelta16` |
| `[15:8]` | `Reserved` | Must be `0` (fail-closed). |

### 3.3 Exact Payload Framing for All 3 Modes

1. **`0x00` — `RAW_MMAP` (Local NVMe Zero-Copy Hot Cache):**
   - `payload[0..V]` = `vertex_count × vertex_stride` bytes (64 B-aligned).
   - `payload[V..V+I]` = `triangle_count × (3 or 6)` bytes (aligned to 4 B).
   - `window_log2 == 0`; `compressed_*_len` equal exact raw byte sizes.
2. **`0x01` — `QMSH_GPU` (PCIe/VRAM Resident, WGSL `@compute` Unpackable):**
   - Optional parallel mini-table: `meshlet_count × u32` (`vertex_group_offsets`) + `meshlet_count × u32` (`index_stream_offsets`), followed by:
   - `compressed_vertices_len` bytes of **16-lane SIMD delta groups** (§5).
   - `compressed_indices_len` bytes of **high-watermark + FIFO triangle opcode stream** (§6).
   - One WGSL workgroup unpacks one meshlet independently with **zero global locks or serial LZ77/FSE**.
3. **`0x02` — `QMSH_ZSTD_WIRE` (`.hmc`, QDNF QUIC, HTTP Byte-Range):**
   - `payload` is **one single bounded-window Zstd frame** (`windowLog <= hdr.window_log2 <= 17`) wrapping the **exact byte sequence of Mode `0x01` (`QMSH_GPU`)**.
   - **Zero-Copy Strip Optimization:** On `H2`–`H6`, the IO worker calls `strip_zstd_to_qmsh_gpu()` and uploads the resulting `QMSH_GPU` payload straight to VRAM (~1.7×–2.2× smaller PCIe/VRAM footprint). On `H0`–`H1` / WebGL2, it chains Zstd → `QMSH_GPU` → `RAW_MMAP` inside the fixed arena.

---

## 4. Canonical GPU-Resident Quantized Vertex Layouts

Matches Revision 6 §7.1 Pillar 8 and Locked Decision #8 (zero extra bytes for NPR hints; invisible to PBR shaders):

### 4.1 `Compact16B` (`vertex_stride = 16`)

| Offset | Size | Field | Encoding |
|---|---|---|---|
| `0` | `6` | `pos_q` | `[u16; 3]` (`UNORM16` inside section `aabb_min..aabb_max`) |
| `6` | `2` | `oct_normal` | `[i8; 2]` (`SNORM8×2` octahedral signed unit normal) |
| `8` | `4` | `uv0` | `[u16; 2]` (`UNORM16×2` or `f16×2` per material flag) |
| `12` | `4` | `packed_meta` | `bits[0..7]` tangent angle (`0..255` → `0..2π`), `bit[8]` handedness sign, **`bits[9..11]` `ink_crease` (3 b, 0–7)**, **`bit[12]` `outline_suppress` (1 b)**, `bits[13..15]` variant/cohort tag (3 b), `bits[16..23]` AO (`UNORM8`), `bits[24..31]` tint/phase (`UNORM8`) |

### 4.2 `Standard24B` (`vertex_stride = 24`)

| Offset | Size | Field | Encoding |
|---|---|---|---|
| `0` | `6` | `pos_q` | `[u16; 3]` (`UNORM16` inside section `aabb_min..aabb_max`) |
| `6` | `2` | `flags_npr_tangent` | `bits[0..7]` tangent angle, `bit[8]` handedness sign, **`bits[9..11]` `ink_crease` (3 b)**, **`bit[12]` `outline_suppress` (1 b)**, `bits[13..15]` reserved (`0`) |
| `8` | `4` | `oct_normal` | `[i16; 2]` (`SNORM16×2` high-precision octahedral normal) |
| `12` | `4` | `uv0` | `[u16; 2]` |
| `16` | `4` | `uv1_or_detail` | `[u16; 2]` (lightmap / detail / barycentric enthesis UV) |
| `20` | `4` | `color_rgba8` | `[u8; 4]` (per-vertex colour / chlorophyll / mask weights) |

### 4.3 `Skinned32B` (`vertex_stride = 32`)

- Bytes `0..24`: identical to `Standard24B`.
- Bytes `24..28`: `joint_indices: [u8; 4]` (meshlet-local palette remap into `SKL2` `RGBA32F` / storage buffer `>= 2,048` joints).
- Bytes `28..32`: `joint_weights: [u8; 4]` (`UNORM8`, normalized so `w0 + w1 + w2 + w3 == 255`).

### 4.4 WGSL Vertex-Shader Dequantization (Single `fma` Position + Branchless Octahedral Normal)

```wgsl
fn qmsh_unpack_pos(pos_q: vec3<u32>, aabb_min: vec3<f32>, aabb_extent: vec3<f32>) -> vec3<f32> {
    // 1 / 65535.0 = 1.52590219e-5
    return fma(vec3<f32>(pos_q), aabb_extent * 1.52590219e-5, aabb_min);
}

fn qmsh_unpack_oct_normal(enc: vec2<f32>) -> vec3<f32> {
    // enc in [-1.0, 1.0]^2
    var n = vec3<f32>(enc.x, enc.y, 1.0 - abs(enc.x) - abs(enc.y));
    let t = max(-n.z, 0.0);
    n.x += select(t, -t, n.x >= 0.0);
    n.y += select(t, -t, n.y >= 0.0);
    return normalize(n);
}
```

---

## 5. Bit-Level Vertex Residual Layout (16-Lane SIMD)

**Cook-Time Precondition:** Vertices inside each meshlet (or block) are reordered in **first-use triangle traversal order** after Forsyth/tipsify vertex-cache optimization, maximizing temporal locality between consecutive lanes `v[i-1]` and `v[i]`.

### 5.1 16-Vertex Group Structure

Partition `vertex_count` into `G = ceil(vertex_count / 16)` groups. For the final partial group, tail lanes (`>= vertex_count % 16`) are zero-padded in the residual stream and ignored on output write.

Each group stores:
1. **Group Header (`ceil(vertex_stride / 4)` bytes):** `vertex_stride` **2-bit width codes** packed LSB-first (`channel k` occupies bits `[(k & 3) * 2 .. +2]` of header byte `k >> 2`):
   - `Compact16B` → `4 B` header
   - `Standard24B` → `6 B` header
   - `Skinned32B` → `8 B` header
2. **Transposed Channel Payloads (`k = 0 .. vertex_stride`):** For each byte lane `k` across the 16 vertices in the group, bytes are emitted according to that channel's 2-bit width code:

| 2-Bit Code | Bits / Lane | Bytes Emitted | Bit Packing (LSB-First Across Lanes `0..15`) |
|---|---|---|---|
| `0b00` | `0` | `0 B` | All 16 residuals are `0x00` (constant channel / identical deltas). |
| `0b01` | `2` | `4 B` | 4 lanes per byte: `byte[i >> 2] \|= (res[i] & 0x03) << ((i & 3) * 2)`. |
| `0b10` | `4` | `8 B` | 2 lanes per byte: `byte[i >> 1] \|= (res[i] & 0x0F) << ((i & 1) * 4)`. |
| `0b11` | `8` | `16 B` | 1 raw residual byte per lane (`res[0..16]`). |

*(Note: Channel values for `0b01` and `0b10` represent unsigned ZigZag8 bytes `0..=3` or `0..=15`, or raw unsigned XOR bytes `0..=3` / `0..=15`.)*

### 5.2 Exact Byte-Delta & Inverse Formulas

Let `seed[k]` be lane 15 of the previous group (`0x00` for group `0`, or reset at meshlet boundary in `QMSH_GPU` mode):

- **Mode `0` — `ZigZagByteDelta16` (default):**
  - Encode: `d = cur.wrapping_sub(prev) as i8; u = ((d << 1) ^ (d >> 7)) as u8`
  - Unzigzag: `d = (u >> 1) ^ 0u8.wrapping_sub(u & 1)`
  - Prefix sum: `out[i] = seed.wrapping_add(sum_{j=0..=i} d[j])` (wrapping mod 256)
- **Mode `1` — `XorByteDelta16`:**
  - Encode: `u = cur ^ prev`
  - Prefix XOR: `out[i] = seed ^ (xor_{j=0..=i} u[j])`

### 5.3 Branchless 4-Step Hillis-Steele 16-Lane Prefix Sum (Cross-ISA Bit-Identical)

Works identically on **`wasm32 simd128` (`i8x16_swizzle`)**, **AVX2 (`_mm_slli_si128`)**, **NEON (`vextq_u8`)**, and **WGSL `@compute` (16-lane subgroup/workgroup shared memory)**:

```text
// Input: d[0..16] (16 unzigzagged u8 byte deltas), seed: u8
x = d
x = x + shift_right_lanes(x, 1)   // mod 256 per byte (use XOR for DeltaMode=1)
x = x + shift_right_lanes(x, 2)
x = x + shift_right_lanes(x, 4)
x = x + shift_right_lanes(x, 8)
out = x + broadcast(seed)         // next group's seed = out[15]
```

*(Zero branches, zero cross-group dependencies beyond the 1-byte `seed` scalar — or zero cross-meshlet dependencies in `QMSH_GPU` mode where each meshlet starts with `seed = 0`.)*

### 5.4 Attribute Post-Filters (`codec_flags[4:2]`)

Applied *after* SIMD delta decode (and *before* encoding):
- **`PostFilterOct` (`0x04`):** Encodes unit normal `n` into octahedral `[i8; 2]` / `[i16; 2]` via `L1` projection (`p = n.xy / (|n.x| + |n.y| + |n.z|)`, folding `n.z < 0` across diagonals) before delta coding so adjacent smooth-surface normals collapse to `0b00`/`0b01` deltas.
- **`PostFilterQuat` (`0x08`):** Smallest-3 quaternion packing (2-bit largest-component index + three `SNORM10` components in 32 bits, reconstructing `w = sqrt(max(0, 1 - a² - b² - c²))`).
- **`PostFilterExp` (`0x10`):** Shared-exponent channel redistribution for `.emf` `[c0, c1, c2]` spectral vectors (stores common `E` byte separately so RGB/spectral mantissas stay delta-coherent).

---

## 6. Bit-Level Triangle Connectivity Codec

### 6.1 Zero-Heap State Machine

```text
next:      u32             = 0
edge_fifo: [(u32, u32); 16] = [(0, 0); 16]   // most recent pushed at index 0
vert_fifo: [u32; 16]        = [0; 16]        // most recent pushed at index 0
```

Whenever a triangle `(a, b, c)` is emitted:
1. Push **reversed directed edges** `(b, a)`, `(c, b)`, `(a, c)` into `edge_fifo` (index 0 = newest, evicting oldest at index 15) so the neighbor sharing an edge gets matching CCW winding automatically.
2. Push newly seen or referenced vertex indices `c` (and `a, b` on non-fast-path opcodes) into `vert_fifo` (index 0 = newest).

*(In `IndexMode = 0` (`LocalU8PerMeshlet`), all indices inside a meshlet are `0..=127`; in `IndexMode = 1` (`BlockU16`), indices are `0..=8_191`.)*

### 6.2 Exhaustive `0x00..=0xFF` Primary Opcode Table

| Opcode Byte | Count | Format | Emitted Triangle `(a, b, c)` & State Update |
|---|---|---|---|
| **`0x00..=0xEF`** | `240` | **1 byte** (`hi = b >> 4` ∈ `0..=14`, `lo = b & 0x0F`) | `(a, b) = edge_fifo[hi]`; if `lo == 0` → `c = next; next += 1`; else `c = vert_fifo[lo - 1]`. Push reversed edges `(c, b), (a, c)` + `c`. |
| **`0xF0`** | `1` | **1 byte** (isolated / start) | `a = next; b = next+1; c = next+2; next += 3`. Push all 3 reversed edges & verts. |
| **`0xF1`** | `1` | `1 B + edge_idx(u8 & 15) + uvarint` | `(a, b) = edge_fifo[edge_idx]`; `c = decode_watermark_zigzag(next, varint)`. |
| **`0xF2`** | `1` | `1 B + vslot(u8 & 15) + 2×uvarint` | `a = vert_fifo[vslot]`; `b, c = decode_watermark_zigzag(...)` (updates `next`). |
| **`0xF3`** | `1` | `1 B + 2×vslot(1 B) + uvarint` | `a = vert_fifo[b1 & 15]`; `b = vert_fifo[b1 >> 4]`; `c = decode_watermark_zigzag(...)`. |
| **`0xF4`** | `1` | `1 B + 3×vslot(2 B)` | `a = vert_fifo[b1 & 15]`; `b = vert_fifo[b1 >> 4]`; `c = vert_fifo[b2 & 15]` (top 4 bits must be `0`). |
| **`0xF5`** | `1` | `1 B + 3×uvarint` | General fallback for arbitrary non-manifold topology: `a, b, c = decode_watermark_zigzag(...)` (guarantees **100% lossless round-trip** on any triangle soup). |
| **`0xF6`** | `1` | **1 byte** (Meshlet Boundary) | Resets `next = 0`, clears `edge_fifo` / `vert_fifo`, advances `meshlet_idx += 1` (used in `LocalU8PerMeshlet`). |
| **`0xF7`** | `1` | `1 B + count(1..=64) + bitmask(ceil(n/8) B) + n×c_mode` | Strip continuation fast-run advancing up to 64 consecutive fan/strip triangles using alternating CCW/CW flip bits. |
| **`0xF8..=0xFF`** | `8` | **Reserved** | **Fail-closed:** reject immediately with `QmshDecodeError::UnsupportedOpcode(op)`. |

### 6.3 Bounded `uvarint` & Watermark-ZigZag Encoding

- **Bounded LEB128 (`uvarint`):** Maximum **3 bytes** (21 value bits, covering `0..=2_097_151`). A 3rd byte with continuation bit `0x80` set fails closed with `QmshDecodeError::MalformedVarint` (eliminates infinite-loop fuzzing vectors).
- **`decode_watermark_zigzag(next, u)`:** `delta = (u >> 1) as i32 ^ -((u & 1) as i32)`. Value `idx = next as i32 - delta`; if `delta == 0`, emit `next` and increment `next += 1`. Fail closed if `idx < 0 || idx >= vertex_count`.

### 6.4 Parallel WGSL `@compute` Unpack (`QMSH_GPU`)

In Mode `0x01` (`QMSH_GPU`), the leading `meshlet_count × 8 B` mini-table provides exact `(vertex_group_offset, index_stream_offset)` entry points per meshlet. Each WGSL `@workgroup_size(16)` (or subgroup) dispatches **one meshlet completely independently**:
- Lanes `0..15` unpack vertex groups via workgroup shared memory (`shift_right_lanes`), writing straight into the meshlet's unpacked vertex scratch or directly feeding culling/shading.
- Lane `0` decodes the `<= 128`-triangle opcode stream into `u8` local indices (`<= 384 B`, fits entirely in registers/workgroup memory).

---

## 7. Zero-Heap `#![no_std]` Rust API, Fail-Closed Validation & `qualia-seal-10d` Integration

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QmshDecodeError {
    BadMagic,
    UnsupportedVersion(u16),
    ReservedBitsNonZero,
    InvalidCodecMode(u8),
    InvalidIndexMode(u8),
    InvalidVertexLayout(u8),
    InvalidVertexStride(u16),
    InvalidMeshletCount(u16),
    WindowLogOutOfRange(u8),       // Must be 0 (raw/gpu) or 10..=17 (zstd wire)
    CountLimitExceeded,
    PayloadLengthMismatch,
    ScratchTooSmall { need: usize, got: usize },
    OutputTooSmall { need: usize, got: usize },
    ZstdDecodeFailed,
    TruncatedStream,
    TrailingBytes,
    UnsupportedOpcode(u8),         // 0xF8..=0xFF
    MalformedVarint,               // > 3 bytes
    IndexOutOfBounds { idx: u32, limit: u32 },
    DirectoryCrcMismatch,
    PayloadCrcMismatch,
}

/// Conservative upper bound for caller-provided Zstd scratch slice (window + FSE/Huffman tables).
pub const ZSTD_FSE_SCRATCH_BYTES: usize = 32 * 1024;
pub const fn qmsh_zstd_scratch_needed(window_log2: u8) -> usize {
    if window_log2 == 0 { 0 } else { (1usize << window_log2) + ZSTD_FSE_SCRATCH_BYTES }
}

/// Strips ONLY the outer Zstd layer (`0x02` -> `0x01 QMSH_GPU`) for direct VRAM upload on H2..H6.
pub fn strip_zstd_to_qmsh_gpu(
    hdr: &QmshV2BlockHeader,
    zstd_payload: &[u8],
    zstd_scratch: &mut [u8],
    out_qmsh_gpu: &mut [u8],
) -> Result<usize, QmshDecodeError>;

/// Full Tier-1 HotZeroHeap decode (`RAW_MMAP`, `QMSH_GPU`, or `QMSH_ZSTD_WIRE` -> unpacked slices).
pub fn decode_qmsh_v2_block(
    hdr: &QmshV2BlockHeader,
    payload: &[u8],
    zstd_scratch: &mut [u8],       // Empty slice allowed for modes 0 & 1
    out_vertices: &mut [u8],       // Exact: hdr.vertex_count * hdr.vertex_stride
    out_triangles: &mut [u8],      // Exact: hdr.triangle_count * (3 or 6)
) -> Result<(), QmshDecodeError>;
```

### Mandatory Fail-Closed Validation Checklist
1. `magic == *b"QMS2"`, `version == 2`, all `reserved* == 0`, unknown `section_flags` / `codec_flags[15:8] == 0`.
2. `block_alignment_shift ∈ {6, 12}`; every `dir[i].byte_offset` aligned and non-overlapping; `directory_crc32c` matches.
3. `window_log2 == 0` for modes `0`/`1`; `10 <= window_log2 <= 17` for mode `2` (hard `<= 128 KiB` window ceiling).
4. `meshlet_count ∈ 1..=64`; `vertex_count`, `triangle_count`, and `vertex_stride ∈ {16, 24, 32}` strictly checked with checked arithmetic.
5. Exact payload consumption (`TrailingBytes` error if unconsumed bytes remain after `triangle_count` triangles).
6. Every emitted triangle index `< vertex_count` (`< 128` in `LocalU8PerMeshlet` mode).
7. Post-decode `crc32c(out_vertices || out_triangles) == hdr.uncompressed_crc32c` (reject on mismatch).

### `qualia-seal-10d` Cook Pipeline CLI Flags (Target `Phase R4`)
```text
seal_10d --qmsh-v2 \
         --qmsh-mode=wire|gpu|raw \
         --qmsh-window-log=16 \
         --qmsh-layout=compact16|standard24|skinned32 \
         --qmsh-block-align=4096 \
         --qmsh-post-filter=oct,quat
```
*(Emits deterministic ascending `SectionType` order; coexists cleanly with `ClusterDag = 23` and `Materials = 13`.)*

---

## 8. Conformance & Cross-ISA Verification Matrix (`Phase R4` Exit Gates)

1. **Full Round-Trip Matrix:** Bit-exact `encode → decode` across all `3 modes (RAW_MMAP, QMSH_GPU, QMSH_ZSTD_WIRE) × 3 layouts (Compact16B, Standard24B, Skinned32B) × 2 DeltaModes` on real botanical, architectural, terrain, and skinned `SKL2` meshes.
2. **Canonical Determinism:** Permuting input section order or parallel worker completion order yields byte-identical `.10d` output and identical `uncompressed_crc32c` / `directory_crc32c`.
3. **Zero-Heap Hot-Path Audit:** `assert_zero_alloc` passes for `decode_qmsh_v2_block` and `strip_zstd_to_qmsh_gpu` inside caller-owned scratch (`<= 160 KiB` total including `128 KiB` window + `32 KiB` FSE tables).
4. **Cross-ISA Bit-Identity:** Identical decoded byte outputs across `scalar Rust == wasm32 simd128 == AVX2 == NEON == WGSL @compute` (`QMSH_GPU` unpack validated under `prism` `ValidationFlags::all()`).
5. **Byte-Range Progressive Streaming (`KLOD3 → KLOD0`):** Verify fetching a single `4 KiB`-aligned `QMS2` block over HTTP `206` Range decodes cleanly without reading adjacent blocks or the full container.
6. **Adversarial Negative & Fuzz Suite:** Reject `window_log2 = 18`, reserved opcodes `0xF8..=0xFF`, 4-byte malformed varint, out-of-bounds index, truncated Zstd/vertex/index stream, trailing garbage byte, non-zero reserved field, and single-bit CRC-32C flip — plus verify lossless handling of degenerate non-manifold triangle soups via opcode `0xF5`.
