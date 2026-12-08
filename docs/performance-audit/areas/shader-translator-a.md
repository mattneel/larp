# Area: shader-translator-a

Scope: `crates/larp-shader/build.rs`, `src/bvh.rs`, `src/dxbc.rs`, `src/dxil.rs`, `src/emit/alike.rs`, `src/emit/bitcode.rs`, `src/emit/bitcode/{opt,pairs}.rs`, `src/emit/buffer_tests.rs`, `src/emit/by_hash.rs` and `src/emit/by_hash/*`, `src/emit/{container,counted,halves,host,intersect}.rs`, `src/emit/lower.rs` (all 15,955 lines).

Everything in this area runs when a shader is translated (start-up, loading, or first sight; the result is cached on disk). What reaches frame time is the DXIL it emits, which the host GPU runs for every thread of every draw and dispatch. Two facts checked once and used throughout:
- `host_uses_wave32()` is `HOST_MAX_WAVE.load(..) == 32` (lower.rs:2475-2485), and larp-gpu sets it from the adapter: `larp_shader::emit::set_host_max_wave(o1.WaveLaneCountMax);` (crates/larp-gpu/src/host.rs:3125). On the shipped NVIDIA GPU this is 32, so every "console wave64 compute program split into two host waves of 32" form below is live in the shipped program.
- `shader_opt()` is every pass when `LARP_SHADER_OPT` is unset (mod.rs:181-209: "unset: every pass"), which the launcher does not set. So the `FIRST` and `FIXED` passes of bitcode/opt.rs are on.

## Reports read
| slice id | lines of the report | findings in it |
|---|---|---|
| larp-shader-001 | 59 | 3 (F1-F3) |
| larp-shader-002 | 152 | 11 (F1-F11) |
| larp-shader-003 | 119 | 7 (F1-F7) |
| larp-shader-004 | 105 | 7 (F1-F7) |
| larp-shader-005 | 206 | 16 (F1-F16) |
| larp-shader-006 | 197 | 15 (F1-F15) |
| larp-shader-007 | 196 | 15 (F1-F15) |
| larp-shader-008 | 136 | 10 (F1-F10) |
| larp-shader-009 | 132 | 9 (F1-F9) |
| larp-shader-010 | 153 | 11 (F1-F11) |
| total | 1,455 | 104 |

## Ranked findings that apply to the shipped program
| rank | title | where (path:lines) | runs | estimated cost at the scale above, with the arithmetic | kind | verdict | slice finding ids |
|---|---|---|---|---|---|---|---|
| 1 | Every 16-bit float result is computed in f32 and rounded back to f16 bit by bit in integers; packed `v_pk_*_f16` does it twice | crates/larp-shader/src/emit/lower.rs:5067-5147 (`f16_narrow`/`f16_bits`), 11594-11609, 11925-11937, 10830-10909, 3611-3625 | per thread, per f16 / packed-f16 VALU instruction, in every draw and dispatch whose programs use them | `f16_bits` to nearest even is about 40 integer ops (5079-5146) plus one `legacyF16ToF32` per source; one `v_pk_fma_f16` becomes about 80-90 host instructions where the console runs 1. The frame share is not in the code: e.g. a full-screen pass at the 2227x1252 render size (by_hash/code.rs:636-637) with 50 packed f16 ops a pixel would add 2.8 M x 50 x ~88 ≈ 12 G ops ≈ 0.8 ms at ~15 T ops/s. | GPU time | confirmed (mechanism and per-op count; share of f16 code cannot tell) | 006-F1, 009-F1 |
| 2 | Console wave64 compute programs split into two host waves of 32: a full group barrier before every LDS access (writes and atomics always; reads after a write) | lower.rs:7402-7422 (emission), 2805-2897 (when), 2091-2167 (`lds_left_out`) | per thread, at every `ds_*` access of each split-LDS program, in every dispatch of it | one `barrier` (mode 1\|8, group sync + LDS fence) per LDS access the console runs barrier-free; an LDS loop with N accesses an iteration gets N group syncs an iteration. How many of the ~860 programs a frame take this form is not in the code (`lds_counts`, lower.rs:7409, would show it). | GPU time | confirmed; narrower than 005-F1 says: only programs with cross-lane code (`console_lanes`) or a group of 33-64 threads with LDS (2805), not routed to `own_barriers` | 005-F1, 005-F3, 006-F4, 007-F1 |
| 3 | Wave-wide values crossing the two host halves of a console wave go through LDS with two group barriers each (lane reads, first-lane reads, ballots/masks as data, wave-wide branches, SCC as data, wave reductions); a guarded first-lane read costs four | lower.rs:5485-5522 (`exchange_halves`), 11055-11077 (`v_readlane_b32`), 11161-11191 (`v_readfirstlane_b32`), 5553-5624 (`scc_some`, `wave_wide`), 6703-6765 (batched lane reads), 3479-3607 (reductions) | per thread, at each such console instruction, in every dispatch of an `exchange` program (wave64, crosses halves, group > 32) | 2 group barriers + 1 LDS store + 2 LDS loads per exchange (4 barriers for a guarded `v_readfirstlane_b32`, 4 for an f64 wave sum), where the console needs none; a ballot or lane read inside a loop pays this every iteration for the whole group. Count of such programs and exchanges a frame not in the code. | GPU time | confirmed | 005-F2, 003-F2, 006-F5, 007-F3, 007-F5, 009-F2, 009-F3 |
| 4 | Typed-format vertex fetch (`tbuffer_load_format_*`) converted in ALU, bit-exact, instead of by a typed load | lower.rs:8799-8944 (`format_load`), 8965-9009 (`norm_quotient`), 9015-9082 (`exact_norm`); caller 14227-14238 | per vertex per attribute in every vertex/mesh program (mod.rs:48-57), and per typed-format heap load in compute (mod.rs:65-67) | about 24 ops per 8-bit UNORM channel (norm_quotient ~20, extract 2, end-point select 2), ~96 for an 8_8_8_8 colour; SNORM and 10-bit add a constant `udiv`. Assumed 15 M vertex invocations a frame x ~150 extra ops ≈ 2.3 G ops ≈ 0.15 ms (vertex count is an assumption, not measured) | GPU time | confirmed, but smaller than "high": ~0.1-0.3 ms by the arithmetic | 008-F1, 003-F5 |
| 5 | Samplers chosen by a wave-uniform branch: the texture is sampled once per candidate sampler and each channel picked by compare+select | lower.rs:13136-13142, 13527-13535, 13583-13593; list by_hash/chosen_samplers.rs:5-55 | per pixel / domain-shader vertex of the 40 listed programs (PS_TexturedDeferred, PS_TexturedLit_*, PS_PuddleDetect, PS_MirrorReflectionTexturedDeferred, MST_DS_TerrainTransform, MST_DS_CascadeShadows_PNTriTexture), at 1-3 sample sites each | one extra full sample per site, same coordinates (texels mostly shared). Render size 2227x1252 ≈ 2.8 M px; assume ~5 M invocations of these programs x up to 3 sites = 15 M extra samples ÷ ~0.5 T bilinear texels/s ≈ 30 µs, up to ~0.2 ms with trilinear/anisotropic filtering | GPU time | confirmed, but smaller: tens of µs to ~0.2 ms, not a doubling of whole draws | 003-F1, 010-F1 |
| 6 | Every float min/max carries a signed-zero fix-up; `v_med3` is 5 min/max + 3 integer NaN tests | lower.rs:5031-5045 (`max_min`), 5198-5211 (`med3`), 5219-5226 (`fract`); callers 10508-10509, 10708-10715, 11621-11622, 11652-11659, 11929-11930 | per thread per `v_max/min[3]_f32/f16`, packed min/max, `v_med3_*`, `v_fract_*` | +6 ALU per min/max (12 for max3/min3), ~14 for med3 where the console runs 1. Instruction counts per frame not in the code. | GPU time | confirmed (cost per op); share cannot tell | 006-F2, 006-F3, 009-F4 |
| 7 | Every program `s_barrier` in a program that has any buffer/image store or atomic carries a device-scope UAV fence | lower.rs:7459, 389-392 | per thread per console `s_barrier` of such programs, every dispatch | mode 1\|2\|8: bit 2 is the global UAV fence; a group-scope one (4) gives the group what the console's waits give. Cost per barrier depends on outstanding stores; count not in the code. | GPU time | confirmed; cost cannot tell | 005-F4, 007-F6 |
| 8 | Precise f32 division emulated step by step (`v_div_scale` x2, `v_div_fmas`, `v_div_fixup`) | lower.rs:10519-10667 | per thread per division the console compiler expanded | div_scale ~35 ops (10521-10585), div_fmas ~9 (10599-10616), div_fixup ~30 (10618-10666): ~110 ops plus the rcp/fma core for one `a/b`, against ~10 on the console. Count not in the code. | GPU time | confirmed; share cannot tell | 008-F6, 009-F5 |
| 9 | Each access to title memory by address does a dependent directory load, a URem, a guarded fault store and a non-uniform heap handle; `s_load_dwordx16` does it 4 times | lower.rs:4397-4465 (`memory`), 4470-4539, 4744-4788 (`memory_smem`) | per thread per `global_*` / by-address `s_load_*` of title memory (BVH walks per the comment at 4427-4431) | two serial memory round trips per access instead of one, ~10 ALU, a branch; count not in the code | GPU time | confirmed; share cannot tell | 006-F6 (and 004 note on `URem`) |
| 10 | Ray/node test (`image_bvh*_intersect_ray`) emulated per lane in software | crates/larp-shader/src/emit/intersect.rs:146-216, 291-400, 409-540 | per thread per node a ray-traversal loop visits (ray tracing is on) | per node: directory lookup, 6-7 loads (triangles: a dependent chain of 4), ~100-150 ALU, box and triangle paths in separate blocks; inherent to having no host equivalent of the console instruction | GPU time | confirmed; share cannot tell | 004-F2 |
| 11 | 32-bit box nodes in title memory look the directory up a second time though the node crosses a 64 KiB page at 1 of 1,024 positions | intersect.rs:223-241, 304 | per thread per kind-5 box node visited | one more dependent directory load, URem, guarded store and non-uniform handle per box32 node test (a second dependent stage in each traversal step) | GPU time | confirmed | 004-F1 |
| 12 | A constant table appended to the code becomes a dynamically indexed constant array, kept per thread in local memory on NVIDIA | lower.rs:3129-3205 | per thread per read of the code table (callers 3260, 8261, 8759) | 165 / 158 dwords (~660 B) per thread for the two programs named (down from 4,432/4,592 dwords, comment 3149-3156); each read a local-memory access + 4 ALU | GPU time / memory | confirmed, but smaller than before the fix the comment records; programs affected beyond the two named cannot tell | 006-F7 |
| 13 | Stripped forms (skips / early-outs left out) run regions for waves with no lane, and a VCC-tested loop can run to the 4,096-iteration compute limit | by_hash.rs:225-230, 245-253, 408-417; mod.rs:628-634; lower.rs:14842-14845 | per dispatch of programs that end in a stripped form (26 named in idle_lds_reads.rs, incl. CS_GenerateShadowMasks, CS_TV_Tiled, CS_Tiling_Generate_Opaque) | the region's work for every empty wave; up to 4,096 iterations with their barriers for a wave that never meets its exit | GPU time | confirmed (mechanism); which programs and how many empty waves cannot tell | 003-F3 |
| 14 | Byte and 16-bit buffer stores done as two (or four) global atomics | lower.rs:14030-14057 | per thread per `buffer_store_byte/short` | 2 L2 atomics (4 when a short straddles) for one store; lanes packing adjacent bytes serialise on one dword; count not in the code | GPU time | confirmed; share cannot tell | 010-F3 |
| 15 | Mesh programs declare their maximum vertex/primitive counts and cull unused primitives one by one | lower.rs:6326-6393 | per mesh group of every mesh draw | `SetMeshOutputCounts(max_vertices, max_primitives)` instead of the real counts, plus `ceil(max_prims/threads)` `emitIndices` per lane; count of mesh draws not in the code | GPU time | confirmed; share cannot tell | 007-F7 |

## Details

### 1. Every 16-bit float result is computed in f32 and rounded back to f16 bit by bit in integers
- What the code does: each f16 source is widened with `legacyF16ToF32`, the operation runs in f32, and the result goes through `f16_bits`: `fn f16_bits(&mut self, f: V, rtz: bool) -> V {` (lower.rs:5077), which builds the normal path, the denormal path with its own sticky/tie logic, overflow, infinity and NaN selects, and the sign OR. The 16-bit VALU path ends every result with `let h = l.f16_narrow(f);` (lower.rs:11607); packed math does `self.f16_narrow(f)` once per half (lower.rs:11937).
- Why it costs: one console `v_pk_*_f16` becomes about 2 x (2 conversions + op + ~40 integer ops) ≈ 80-90 host instructions. The reason is stated at lower.rs:5072-5076: "the host's own conversion rounds as it likes (D3D lets `f32tof16` round toward zero; NVIDIA's, AMD's and WARP's do)".
- Re-read: lower.rs:5058-5147 (counted ~40 ops on the round-to-nearest path: 5082-5146), 11594-11609 (`float_result` narrows every f16 result, including `v_cvt_f16_f32` at 11610-11612 and min/max at 11621-11622), 11925-11937 (packed path, one narrow per half). No early-out; nothing in bitcode/opt.rs folds it unless the operand is a constant (opt.rs `FOLD`).
- How sure: the per-instruction cost is read. The share of f16 instructions in the title's hot programs is not in the code; the example in the table (50 packed ops a pixel at 2.8 M px ≈ 0.8 ms) is an assumption. It is high by the rubric because it multiplies ALU work by tens for every f16 instruction of every program.
- Fix direction: keep f16 chains in f32 and narrow only where the bits are observed (stores, bit ops, packs read as integers); or emit native 16-bit arithmetic (SM 6.2), which rounds to nearest even in hardware, and keep the exact sequence only by hash or for the RTZ mode.

### 2. A group barrier before every LDS access in console wave64 programs split into two host waves
- What the code does: `let mut lds_barrier = self.split_lds && matches!(inst.fields, Fields::Ds { .. }) && !(name.starts_with("ds_swizzle") || name.contains("permute"))` … `self.s.op(self.cur, "barrier", Attr::NoDuplicate, void, 80, &[mode]);` with `const MEETING_MODE: u32 = 1 | 8;` (lower.rs:7402-7422, 1920). Only reads with no write since the last meeting are left out (`lds_left.reads`, 7408).
- Why it costs: every LDS access the console runs barrier-free inside one wave becomes a whole-group sync plus LDS fence; a group of 256 threads (8 host waves) waits at each write though only the two halves of one console wave need ordering.
- Re-read: lower.rs:2805-2897: the split is taken when `wave == 64 && host_uses_wave32() && (console_lanes || one_wave && s.lds_dwords > 0)` and then `split_lds = s.lds_dwords > 0 && group > 32 && !own_barriers;` (2887). `emit_forms` emits this "original" form first and keeps it whenever it gets to 32 lanes (mod.rs:563-573); LOCAL_WAVES / lane pairs / OWN_BARRIERS avoid it only for programs listed by hash. `lds_left_out` (2091-2167): `LdsUse::Write => dirty = true,` — writes are never put in `reads`, so a write's barrier stays even right after a meeting with no LDS access since (the 005-F3 point; it applies, but only where a write directly follows a meeting).
- How sure: the barrier per access is read. 005-F1's "every program with LDS and groups larger than 32" is too broad: the program also needs cross-lane code (`console_lanes`, 2781-2792: DPP, `v_readlane`, `ds_swizzle`, masks as data, wave-wide branches) or a group of 33-64 threads. How many of the ~860 compute programs a frame are in this form is not in the code; `lds_counts` (7409) counts the barriers kept/left per translation and would settle it.
- Fix direction: dependence-based placement (a barrier only between a write and a later access that can cross halves), skip a write's barrier when nothing touched LDS since the last meeting, or extend the lane-pair form (one host thread carries both console lanes, no per-access barrier) beyond its by-hash list.

### 3. Wave-wide values crossing the two host halves go through LDS with two group barriers each
- What the code does: `exchange_halves` stores this half's value, `self.group_sync(at);`, loads both dwords, and `// the slots are written again only after every thread read them` `self.group_sync(at);` (lower.rs:5503-5521). `v_readlane_b32` across halves: guarded store, `self.group_sync(c2);`, load, `self.group_sync(c2);` (11064-11077). `v_readfirstlane_b32` under a guard: `let (lo_has, hi_has) = self.exchange_halves(c, has);` `let (lo, hi) = self.exchange_halves(c, mine);` (11183-11184): four barriers. `scc_some` and `wave_wide` exchange once each (5577, 5619).
- Why it costs: on the console these are register operations inside one wave. Here each is two whole-group barriers; a ballot or lane read inside a loop pays them every iteration, for every wave of the group.
- Re-read: lower.rs:5485-5522 (`small` groups ≤ 32 and `local` forms skip the exchange: 5490-5502), 2898-2905 (`exchange` set when the code `crosses` halves), 11030-11081, 11144-11197 (the unguarded fast path at 11172-11179 needs `shader_opt() & FIRST`, on by default: mod.rs:181-209), 5553-5624. Batching (6703-6765) is only for BATCHED_LANE_READS, one hash (by_hash.rs:277-280; `batch` used at 2908). The shortcut at 1280-1281 ("loop-carried values never do" count as uniform) keeps loop-carried first-lane reads on the exchange path.
- How sure: the barriers per exchange are read; the number of `exchange` programs and exchanges a frame is not in the code.
- Fix direction: batch every block's exchanges behind one barrier pair (generalise `lane_reads`), alternate two slot pairs instead of the second barrier, pack `has` and `mine` into one exchange, let loop-carried values count as uniform when all incoming values are, or use lane pairs.

### 4. Typed-format vertex fetch converted in ALU
- What the code does: `format_load` issues one `rawBufferLoad` and per channel shifts, masks and converts; UNORM/SNORM up to 16 bits go through `let q = self.norm_quotient(field, w);` (lower.rs:8866), widths 11 and 12 through `exact_norm` (two `UDiv`/`URem` pairs, a seven-step compare/select loop). The design note says the title's mesh and vertex programs fetch with `tbuffer_load_format_*` and "the translation reads raw bytes and converts them itself" (mod.rs:48-53).
- Why it costs: a typed view converts in the texture unit for free; here ~24 ops per 8-bit UNORM channel. For 8- and 16-bit widths `r = 2^32 mod d` is 1 (no division); 10-bit UNORM and SNORM widths divide by a constant.
- Re-read: lower.rs:8799-8944, 8965-9009, 9015-9082; caller 14227-14238 sends every format load here.
- How sure: per-channel cost read. Vertex invocations a frame are not measured: with an assumed 15 M invocations and ~150 extra ops each, 2.3 G ops ≈ 0.15 ms on a ~15 T ops/s GPU; 30 M would be ~0.3 ms. Medium, not high.
- Fix direction: bind typed views for the formats the host converts exactly enough (8/16-bit), keep the exact quotient only where truncation matters (the comment names a material index in a vertex colour's alpha).

### 5. Samplers chosen by a wave-uniform branch sample once per candidate
- What the code does: `for &sh in &shs { args[1] = sh; rs.push(self.s.op(c, op_name, Attr::ReadOnly, self.s.t.res_ret, opcode, &args)); }` (lower.rs:13530-13533), then per channel `let is = self.s.m.cmp(c, pred::EQ, edge, k); x = self.s.m.select(c, is, y, x);` (13590-13591).
- Why it costs: every listed site issues a second full sample (filtering included) at the same coordinates.
- Re-read: lower.rs:13136-13142 (`chosen_samplers` gives the handles), 13527-13537, 13583-13593; by_hash.rs:288-294 ("The host has no sampler handle that control flow picks (neither a phi nor a select of handles), so the program does not translate otherwise"); by_hash/chosen_samplers.rs:5-55 (40 programs, 1-3 sites each; "101 places in the 40").
- How sure: the doubling is read. Its size: the second sample reads the same texels except at edges, so it costs texture issue/filtering, not bandwidth. At the 2.8 M px render size, ~5 M invocations x ≤ 3 sites ≈ 15 M extra samples ≈ 30 µs of texture throughput (~0.2 ms with anisotropic filtering). Medium, not the "high" both readers gave.
- Fix direction: the edge number is wave-uniform (a scalar branch on the console), so branch on it with one sample per arm.

### 6. Float min/max signed-zero fix-up and `v_med3` NaN tests
- What the code does: `let r = self.binary(if max { 35 } else { 36 }, a, b);` then OR/AND of the bit patterns, compare with 0, select (lower.rs:5031-5045); `med3` is 5 FMin/FMax, three `is_nan_f32` integer tests and a select (5198-5211).
- Why it costs: about +6 ops per min/max (twice for max3/min3), ~14 per med3, on some of the most frequent ALU instructions (clamps, `max(x, 0)`).
- Re-read: callers 10508-10509, 10708-10715, 11621-11622, 11652-11659, 11929-11930 (grep). Every call is unconditional.
- How sure: per-op cost read; counts per frame not in the code.
- Fix direction: plain FMax/FMin where the operand is known non-zero or the sign of zero cannot be observed; `min(max())` for med3 where NaN behaviour does not matter.

### 7. Global UAV fence on every program barrier of a storing program
- What the code does: `let mode = if self.writes_uavs { 1 | 2 | 8 } else { 1 | 8 };` (lower.rs:7459), with `writes_uavs` true when any Image/Buffer instruction's name contains "store" or "atomic" anywhere in the program (389-392).
- Why it costs: bit 2 is the device-scope UAV fence; the group only needs the group-scope one (bit 4). A device-scope fence waits for the thread's outstanding UAV writes to reach device scope at every barrier, including barriers no store precedes.
- Re-read: lower.rs:7449-7466, 380-392.
- How sure: the mode is read; the cost per barrier is hardware-dependent and the count is not in the code.
- Fix direction: mode 1|4|8, and only on barriers a UAV write can reach since the previous one.

### 8. Precise f32 division emulated step by step
- What the code does: `"v_div_scale_f32" => {` builds exponent extraction and tiny/huge classification (lower.rs:10519-10597); `v_div_fmas_f32` (10599-10617); `v_div_fixup_f32` rebuilds every special case: `let r = self.s.m.select(c, q_nan, signed_inf, signed_q);` … `let r = self.s.m.select(c, n_nan, n_qnan, r);` (10659-10664).
- Why it costs: ~110 host ops for the sequence the console runs in ~10 instructions.
- Re-read: lower.rs:10515-10667.
- How sure: read; how many divisions the title's programs contain is not in the code.
- Fix direction: recognise the fixed `div_scale … div_fixup` idiom and emit one host `fdiv` (with a NaN/Inf fix-up if needed).

### 9. Title-memory accesses by address: dependent directory lookup per access
- What the code does: `let entry = self.s.op(c, "rawBufferLoad.f32", Attr::ReadOnly, res, 139, &[directory, at, iu, both, align]);` (lower.rs:4417-4424), `let place = self.s.m.bin(c, Bin::URem, page, places);` (4438), a guarded `rawBufferStore.i32` fault note (4446-4455), then `let h = self.s.heap_handle(c, slot, false, true, (11 | 0x1000, 0));` (4460, non-uniform). `memory_smem` calls `memory_load` per group of 4 dwords (4779-4786).
- Why it costs: every read of title memory is two serial loads; a pointer-chasing walk doubles its latency per node. The scalar (uniform) address of an `s_load` still gets a per-lane, non-uniform handle and up to 4 lookups for x16.
- Re-read: lower.rs:4389-4465, 4744-4788.
- How sure: read; counts not in the code.
- Fix direction: one lookup per scalar load (all 16 dwords, they can cross at most one page), `nonuniform = false` for scalar addresses, reuse the entry when consecutive accesses share a page.

### 10. Ray/node test emulated per lane
- What the code does: `let (handle, byte) = self.memory(low, high, guard);` (intersect.rs:161), then a branch to `bvh_boxes` / `bvh_triangle` (176-193): node loads, slab tests, a sorting network, or a dependent triangle chain.
- Why it costs: the console's one instruction becomes a dependent load chain plus ~100-150 ALU per node per lane; mixed node kinds in a wave run both paths.
- Re-read: intersect.rs:140-216, 291-313.
- How sure: read; the number of node tests a frame (ray tracing is on) is not in the code. Largely inherent; fixes are partial (finding 11, per-ray values in 004-F3).
- Fix direction: cut the dependent chain (finding 11; one lookup per structure when its nodes lie in one copy), keep 16-byte grouped loads.

### 11. Second directory lookup for every 32-bit box node
- What the code does: `NodeAt::Memory { low, high, .. } => *second.get_or_insert_with(|| { let (low, high) = self.address_plus(low, high, 64); // Every lane in this block runs the instruction. let (handle, byte) = self.memory(low, high, None);` (intersect.rs:235-238). `bvh_boxes` reads 24 dwords from byte 16 (`let words = self.bvh_node_words(at, None, 16, 24);`, 304), so the loads at node bytes 64-111 always take this path.
- Why it costs: a node is 64-byte aligned (`(pointer >> 3) << 6`, 266-283), so its second half is in another 64 KiB page only when the node starts at page byte 0xFFC0; every other box32 test pays a second dependent directory load, URem, guarded store and non-uniform handle.
- Re-read: intersect.rs:219-264, 266-284, 291-308.
- How sure: read; frequency follows ray tracing's node visits (not in the code).
- Fix direction: reuse the first lookup's `(handle, byte + 64)` unless `(low & 0xFFFF) == 0xFFC0`, as `memory_group` already does ("Only the crossing path looks up a second page", lower.rs:4469).

### 12. Code table as a per-thread local array
- What the code does: `let g = self.s.m.constant_global("code", init);` and per read `let at = self.s.m.element(c, g, index); Ok(self.s.m.load(c, at))` (lower.rs:3189, 3203-3204).
- Why it costs: the comment records "The host keeps the array per thread in local memory (NVIDIA: 17744 and 18384 bytes), and that times the card's resident threads passes 2^32 bytes." (3154-3156); after the fix the two named programs keep 165 and 158 dwords.
- Re-read: lower.rs:3125-3205.
- How sure: mechanism read; the remaining ~660 B per thread is far below the recorded case. Which other programs read code tables is not in the code.
- Fix direction: serve the table from a constant buffer or raw SRV bound once per pipeline; fold constant-index reads to literals.

### 13. Stripped forms run regions for empty waves
- What the code does: when the original form stays at 64 lanes, `emit_forms` tries `ir::without_early_outs` and `ir::without_skips` (mod.rs:628-634, 646-652). by_hash.rs:225-230 records that in such a form "a loop left by a VCC test … never ends, since no lane's compare can hold. It runs to the iteration limit with every group barrier inside it". The fix (`STRIPPED_GONE`) is "Keyed by hash so that no other program reaches the code" (by_hash.rs:414).
- Why it costs: waves the console sends past a region run it; a loop with no exit for an empty wave runs to 4,096 iterations (`LOOP_LIMIT => 1 << 12`, lower.rs:14845) in compute.
- Re-read: mod.rs:563-748, by_hash.rs:225-253, 408-426, lower.rs:14842-14845.
- How sure: mechanism read; which programs land in stripped forms and how many of their waves are empty is decided at translation time and not visible. A diagnostics build with `LARP_LOOP_REPORT` (lower.rs:14850-14858) reports loops that hit the limit.
- Fix direction: make the "gone" behaviour the default for every stripped form.

### 14. Narrow buffer stores as atomics
- What the code does: `for (op, x) in [(and, keep), (or, set)] { let args = [h, op, aligned, iu, iu, x]; self.s.op(self.cur, "atomicBinOp.i32", Attr::NoUnwind, i32t, 78, &args); }` (lower.rs:14042-14046), and a second pair when a short straddles (14047-14055).
- Why it costs: two L2 atomics for one store; adjacent-byte writes of one wave serialise on a dword.
- Re-read: lower.rs:13994-14058.
- How sure: read; the number of narrow stores is not in the code.
- Fix direction: native 16-bit raw stores for aligned shorts; combine bytes within the wave and store whole dwords where lanes cover them.

### 15. Mesh programs output their declared maxima
- What the code does: `self.s.op(e, "setMeshOutputCounts", Attr::NoUnwind, void, 168, &[v, p]);` with `v`, `p` the declared maxima (lower.rs:6358-6363), then each lane `emitIndices` for `mesh.max_primitives.div_ceil(threads.max(1))` primitives (6371-6391). The shortcut comment: "this costs the host the unused vertex and primitive slots. Pass the program's own counts if that shows in frame time." (6328-6330).
- Re-read: lower.rs:6323-6393.
- How sure: read; how full the title's meshlets are and how many mesh draws a frame there are is not in the code.
- Fix direction: broadcast the allocating lane's counts (wave read) before `SetMeshOutputCounts`.

## Only with a switch or in diagnostics builds
| title | where | which switch or build | cost when on | ids |
|---|---|---|---|---|
| Every unguarded `v_readfirstlane_b32` in an exchanging program asks which half has a lane: two exchanges, four group barriers | lower.rs:11172-11191 | `LARP_SHADER_OPT` set to a value without bit 32 (`FIRST`) (mod.rs:181-209) | +2 group barriers per such first-lane read, on top of finding 3 | 009-F3 |
| Clean-up passes of bitcode/opt.rs dropped (dead code, folding, read reuse, `FIXED`) | mod.rs:194-209; bitcode/opt.rs:464-472 | `LARP_SHADER_OPT=0` or a partial mask | the emitted module as the lowering made it: repeated host-table reads per block (see 008-F2) and dead code stay; size not in the code | 002 (notes) |
| Loop report: lanes stopped by the loop limit write which program and loop | lower.rs:14850-14858 | `diagnostics` feature with `LARP_LOOP_REPORT` | one compare and a guarded block per back edge of every counted loop | 010 (notes) |
| Offline `translate` check makes a root signature (and a stub vertex shader) per shader | crates/larp-shader/src/emit/host.rs:242-249, 299-307, 392-403, 503-530 | only the `larp translate` command and tests (apps/larp/src/translate.rs:590-596), not the game | offline tool time | 004-F7 |

## Rejected or downgraded
| slice finding id | what it claimed | why it is wrong or smaller, with the lines that show it |
|---|---|---|
| 003-F1, 010-F1 | high: every sample at the 101 chosen-sampler sites issues two samples, doubling texture work for a class of draws | Mechanism confirmed (lower.rs:13530-13533). Smaller: 1-3 sites per program (by_hash/chosen_samplers.rs:16-55), same coordinates and mostly the same texels; ~15 M extra samples ≈ 30 µs (≤ ~0.2 ms with anisotropic filtering) at the 2.8 M px render size → medium. |
| 008-F1 | high: vertex fetch conversion raises ALU across the whole draw class | Confirmed (lower.rs:8799-8944), but by the arithmetic (~150 extra ops a vertex, ~15-30 M vertex invocations assumed) ≈ 0.15-0.3 ms → medium. |
| 005-F1 | split applies to "every console wave64 compute program with LDS and group > 32" | Narrower: lower.rs:2805 requires `console_lanes \|\| one_wave && s.lds_dwords > 0`, i.e. cross-lane code or a group of at most 64; severity kept (rank 2). |
| 007-F2 | medium: every wave64-on-wave32 program starts with an LDS store, a group barrier and an atomic | Confirmed, but once per thread group at entry: `wave_base` is cached (`if let Some(v) = self.wave_base { return Some(v); }`, lower.rs:5407-5409) → low (merged with 002-F3). |
| 007-F4 | medium: the "gone" answer costs two barriers and group/32 LDS loads per thread at each asked branch | Only for the 51 STRIPPED_GONE programs: `left: if crate::ir::gone_on() { left } else { Vec::new() }` (lower.rs:387) and `gone_slot` needs `!fixed.left.is_empty()` (2932); `gone_on` is set by `ir::with_gone(by_hash::stripped_gone(c), …)` (mod.rs:520). The loads are the same addresses in every lane, and the mechanism replaces running the whole region (finding 13) → low. |
| 008-F2 | medium: each block re-emits the SLOT_TABLES → SLOT_SHIFTS chain because the caches are keyed by the block | The per-block caches are as read (lower.rs:9201, 9834), but bitcode/opt.rs `FIXED` (on by default) reuses reads of `[SLOT_TABLES, SLOT_SHIFTS, SLOT_STRIDES]` across dominated blocks even in storing programs (opt.rs:916-955, 966). What remains is one or two dependent loads per descriptor from small host tables (not hoisted out of loops, 002-F2) → low, merged with 003-F6 and 010-F10. |
| 008-F3 | medium: table constants read with raw loads instead of a constant buffer | Path confirmed (lower.rs:9569-9621). The load is at a wave-uniform address (one transaction a wave) and repeats within a block are merged (`LOADS`); the difference from a CBV is latency, not shown to matter → low. |
| 008-F9 | medium: joined descriptors become NonUniformResourceIndex handles outside single-wave compute | Confirmed for Phi/Select sources not proven alike (lower.rs:9279-9291, 9320-9336). In practice the index is the same in every lane (the console holds it in SGPRs), so a driver scalarisation loop runs once; the count of such joins is not in the code → low. |
| 005-F6 | medium: a failed phi relowers the whole program, once per bad value | Confirmed (lower.rs:115-127), but translation time only, cached on disk; it lengthens loading, not frames → low. |

## Low findings
Translation-time CPU (start-up, loading, first sight; disk-cached):
- `alike::find` rebuilt from scratch every widening round, with a whole-program fixed point allocating per instruction per round | crates/larp-shader/src/emit/alike.rs:143-188, 260-478, 504-510 | 001-F1
- Bitcode CFG analysis (RPO, preds, dominators) done up to three times per program | crates/larp-shader/src/emit/bitcode.rs:718-727, 1044-1077 | 001-F2
- Any translator source change invalidates every cached translation (whole-source digest is the cache key) | crates/larp-shader/build.rs:36-45 | 001-F3
- `optimise` rebuilds effects, dominator tree, `stores_to_buffers`, `fixed_funcs` and per-instruction vectors in each of up to 4 rounds | bitcode/opt.rs:464-482, 880-914, 960-967 | 002-F6
- `InstSet::clear` fills its whole table after every effectful instruction | bitcode/opt.rs:299-305, 1056, 1143-1145 | 002-F7
- Phi deduplication allocates, sorts and hashes a `Vec` key per phi | bitcode/opt.rs:1058-1086 | 002-F8
- `resolve` follows replacement chains without path compression | bitcode/opt.rs:389-397 | 002-F9
- `pair_lanes` fixpoint re-walks the module and string-matches function names per instruction | bitcode/pairs.rs:160-168, 206-290 | 002-F10
- Lane-pair rewrite clones blocks and instructions and allocates per instruction | bitcode/pairs.rs:593-711 | 002-F11
- Container hashed (blake3, FNV) and decoded several times per shader for the cache key and rule lookups | by_hash.rs:428-465; mod.rs:520-658 | 003-F7
- Counted-loop detection steps up to 2^20 passes per loop header per form | crates/larp-shader/src/emit/counted.rs:30, 225-232 | 004-F4
- Halves analysis allocates per reader site (`operand_reads` returns a `Vec`) and redoes walks per access | crates/larp-shader/src/emit/halves.rs:41, 117-120, 181-184 | 004-F5
- Signature/PSV building: quadratic name sharing and a `Vec` per element | crates/larp-shader/src/emit/container.rs:79-82, 237-246, 305-307 | 004-F6
- A failed phi relowers the whole program, once per bad value (downgraded) | lower.rs:110-143 | 005-F6
- `scalar_made` re-walks the CFG and allocates inside its fixed point | lower.rs:1406-1547 | 005-F7
- `branch_regions` back-walk scans every block for predecessors | lower.rs:986-1004 | 005-F8
- Post-dominators and lane regions recomputed by each analysis | lower.rs:877-893, 1034-1052, 1142-1208 | 005-F9
- `quad_blocks` allocates per block per round | lower.rs:1068-1112 | 005-F10
- `scalar_escapes` walks the whole program once per lane branch | lower.rs:1164-1189 | 005-F11
- `wave_local` clones its state map each pass and allocates three `Vec`s per instruction | lower.rs:1617-1643, 1900-1915 | 005-F12
- `lane_uniform` clones operand lists and collects reads per operand | lower.rs:1295-1316 | 005-F13
- `packed_half` rebuilds the packed layout per half | lower.rs:2533-2591 | 005-F14
- `lds_left_out` fixed point in block-index order, rescanning every instruction, a `HashSet` per block | lower.rs:2099-2165 | 005-F15
- Lowering maps use std SipHash for small integer keys; `format!` op names | lower.rs:9, 113-114, 223-235, 310-327, 497-503, 3005-3122, 3437-3532 | 005-F16, 006-F15
- Linear scans and per-call clones/allocations in lowering helpers (`ir_block`, `quad_lanes`, `lane_reads`, `first_thread_init`, `twin`, `lane_copied`, `per_vertex`, `image_load_read_as_int`, `buffer` name `replace`, `live_edges` per round) | lower.rs:5474-5481, 6518, 6710-6727, 7594-7630, 8477-8486, 9112-9168, 9420-9443, 12718-12801, 13657-13684, 13819, 14572, 14936-14992 | 006-F15, 007-F14, 008-F10, 009-F9, 010-F11
- `settle_left` / `steady` fixed point with repeated DFS and allocation | lower.rs:5943-5959, 6001-6038 | 007-F15
- VALU instructions dispatched by string comparison against name lists and ~100 string arms | lower.rs:10313-11202, 11562-11567, 12005, 12335-12337 | 009-F8

Emitted code (GPU), small or rare:
- `FIXED` read reuse across blocks is off for buffer reads when the program stores to any buffer | bitcode/opt.rs:880-897, 935-955 | 002-F1
- No loop-invariant hoisting: reads first placed in a loop stay there | bitcode/opt.rs:35-36, 1005-1158 | 002-F2
- Host-wave numbering prologue: every thread stores 0, group barrier, every lane does an LDS atomic add (0 or 32/64) — once per group, in split programs (`wave_base`) and lane-pair programs | lower.rs:5405-5427; bitcode/pairs.rs:384-399 | 002-F3, 007-F2 (downgraded), 003 (notes)
- Lane pairs duplicate uniform work inside per-lane regions | bitcode/pairs.rs:213-222, 599-616 | 002-F4
- Lane pairs double live registers per host thread (a trade-off to measure) | bitcode/pairs.rs:692-711 | 002-F5
- LDS atomic add as a compare-exchange loop for CS_BeginUpdate (one hash, EXCHANGED_ADDS) | by_hash.rs:320-325; lower.rs:7232, 7252-7266 | 003-F4, 007-F8
- Descriptor-table / heap-view access goes through dependent host-table loads (SLOT_TABLES, SLOT_SHIFTS, SLOT_STRIDES); heap atomics branch three ways (downgraded; per-block repetition removed by opt.rs `FIXED`) | lower.rs:9781-9902, 10054-10080, 14084-14121 | 003-F6, 008-F2, 010-F10
- Per-ray values (inverse clamp, triangle axis choice) recomputed at every node test | intersect.rs:349-352, 454-482 | 004-F3
- An iteration counter, compare and extra exit in every loop not counted to a literal | lower.rs:832-839, 3706-3719, 14826-14866 | 005-F5, 006-F13, 010-F5
- `global_load_dwordxN` from a root SRV and SRV `s_buffer_load_dword*` split into single-dword `rawBufferLoad`s (mask 1), each clamped on its own (checked: lower.rs:3263, 3277-3283) | lower.rs:3258-3300, 8287-8356 | 006-F8, 008-F5
- Bit-field extract emulated with 8 (unsigned) or 14 (signed) ops (checked: lower.rs:5153-5182) | lower.rs:5149-5182 | 006-F9
- `mul_hi` through a 64-bit multiply, setting the Int64 flag (checked: lower.rs:5255-5266) | lower.rs:5254-5266 | 006-F10
- Exactness emulations adding ALU per op: sin/cos range reduction and exact-zero select, f64→f32, `v_cmp_class`, `v_cmp_lg`, 24-bit multiplies, legacy multiply, cvt_norm16 (trig checked: lower.rs:5237-5252) | lower.rs:5228-5252, 10744, 11293-11390, 12073-12166, 12338-12426, 5276-5287, 11795-11859 | 006-F11, 009-F7
- Quad-mask pixel variants drop early depth and start with a kill (checked: lower.rs:2747) | lower.rs:2730-2749, 3736-3741 | 006-F12
- 16-bit float wave sum: 5-6 lane reads each followed by a full f16 rounding | lower.rs:3638-3688 | 006-F14
- "Gone" answer at a left-out branch: two barriers and group/32 LDS loads per thread (downgraded; 51 STRIPPED_GONE programs only) | lower.rs:5757-5815 | 007-F4
- `ds_max_f32`/`ds_min_f32` as a CAS loop with ~25 ops per attempt | lower.rs:7279-7348 | 007-F9
- Byte/half LDS writes as two LDS atomics | lower.rs:7111-7128 | 007-F10
- Multi-dword LDS accesses split into dword accesses with their own address arithmetic | lower.rs:7028-7040, 7141-7182 | 007-F11
- Quad emulation reads 4 quad lanes where one quad op would do (mesh `quad_pick`, `quad_live`) | lower.rs:6439-6459, 6597-6632 | 007-F12
- `thread_id` re-emits its entry-block sequence on every call | lower.rs:6256-6321 | 007-F13
- Computed-offset `s_buffer_load_dword*` from a CBV: one `cbufferLoadLegacy` row per dword plus 3 compare/select | lower.rs:8766-8790, 8396-8427 | 008-F4
- Table constants read with raw loads through a computed heap handle instead of a CBV (downgraded) | lower.rs:9538-9621, 8366-8395 | 008-F3
- DPP lane patterns as computed `waveReadLaneAt` plus mask arithmetic | lower.rs:10160-10295 | 008-F7
- M0-relative register moves as select trees over every register in range | lower.rs:10423-10465 | 008-F8
- Joined descriptors outside single-wave compute become NonUniformResourceIndex handles (downgraded) | lower.rs:9279-9366 | 008-F9
- Unnormalised-coordinate samples query the size and divide per sample; explicit-gradient cube samples add 2 sqrt, a size query and a log2 | lower.rs:13196-13207, 13371-13407 | 009-F6, 010-F8
- Implicit-derivative samples in compute: three lane shuffles per coordinate, coordinates built three times, `sampleGrad` | lower.rs:13317-13346, 6516-6558 | 010-F2
- 16-bit buffer loads always read the next dword too (checked: lower.rs:14012-14016, unconditional for `bits == 16`) | lower.rs:14010-14017 | 010-F4
- `image_gather4_l` replaced by `getDimensions` and four `textureLoad`s | lower.rs:13452-13519 | 010-F6
- 16-bit vertex outputs declared as one 32-bit float output per half | lower.rs:14396-14425, 14534-14546 | 010-F7
- `cube_direction`: 15 compare/selects per cube sample | lower.rs:13712-13742 | 010-F9

## Shortcuts in this area
| path:line | text | costs time / costs memory / narrows behaviour only |
|---|---|---|
| crates/larp-shader/src/emit/lower.rs:838 | "shortcut: a genuine loop of more iterations than this is cut short too." | narrows behaviour only |
| lower.rs:1280-1281 | "shortcut: a value joined by a phi counts only where every predecessor is a block all lanes run (no lane branch can have split the arriving lanes); loop-carried values never do." | costs time (such values are exchanged between host waves at two group barriers each, rank 3) |
| lower.rs:1362-1364 | "shortcut: with no lane in EXEC the console's first-lane read gives lane 0's register, which such a lane does not hold as made; the made number is given all the same. The compiler reads a first lane only for values it uses under that EXEC." | narrows behaviour only |
| lower.rs:1577-1579 | "shortcut: `v_readfirstlane` of a value that differs between lanes is taken as it is (this host wave's first lane), and a guarded write of a plain value over a wave-dependent one is the only mix of old and new lanes that is looked at." | narrows behaviour only |
| lower.rs:1935 | "shortcut: two writes in one region are taken not to hit the same dword from both halves." | narrows behaviour only |
| lower.rs:2256-2257 | "shortcut: masks only selects read (`v_cndmask_b32`, carries in) are not followed; such a program still stops with "a constant lane mask" or "an opaque lane mask"." | narrows behaviour only |
| lower.rs:2376-2379 | "shortcut: where a count or sum goes is not checked. A program that uses a wave-wide result as data for the whole console wave (a tile's maximum, say, with one wave per thread group) gets its half's result. It is used only for programs that do not translate otherwise." | narrows behaviour only |
| lower.rs:3127 | "shortcut: an index outside the table reads its last dword (the console would read whatever memory follows the code)." | narrows behaviour only |
| lower.rs:3285 | "shortcut: the field is taken not to cross a dword." | narrows behaviour only |
| lower.rs:3955 | "shortcut: only the wave index (bits 24-27) is set; the console's other bits (lane counts) are read by no program." | narrows behaviour only |
| lower.rs:4041 | "shortcut: 16-bit vertex inputs (the fetch routine's) are not unpacked; pixel inputs are (`interp`)." | narrows behaviour only |
| lower.rs:4148 | "shortcut: triangles only; on lines and points the console's i and j are not checked against the host's weights." | narrows behaviour only |
| lower.rs:5064 | "shortcut: rounding toward +-infinity, or a mode not known at this point (paths that set it differently join, or a write of a register), rounds to nearest even; the title has neither." | narrows behaviour only |
| lower.rs:5235 | "shortcut: below 2^-12 turns the hardware scales by a slightly different constant than 2π (a last-place difference)." | narrows behaviour only |
| lower.rs:5373 | "shortcut: "some lane of the quad is set" is taken as true: the lanes it adds only feed derivatives, and exports keep their own masks. Wrong if such a section had a side effect." | narrows behaviour only |
| lower.rs:6238 | "shortcut: no wave size for mesh shaders in SM 6.6, so host lanes cannot follow the console's; emulate through group-shared memory if mesh programs turn out to need these." | narrows behaviour only |
| lower.rs:6326 | "shortcut: the counts are the declared maxima and each lane first culls its primitive (all indices 0, zero area), so primitives past the program's count are culled and vertices past it unused; this costs the host the unused vertex and primitive slots. Pass the program's own counts if that shows in frame time." | costs time (rank 15) |
| lower.rs:6351 | "shortcut: outputs past the cap even at the lane count are still emitted with the lower maxima (drivers take them); refuse them here if one hangs." | narrows behaviour only |
| lower.rs:6514 | "shortcut: where neither holds they are read here, a lane that is not here as the host gives it." | narrows behaviour only |
| lower.rs:6980 | "shortcut: a source lane that is not at this instruction on the host (it left through a branch, not a guard) is read as the host gives it; the console reads 0." | narrows behaviour only |
| lower.rs:7026 | "shortcut: LDS addresses are taken as dword-aligned and in bounds (out-of-bounds console accesses read 0 and drop writes)." | narrows behaviour only |
| lower.rs:7277 | "shortcut: f32 denormals compare as kept; with the console's MODE flushing them they would order as ±0 first (MODE is not modelled)." | narrows behaviour only |
| lower.rs:7700 | "shortcut: of the float MODE register only the round mode of 16-bit results is followed ([`round16`]); s_swappc_b64 is the vertex fetch call, whose results arrive as inputs." | narrows behaviour only |
| lower.rs:8439 | "shortcut: the base level reads 0 (the host view starts at its own level 0, so sizes the code shifts by it come out right) and the other dwords (addresses, formats, tiling) have no host value: reading them stops the program." | narrows behaviour only |
| lower.rs:8597 | "shortcut: a 3D or array image would report depth or layers 1." | narrows behaviour only |
| lower.rs:8795 | "shortcut: the descriptor's channel swizzle is taken as the identity (it is for raw views and the descriptors code builds), elements of 4 bytes or more as dword-aligned. Normalized codes of up to 16 bits give the nearest float ([`Self::norm_quotient`]), not the host's quotient." | narrows behaviour only (the ALU cost is the exact conversion around it, rank 4) |
| lower.rs:10514 | "shortcut: DXIL has no fused f32 multiply-add; FMad lets the driver fuse." | narrows behaviour only |
| lower.rs:10720 | "shortcut: the hardware reciprocal is approximate (1 ULP); this divides." | costs time (a divide where the console has a reciprocal) |
| lower.rs:10776-10778 | "shortcut: a source lane with EXEC clear is read as the host gives it (the console keeps vdst unless op_sel's fetch inactive bit is set)." | narrows behaviour only |
| lower.rs:11165-11168 | "shortcut: this takes the host wave's own first lane, exact when the value is the same in every lane of the console wave (the ray-tracing builder's scans read a sum of scalars this way, inside a loop whose exit is per console wave)." | narrows behaviour only |
| lower.rs:11648-11649 | "shortcut: fused f16 multiply-adds as FMad in f32 (the product is exact; the sum rounds twice)." | narrows behaviour only |
| lower.rs:11931 | "shortcut: FMad in f32, as v_fma_f16." | narrows behaviour only |
| lower.rs:13007-13008 | "shortcut: stores are taken to write all four channels of a float format (the console converts by the view's format)." | narrows behaviour only |
| lower.rs:13348 | "shortcut: such a sample reads level 0 (a bias: that level)." | narrows behaviour only |
| lower.rs:13377-13378 | "shortcut: no anisotropic filtering for these samples (the longer axis alone decides the level)." | narrows behaviour only |
| lower.rs:13470-13472 | "shortcut: the level is rounded to a whole one and coordinates past the edge are clamped, whatever the sampler says." | narrows behaviour only |
| lower.rs:13598-13599 | "shortcut: d16 results are taken as floats, rounded to nearest even by the memory unit (not by MODE, untested); integer formats would keep 16 bits." | narrows behaviour only |
| lower.rs:13710-13711 | "shortcut: the view is taken as a cube, not a cube array (whose face operand adds 8 × the slice)." | narrows behaviour only |
| lower.rs:13916-13917 | "shortcut: the console's CBV descriptor is taken to have a 16-byte stride, as the vector loads of whole rows suggest." | narrows behaviour only |
| lower.rs:14143-14145 | "shortcut: a view a table holds at a place not every access through which moves halves, or that the program picks from a table at run time, is still taken as one of floats." | narrows behaviour only |
| lower.rs:14178-14179 | "shortcut: typed stores are taken to write all four channels of a float format." | narrows behaviour only |
| lower.rs:14461-14463 | "shortcut: without the misc vector (point size, render target or viewport index) pos1 and pos2 carry the clip then cull distances, in semantic order." | narrows behaviour only |
| lower.rs:14836-14841 | "shortcut: a pixel loop past 128 iterations, a vertex or mesh loop past 256 or a compute loop past 4,096 is cut short. (They were 1,024, 4,096 and 65,536: the opening cutscene then lost the card 14-25 frames in, in a minimap or shadow mesh draw; with every loop cut at 64 it ran 90 frames. Raise them again once shaders stop reading data that is not there yet.)" | narrows behaviour only (the counter it needs costs a little per iteration, low finding) |

No `shortcut:` comment in build.rs, bvh.rs, dxbc.rs, dxil.rs, alike.rs, bitcode.rs, bitcode/opt.rs, bitcode/pairs.rs, buffer_tests.rs, by_hash.rs and its data files, container.rs, counted.rs, halves.rs, host.rs or intersect.rs (slices 001-004).

## Measured-cost comments in this area
- lower.rs:218-222 — "Who reads each value of a program, and which descriptors each load's dwords make; built once per lowering for [`Lower::read_as_numbers`], which asks it at every descriptor load. Walking the whole program there instead (every phi until nothing changes, then every descriptor and every instruction) made the question grow with the square of the program's size: over half of all translation time."
- lower.rs:308-309 — "A program that needs many attempts spent a large part of its lowering building these again for each." (qualitative)
- lower.rs:3149-3156 — "… 4432 and 4592 dwords for 77a7af30c430cd16 and d9978c76c746d809, that now keep 165 and 158. The host keeps the array per thread in local memory (NVIDIA: 17744 and 18384 bytes), and that times the card's resident threads passes 2^32 bytes."
- lower.rs:4427-4431 — "Only those store: the faults are in the PC's memory, and a store by every access (to the sink, dword 0, which the host never reads) was a write over the bus for each node a walk read." (qualitative)
- lower.rs:2849-2853 — "(CS_SortRayTiles, a1bf269d5b19f025: … on an RTX 5090 tiles drop out of the list whenever the host waves of the group go around a different number of times)" (a correctness observation on the measured GPU, not a cost)
- lower.rs:6640-6641 — "once only helper lanes are left in such a loop, `WaveReadLaneFirst` reads no lane, no lane matches, and the loop runs to [`LOOP_LIMIT`] in every such lane: draws of 0.3 to 1.3 s each, then DEVICE_HUNG."
- lower.rs:14831-14835 — "a loop that never meets its exit (a count read from a buffer the host has not got yet, say) runs to the limit in every lane. A million iterations a pixel hung the GPU for seconds a draw until Windows reset it (PS_Textured_Eight)."
- lower.rs:14838-14840 — "(They were 1,024, 4,096 and 65,536: the opening cutscene then lost the card 14-25 frames in, in a minimap or shadow mesh draw; with every loop cut at 64 it ran 90 frames."
- by_hash.rs:228-230 — "It runs to the iteration limit with every group barrier inside it, which is what stood on the card in four runs (`ptfx_CS_lightAtlas_Sprite`, 0x3898..0x612c, entered with the skip at 0x377c gone)." (observed, not timed)
- by_hash/batched_lane_reads.rs:5-6 — "CS_IrradianceCache_IntegrateIrradianceSH: 27 x `v_readlane_b32 s, v, 0` at 0x2878-0x2a3c, lane 0's sums of the SH terms for every lane: 2 barriers instead of 54." (a count)
- by_hash/chosen_samplers.rs:14-15 — "101 places in the 40." (a count)
- by_hash/exchanged_adds.rs:17-18 — "No other program of the 2,729 compute programs that translate gives an LDS atomic add a negated operand." (a count)
- by_hash/code.rs:636-637 — "the title dispatches it directly at ceil(W/8) x ceil(H/8) of the half-size image (140x79 at a render size of 2227x1252)." (a dispatch size)
- by_hash/code.rs:719-720 — "in PIX's vertex outputs of a capture (frame at 2304x1296, the first of the four draws, 1188 vertices)" (a correctness observation)
- counted.rs:7-8 — "three pixel programs that take 1,024 samples a pixel were left after 128" (an observed iteration count, not a cost; noted by 004)

## Themes and unknowns
- The dominant GPU-side theme is exactness emulation of console ALU and memory semantics in plain DXIL: f16 rounding in integers (rank 1), signed-zero/NaN fix-ups on min/max/med3 (6), step-by-step precise division (8), bit-exact normalized format conversion (4), and many smaller ones (bfe, mul_hi, trig, class, cube, DPP, M0 moves). Each is a per-instruction multiplier that applies to every program using the instruction; none is gated by whether the program can observe the difference. A per-program (by hash) or per-value ("can this ±0/NaN/rounding be observed?") switch would recover most of it.
- The second theme is the console wave64 → two host wave32 split on the shipped NVIDIA GPU (`HOST_MAX_WAVE == 32`): per-LDS-access barriers (2), LDS exchanges at two barriers each (3), the group-entry numbering prologue, "gone" answers and stripped forms (13). The cheaper forms that avoid these (lane pairs, local waves, OWN_BARRIERS, ALIKE, BATCHED_LANE_READS) exist but are each enabled by hash for a handful of programs (by_hash.rs:187-325), while the barrier-heavy form is the first one `emit_forms` keeps (mod.rs:563-573).
- Third: the indirection layers the host adds before a memory access (title-memory directory with a fault store and non-uniform handle, ranks 9-11; descriptor tables through SLOT_TABLES/SLOT_SHIFTS, low after opt.rs `FIXED`).
- All CPU findings (about half the items) are translation-time and disk-cached; they affect loading and first-seen shaders, not steady frames. Nothing in this area grows over a session or touches audio; none of it explains the reported drop "after some playtime".
- Unknowns that block quantifying ranks 1-3 and 6-15: instruction counts of the title's hot programs (f16, min/max, med3, division, narrow stores, title-memory accesses) and which of the ~860 compute programs a frame are in the split/exchange forms. The code keeps counters that would settle the second (`lds_counts`, lower.rs:587-588, 7409; `take_live_quads`); a dump of the translated DXIL of the top programs by GPU time (counting `barrier` ops, `legacyF16ToF32`, the min/max fix-up pattern) would settle the first. Vertex invocations a frame (rank 4) and the pixel share of the 40 CHOSEN_SAMPLERS programs (rank 5) need a GPU capture. Whether any hot program loops to the iteration limit (rank 13) needs a diagnostics run with `LARP_LOOP_REPORT`.
