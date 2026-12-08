# Area: replaced-shaders-9

`shaders/replace/ffd9788ba9fec033.compute.hlsl` (RTShadowTrace32TemporalHQ_OneOver2RPP_Tiled, 40,326 lines), its `.views`, and the shared files `shaders/replace/README.md`, `trace_shadow_rays.hlsli`, `view_heap_layout.hlsli`.

Beyond re-reading the HLSL and the Rust it cites, I disassembled the shipped containers already in `target/shader-replace/` with the Windows SDK's dxc (`dxc -dumpbin`, read-only; nothing was compiled or built). The `-O3` container `ffd9788ba9fec033.compute.dxil` is dated Dec 6 22:28, after the HLSL (22:15), and it is 333,676 bytes, the size `target/play.txt:207` logs for the replacement used in play. Counts below marked "DXIL" come from that disassembly.

## Reports read
| slice id | lines of the report | findings in it |
|---|---|---|
| shaders-125 | 172 | 13 (F1-F13) |
| shaders-126 | 172 | 11 (F1-F11) |
| shaders-127 | 167 | 12 (F1-F12) |
| shaders-128 | 160 | 12 (F1-F12) |
| shaders-129 | 156 | 11 (F1-F11) |
| shaders-130 | 125 | 8 (F1-F8) |
| shaders-131 | 189 | 13 (F1-F13) |
| shaders-132 | 114 | 8 (F1-F8) |

## Ranked findings that apply to the shipped program
| rank | title | where (path:lines) | runs | estimated cost at the scale above, with the arithmetic | kind | verdict | slice finding ids |
|---|---|---|---|---|---|---|---|
| 1 | Tap 2's hit-normal decode is a waterfall loop whose continue flag is always `true`: it makes 4,096 passes and then the lane loses its output | shaders/replace/ffd9788ba9fec033.compute.hlsl:15587-15654 (consumed 15657, 15738) | per lane of ffd9 whose tap-2 committed hit passes the record tests at 15477/15494/15504/15518 and whose record dword +24 is negative (15587) | DXIL keeps the loop (`icmp ult i32 %12331, 4096`, back edge to `%12238`). Each pass has 7 raw loads with about 5 of them in a dependent chain (shift → 12260 → 12275 → 12288 → 12307 → next pass's address), so 4,096 × 5 ≈ 20,000 dependent load latencies per affected lane. At 40-80 cycles each (L1 hits) that is 0.8-1.6 M cycles, about 0.4-0.8 ms at about 2 GHz, for every wave that holds such a lane. The whole wave waits for it. How many lanes take the branch is not in the code | GPU time (tail of the dispatch) and a correctness defect | confirmed (HLSL and DXIL); how often it runs cannot tell | 127-F1 |
| 2 | Every non-opaque candidate runs an inlined alpha-test body inside the `Proceed()` loop. The body re-derives loop-invariant table slots and shifts, reads records one dword at a time, and samples a per-lane texture | ffd9: bodies 172-4589 (site 0 188-292), called at 7030-7031 and the 35 like it. trace_shadow_rays.hlsli:119-557, called at 626-651 (07c9, 96cc, 0e64, 002e, dbdb) | per non-opaque candidate × ray query × lane. ffd9 has 36 sites; a lane runs up to 6 queries per traced pixel, 12 with the second pixel | Per candidate, DXIL of ffd9 site 0: 1 t252 and 1 t253 load, then the record (+4). On the alpha path add 2 more t252/t253 pairs (a0+32, a0+672), the instance dword, 8 transform dwords, the texture slot, a `SampleLevel` with a non-uniform index and the threshold. That is about 17 raw loads and 1 sample, about 7-8 dependent levels, none hoisted out of the loop. 07c9's body: 55 single-dword raw loads (4 of them t253), 2 samples and 1 `GetDimensions` per candidate. Candidates per frame are not in the code, so no ms figure | GPU time | confirmed, but smaller than 125-F2/132-F1 say: dxc merges the repeated same-address shift and table loads inside one body | 125-F1, 125-F2, 126-F1, 127-F2, 128-F1, 130-F1, 131-F2, 132-F1 |
| 3 | `precise` on every float multiply and add, so the driver may not fuse them into FMA, reassociate or fold `x*0` / `x+0` | ffd9 whole file (6,316 `precise float`); trace_shadow_rays.hlsli:172-521 (e.g. 309-341, the dead `sqrt(...) * 0.0f` at 333) | per lane, per candidate in the bodies | DXIL of ffd9: 3,348 `fmul` and 1,714 `fadd`, none with `fast` flags. Only the 513 explicit `mad` calls are fused. For comparison, other replacements' containers do carry `fast` flags (6d7fe7745ab9c6d8: 24 `fmul fast`/`fadd fast`), so the missing flags here come from `precise`. Mul+add chains therefore issue about 2× the float instructions. The per-frame share is unknown: the program is probably traversal- and memory-bound | GPU time | confirmed in the container; size cannot tell | 125-F5, 126-F2, 127-F4, 128-F5, 129-F1, 130-F7, 131-F4, 132-F3 |
| 4 | Every title constant or buffer read goes table slot (t252) → clamp → shift (t253) → wrap select → clamp → data. Wave-uniform slots and shifts are re-derived at each use, across the queries and UAV stores that stop dxc from merging them | ffd9 e.g. 5813-5817, 15479-15511, 20285-20502, 25718-25944, 37348-37584; trace_shadow_rays.hlsli:40-45, 50 | per lane, per read, every dispatch of ffd9 (and of the five TraceShadowRays programs through `table_cbv`/`shifted`) | DXIL of ffd9 keeps 479 t252 loads (HLSL 651) and 274 t253 loads (HLSL 485), so dxc merged only 27% and 44% of them. Each kept pair puts 2 dependent loads before the data load. Per-frame ms needs the dispatch size, which the code does not give | GPU time | confirmed; size cannot tell | 126-F3, 129-F3, 125-F8, 127-F5, 128-F3, 129-F4, 130-F4, 131-F5, 132-F5 |
| 5 | One 36,000-line function with 36 inlined query loops, 36 inlined candidate bodies and 20-36 values (with "scratch" registers) carried live across each `TraceRayInline`/`Proceed`: register pressure and code size | ffd9 e.g. 7093-7125, 12547-12585, 19338-19366, 24653-24691, 31156-31186; header 43-45, 103-105 | every wave of ffd9; every wave of the five TraceShadowRays programs (2 or 4 inlined trace copies each) | DXIL of ffd9: 333,676 bytes, 36 `TraceRayInline`, 72 `Proceed`. The VGPR count and occupancy are the driver's and are not visible. If live state lowers resident warps, every query in the program hides less latency | GPU time | cannot tell: needs the driver's register count (Nsight or similar) | 126-F4, 127-F10, 128-F2, 129-F5, 130-F3 (and the register part of 132-F2) |
| 6 | The trace sequence exists twice on branches chosen per lane, so a wave with lanes on both sides runs every query of both copies | ffd9 35989 `if (_114792)` (sites 30-32, 35989-38082) and the else path into 38164 (sites 33-35, 38144-39412); 07c93bfb77fecebb.compute.hlsl:2492/2504 (fixed view) and 2934-2937 (heap view), same in 96cc/0e64/002e/dbdb | per mixed wave | A mixed wave pays the traversal and candidate loops of both copies, up to about 2× the ray time of that wave. The share of mixed waves is not in the code. In ffd9 both copies are the console's own code (header 96-101: sites 30-35 at distinct console addresses), so the console pays it too; the cost is not added by the host | GPU time | confirmed; share of mixed waves cannot tell | 131-F1, 132-F2 |
| 7 | On an RTX 50xx with an NVIDIA driver from 616.00 to 620.99, `191ecaed66eea3b1` (CS_ShadowRenderTiledCascades) runs its `-Od` container | apps/larp/build.rs:194-203; crates/larp-gpu/src/shader_replace.rs:929-934, 968-976 | every dispatch of that program, when the driver is in the range | DXIL: the `-Od` container is 513,736 bytes with 2,614 `alloca`, 21,863 `load`, 2,617 `store` and 14,644 `br`. The `-O3` container is 173,496 bytes with 0 alloca, 2 load, 3 store and 2,422 br. How much the driver recovers is not visible | GPU time | cannot tell: depends on the installed driver version (the user's laptop is Blackwell) | 132-F4 |

## Details

How replacements are compiled, bound and chosen (README.md 3-8, 16-26, 276-285; apps/larp/build.rs:108-134, 192-212; crates/larp-gpu/src/shader_replace.rs:906-994):
- dxc runs with `-nologo -T cs_6_6 -E main -HV 2021 <opt> -Qstrip_reflect -Qstrip_debug` (build.rs:118), validated. `<opt>` is `-O3` for every file (build.rs:196). A file that includes `view_heap_layout.hlsli` is compiled twice (`-DLARP_VIEW_HEAP_SIZE=1000000u` and `2097152u` into `heap-2097152/`, build.rs:122, 199). Only `191ecaed66eea3b1.compute` also gets `-Od` builds into `nvidia-od/` (build.rs:194, 200-203).
- `apply` (shader_replace.rs:942-994) takes `pick_heap_variant(base)`, the `-O3` container, for every hash other than `191ecaed66eea3b1` (993). For that one hash `nvidia_shadow_policy` (906-937) picks the `-Od` container on an NVIDIA Blackwell with a driver from 616.00 to 620.99, or when `LARP_NVIDIA_SHADOW_REPLACE=od`.
- The translation of a replaced program still runs; its root signature and user data are the translation's (README 30-32, 194-195).

| hash | name from its header comment | lines | what it does | ray-query sites | how it is compiled |
|---|---|---|---|---|---|
| ffd9788ba9fec033 | RTShadowTrace32TemporalHQ_OneOver2RPP_Tiled | 40,326 | One 32-lane wave per group (`[WaveSize(32)] [numthreads(32,1,1)]`, 40319-40320), one wave per 8×8 tile (4596-4655). Per lane: G-buffer and material decode; for each tap or pixel a near query (scene0, mask 0xE5), a continuation (scene0, from hit + 0.001 when t < 0.4 on a back face with record bit 13) and on a near miss a far query (scene1, mask 0xA0, per-lane cull flags); the hit-normal decode on far hits; temporal filter; UAV writes | 36 `TraceRayInline` (24 near/continuation on scene0, 12 far on scene1; header 65-101), each with a `while (rq.Proceed())` loop that calls `siteN_commits` per non-opaque candidate | `-O3`, both heap variants; the `-O3` container is always used (shader_replace.rs:914-915, 993). DXIL 333,676 bytes |
| 07c93bfb77fecebb | CS_TraceShadowRays_Full | 4,107 | light shadow rays; `[numthreads(64,1,1)]` | 2 calls of `shadow_rays_trace` (fixed view 2504, heap view 2937) | `-O3` (includes trace_shadow_rays.hlsli) |
| 96ccb14ef981fd85 | CS_TraceShadowRays_Eighth | 7,448 | the same, 32 lanes | 2 trace copies | `-O3` |
| 0e64f14fae060d04 | CS_TraceShadowRays_Quarter | 5,866 | the same, 32 lanes | 2 trace copies (2528/3189 per 132) | `-O3` |
| 002e93a6cc2aa355 | CS_TraceShadowRays_Half | 4,502 | the same, 32 lanes | 2 trace copies (2470/2902) | `-O3` |
| dbdbf36298727135 | TraceShadowRays_FullAdaptive | 8,487 | the same, two traces, 32 lanes | 4 trace copies (include header 3-5) | `-O3` |
| (shared) trace_shadow_rays.hlsli | the trace and candidate body of the five programs above | 673 | `shadow_rays_trace_at` (614-666): `RayQuery<ACCEPT_FIRST_HIT_AND_END_SEARCH \| CULL_BACK_FACING_TRIANGLES>`, mask 0xD5; body `shadow_rays_body_at` (119-557) per candidate | 1 per copy | included |
| 191ecaed66eea3b1 | CS_ShadowRenderTiledCascades (named by 132-F4; not in this area's slices) | 6,548 | cascade shadow render, `[numthreads(256,1,1)]` | none | `-O3`, plus the `-Od` sidecar picked on Blackwell 616-620 |

### 1. Tap 2's hit-normal decode is a waterfall loop whose continue flag is always `true`: 4,096 passes, then the lane loses its output
What the code does. The loop is entered with the record's sign test and leaves only through the counter:
`bool _54873 = int(0u) > int(_54871);` (15587), `bool _54882 = _54873;` (15600), `for (;;) { if (!_54882) { _191045 = false; _181098 = true; break; } … if (_54875 < 4096u) { … _54876 = _54877; … _54882 = true; continue; } else { _191045 = true; _181098 = false; break; } }` (15601-15654).
Each pass sets the next "slot" to one bit (`_54877 = 1u & (_55230 >> 1u);`, 15636, and `_54876 = _54877;`, 15642), so passes 2 to 4,096 read the view at slot `min(_54876 >> 5, …)` = 0. After 4,096 passes `_181098` is false, so the decode's consumer `if (_181098)` (15657) is skipped. `_191045 = true` then flows to 15738. Tap 1's matching decode is a straight `if (_42624) { … }` (13756-13799), one pass, which shows the intended shape. This is the file's only `for (;;)` (grep count 1).

Why it costs. Inside the 15475-15523 branches: a committed tap-2 hit (`4294967295u == _54615`, 15477), the owner match (15494), record +4 bit 3 clear (15504) and record +20 non-zero (the else of `_54739`, 15573). Any lane there whose record +24 has its top bit set runs 4,096 passes of the loop body (15609-15637). The container keeps the loop. The DXIL ends each pass with `%12331 = add nuw nsw i32 %12242, 1` / `%12332 = icmp ult i32 %12331, 4096` / `br i1 %12332, label %12238, label %12551`. The body has 7 `rawBufferLoad`s. dxc merged the 4 same-address `view_shifts` loads of the HLSL into one per pass (`%12256`). Each pass's addresses depend on the previous pass's loads (`_54878 = _54879`, `_54876 = _54877`), so the chain is about 5 dependent loads per pass: about 20,000 per lane, which is 0.4-0.8 ms per wave at L1-hit latencies. The 32-lane wave cannot retire until that lane does.

What I re-read: HLSL 15477-15523, 15540-15668 (loop and consumer); grep of every use of `_54877`, `_54879`, `_54881`, `_181098`, `_191045` (only inside the loop, 15657, 15738); tap 1's form 13745-13806; DXIL around `%12238`-`%12333`. The cap 4,096 is the translator's compute loop limit (crates/larp-shader/src/emit/lower.rs:14845 `LOOP_LIMIT => 1 << 12`, shortcut comment 14836-14841). The hand conversion of the waterfall (README 269-271) kept the translation's loop and its back edge.

How sure. The code and the compiled loop are certain. How often a lane reaches it is not in the code. It depends on the title's records: how many tap-2 hits have record +20 ≠ 0 and +24 < 0. The console code has this decode for every tap (tap 1 at 13761), but whether real records take it is not shown. The diagnostics counters cannot tell either, because this loop is plain HLSL with no loop report. A GPU capture of one frame (the dispatch's longest wave) would settle it. If any wave of a dispatch takes it, that dispatch's tail grows by up to about 0.8 ms. Affected lanes also skip their shadow-mask, history and flag writes (127 notes 16451, 16904, 16927, 16929), so it is a correctness defect as well.

Direction of a fix. Make it tap 1's single pass: `if (_54873) { …one pass… }` with `_181098 = true` after it, or set `_54882 = false` at the end of the pass. Then compare its outputs with tap 1's: tap 2's loop body has the `(_55172 << 1u)` and `(_55172 >> 13u)` index loads (15625-15637), while tap 1 also has a third, `(_42668 >> 6u)`, at 13784-13788.

### 2. Per-candidate alpha-test body inside every `Proceed()` loop: loop-invariant descriptor lookups, single-dword record reads, a per-lane non-uniform sample
What the code does. ffd9 site 0 (others identical in shape, header 8-17): `while (rq.Proceed()) { … if ((rq.CandidateType() == CANDIDATE_NON_OPAQUE_TRIANGLE) && site0_commits(rq.CandidateTriangleRayT(), …, _142, …)) { rq.CommitNonOpaqueTriangleHit(); break; } }` (7020-7036). The body loads `table_lists` at `a0 + 256` and its `view_shifts` (189-191), then the record flag (196). If the flag's bit 5 is clear it tests the record and returns, with no sample (198-205). Otherwise it does the following (217-290):
- loads `table_lists`/`view_shifts` for `a0 + 32` (231-233) and `a0 + 672` (238-240);
- loads the instance dword (237);
- loads 8 transform dwords one at a time (256-265);
- loads the texture slot and calls `SampleLevel` through `NonUniformResourceIndex` (268);
- rounds `.x`/`.y` to half in integer code (269-289);
- compares against the threshold (290).

`a0` is `_142`, a user-data value uniform for the dispatch, so the three slot/shift pairs are the same for every candidate. The shared TraceShadowRays body has the same shape: `shifted()` (hlsli:50) per dword, e.g. a 16-byte record row as four `Load<uint>` (330), plus `GetDimensions` and up to two samples (345 ff).

Why it costs. Each non-opaque candidate returns from hardware traversal to the shader, and the wave iterates until its slowest lane is done. ffd9 site 0's alpha path in the DXIL (first Proceed loop at DXIL line 3414; per-candidate block `%3039`) has `rawBufferLoad`s in this order:
- the record-table slot (`%3050`, t252) and its shift (`%3058`, t253);
- the record (`%3071`);
- the `a0+32` pair (`%3104`/`%3111`) and the instance (`%3122`);
- the `a0+672` pair (`%3133`/`%3140`);
- 8 transform dwords (`%3163` …).
None is hoisted above the loop. The DXIL has no vector raw loads at all (`i8 15`, `i8 7`, `i8 3` masks: 0). In 07c9's first copy (DXIL lines 2839-3627) there are 55 single-dword raw loads per candidate, 4 of them t253, so dxc merged `shifted()`'s per-dword shift loads to one per slot. The wrap select per dword still stops 4-dword merging.

What I re-read: ffd9 172-293 (site 0 body), 7004-7043 (its loop); trace_shadow_rays.hlsli 1-133, 298-348, 557-673; the DXIL of both containers as cited.

How sure. The shape is certain. Cost per frame depends on the non-opaque candidates per ray and on the dispatch sizes, which are not in the code. Most of this is the console's algorithm (the console walk ran the same body per candidate). What the host adds is the t252 → t253 → data chain per table and the lack of hoisting. Geometry opacity comes from the title's flags (crates/larp-gpu/src/rt.rs:3414 records `opaque: d.Flags.0 & 1 != 0`; 128-F1 cites it). Rated medium: per-candidate latency on the main shadow path of every alpha-tested caster, with no per-frame arithmetic possible.

Direction of a fix. Load the three slot/shift pairs once before `TraceRayInline` and pass them in. Read the transform as two `Load4` from one wrap-checked base. Use `f16tof32(f32tof16(x))` for the half rounding (same RNE). In the hlsli, compute `shifted(slot, 0)` once per slot per ray, outside the loop for `p.records` and `p.palette`.

### 3. `precise` on every float operation
What the code does. `precise float b22 = a1 * cand_t;` / `precise float b23 = b22 + asfloat(a2);` (ffd9 220-221), in the same form everywhere (6,316 `precise float` in ffd9). In the hlsli: `precise float _12172 = sqrt(_12127) * 0.0f;` / `precise float _12173 = _12172 + 0.0f;` (333-334), computed per candidate from `p.zero_term`, a per-ray value.

Why it costs. The container proves the effect: ffd9's DXIL has 3,348 `fmul` and 1,714 `fadd`, none with `fast`, while other replacements' containers carry `fmul fast`/`fadd fast`. Without the flags the driver may not contract a mul+add pair into one FMA or fold `x*0`/`x+0`. Only the 513 explicit `mad()` calls compile to `FMad`. Mul+add chains (dot products, normal decodes, matrix rows) issue about twice the float instructions they need, per lane, on every path.

What I re-read: ffd9 220-267; hlsli 309-341; DXIL counts as above.

How sure. The flags are certain. The time is not: if the program is bound by traversal and memory, as its shape suggests, the ALU saving shows only partly. Medium by the rubric, because it covers every lane of the program's whole straight-line path.

Direction of a fix. Drop `precise` where exact console rounding does not decide a comparison (UV interpolation, normal decode, filter weights), or write `mad()` where the console used `v_fma`/`v_mac`. Hoist the hlsli's `zero_term` term out of the candidate loop, or drop it, since it is multiplied by the literal 0.

### 4. Emulated descriptor and constant access: slot → shift → data at every use
What the code does. `uint _2612 = asuint(asfloat(table_lists.Load<uint>((min((((_142 + 320u) >> 5u) << 2u), 2147483584u) >> 2u) * 4 + 0)));` … `_2633 = asuint(asfloat(heap_ByteAddressBuffer(_2613).Load<uint>((min(((_2623 < _2622) ? 1504u : _2623), 2147483584u) >> 2u) * 4 + 0)));` (5813-5817). The same table entry is reloaded in every nested block: `_54622`'s table at 15480, 15496, 15506, 15520, 15575, 15661. The hlsli's `table_cbv` (40-45) reads title constants as raw `Load4` through the heap.

Why it costs. A console scalar constant read becomes 2-3 dependent memory round trips plus about 6 integer ops. The addresses are wave-uniform, so they are cache hits, but each lengthens the chain before the data load. dxc cannot merge copies across `RayQuery` calls, UAV stores (e.g. 28329) or sibling branches. The DXIL keeps 479 of 651 t252 loads and 274 of 485 t253 loads.

What I re-read: ffd9 5813-5817, 15477-15523, 15575-15577, 15661-15663; hlsli 40-50; the DXIL handle-resolved load count (t253 = binding 253 handle `%3`, t252 = `%4`).

How sure. Confirmed in source and container. The per-frame cost needs the dispatch size. Medium, because it sits on every path of every lane.

Direction of a fix. Load each table's slot and shift once at the top of `comp_main` (they depend only on root constants `_108`, `_116`, `_142`, `_337`) and reuse them. Read rows of constant views once into registers.

### 5. Live state and code size across 36 inlined queries
What the code does. Each site copies its "scratch" registers and outputs into phi webs of 20-36 values, e.g. `_120782 = _115920; // the walk's scratch: its value at E` with 28 `uint` phis at 31156-31186. The header says it is "Not established: that the code after X never reads them on a lane before writing them" (44-45, 104-105). 36 bodies and 36 query loops are inlined into one `comp_main` (4591-40317).

Why it costs. Values live across a `Proceed()` loop stay in registers for the whole traversal, and the program's register allocation is the maximum over all sites. A lower warp count per SM hides less traversal and memory latency in every query of the program.

What I re-read: header 29-45, 103-112; the DXIL size and op counts. The register count is not in DXIL.

How sure. Cannot tell the size. The driver's register count for the container (Nsight Graphics shader view, or a driver ISA dump) would settle it. Medium on the strength of the mechanism alone.

Direction of a fix. Establish which scratch values are dead after X and drop them. Restructure the near/continuation/far sequence as one loop over ray slots, or one function, so the driver sees one query loop and one body.

### 6. Duplicate trace sequences on per-lane branches
What the code does. ffd9: `if (_114792)` (35989), with `bool _114792 = 4294967295u == _114137;` (29125) from a per-pixel depth test (28897), runs sites 30-32. The else path (`_155917 = false;`, 38119) reaches the wave-voted `if (countbits(WaveActiveBallot(…)).x) != 0u)` (38164) and sites 33-35. The direction is copied: `_155887 = _142545;` … (38089-38091). TraceShadowRays: `if ((asuint(asfloat(heap_srv_raw(_1936).Load<uint>(shifted(_1936, (min((_219 + 96u), 2147483584u) >> 2u) * 4 + 0)))) & 16777215u) == 0u)` (07c9 2492) selects the fixed-view trace (2504) or the heap-view trace (2937).

Why it costs. A wave with lanes on both sides executes both copies' traversals and candidate loops in turn.

What I re-read: ffd9 28897, 29125, 35989, 38060-38183, 36246, 36368-36370 and the `_183246`/`_191378` chain (38001-38043); 07c9 2480-2506, 2920-2940.

How sure. Confirmed. In ffd9 the two copies are the console's own code (header 96-101 lists sites 30-35 at separate console addresses), so this matches the console; a rewrite could remove it. In the TraceShadowRays programs the two copies trace different structures (root `scene0` vs a heap slot), so one query would need the structure chosen first. The share of mixed waves is not in the code.

Direction of a fix. Select per-lane inputs (origin, t min, flags, structure) before one shared near/continuation/far sequence.

### 7. `-Od` container for `191ecaed66eea3b1` on Blackwell with drivers 616-620
What the code does. `let needs_nvidia_od = name == "191ecaed66eea3b1.compute";` (build.rs:194). `if is_blackwell && driver_version.is_some_and(|v| (61600..62100).contains(&v)) { return if has_od { NvidiaShadowPolicy::UseOd } else { NvidiaShadowPolicy::SkipMissingOd }; }` (shader_replace.rs:929-934), and `apply` then uses `od_variant?` (975).

Why it costs. Comparing the two containers in the DXIL:

| container | size | `alloca` | `load` | `store` | `br` |
|---|---|---|---|---|---|
| `-Od` | 513,736 bytes | 2,614 | 21,863 | 2,617 | 14,644 |
| `-O3` | 173,496 bytes | 0 | 2 | 3 | 2,422 |

The `-Od` allocas are scalar (`alloca float, align 4, !dx.precise`). The driver's compiler probably promotes most of them, but the unsimplified control flow and anything it does not promote cost every dispatch of the cascade shadow pass. If the driver is in range and the sidecar is missing, the program falls back to its translation (`SkipMissingOd`).

What I re-read: build.rs:192-212, shader_replace.rs:900-994, both containers.

How sure. The selection logic is certain. Whether it applies depends on the user's driver version, which is not known here (the laptop is a Blackwell RTX 5090). The GPU cost needs a timing of that dispatch with each container. Medium.

Direction of a fix. Measure the dispatch with each container on an affected driver. Try a less drastic build for that driver (`-O1`, or a split program) that avoids the driver's out-of-memory failure (#249) but keeps the optimisation.

## Only with a switch or in diagnostics builds
| title | where | which switch or build | cost when on | ids |
|---|---|---|---|---|
| `-Od` container of `191ecaed66eea3b1` forced on any GPU and driver | crates/larp-gpu/src/shader_replace.rs:917-925, 946 | `LARP_NVIDIA_SHADOW_REPLACE=od` (unset in the shipped launcher; the automatic Blackwell 616-620 case is ranked 7) | as rank 7: the 513,736-byte `-Od` DXIL (2,614 allocas) for every cascade-shadow dispatch | 132-F4 |

## Rejected or downgraded
| slice finding id | what it claimed | why it is wrong or smaller, with the lines that show it |
|---|---|---|
| 128-F1 | high: up to six inline queries in sequence per lane, each returning to the shader per non-opaque candidate | Downgraded to medium and merged into rank 2. The number of queries and the near/continuation/far structure are the console's algorithm (header 29-63; 128's own note at its line 155). What the host adds is the per-candidate body cost and its un-hoisted lookups (ffd9 188-240; DXIL `%3050`-`%3140` inside the loop). No per-frame arithmetic supports 0.5 ms |
| 125-F2 | the record table's slot and shift are reloaded up to 3 times inside one body (189, 200, 217) | Smaller: in the DXIL dxc merges `b14`/`b19` with `b5`. The candidate block `%3039` has one t252/t253 pair for `a0+256` (`%3050`/`%3058`); the two later pairs are other tables (`a0+32` `%3104`/`%3111`, `a0+672` `%3133`/`%3140`). The part that stands, all three pairs reloaded per candidate and not hoisted, is in rank 2 |
| 132-F1 | each dword of the candidate body costs an extra dependent t253 load through `shifted()` | Smaller: 07c9's first copy in the DXIL (lines 2839-3627) has 55 raw loads per candidate, of which 4 are t253, one per slot. The per-dword wrap select still stops vector loads (0 `i8 15` loads). Merged into rank 2 |
| 125-F11 | `groupshared uint _81[512]` (159) may reserve 2 KiB per group | Wrong for the shipped container: the DXIL has no `addrspace(3)` global, so dxc dropped it; `_81[` is used nowhere (grep) |

## Low findings
- Near-site ray queries lack `RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES` (far sites have it), and the far sites' cull bits come at run time. Checked: 24 near `RayQuery<RAY_FLAG_ACCEPT_FIRST_HIT_AND_END_SEARCH>` vs 12 far with `| RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES` (grep), e.g. ffd9 7017-7019 vs 7749; trace_shadow_rays.hlsli:623-625 lacks it too. Code size only, if the structures hold triangles | ffd9 near sites, hlsli:623-625 | 125-F6, 126-F8, 127-F9, 128-F12, 129-F6, 130-F2, 131-F12, 132-F7
- The candidate-loop stop counts candidates up to 65,535, so a ray through dense alpha-tested geometry can run that many bodies (ffd9 7023 `if (!(65535u > rq_count))`; hlsli 629-630 `if (h.count > 65534u)`) | ffd9 7023 and the 35 like it, hlsli:626-635 | 125-F7, 131-F3, 132-F6
- Software f32→f16 round-to-nearest-even, about 25 integer ops per component, per alpha-tested candidate (ffd9 269-289) | ffd9 269-290 ×36 | 125-F4
- Contiguous records and vectors read as single-dword loads, each with its own wrap select and clamp. DXIL has no vector raw loads at all | ffd9 241-265, 4880-4911, 5598-5611, 11531-11780, 16037-16049, 17379-17383; hlsli:330 | 125-F3, 127-F7, 128-F4
- 64-bit multiplies for a divide by 9 and a divide by `_1096`, which is 1 or 2 (ffd9 4945/4950, 4984, 6838). 6 `mul i64` survive in the DXIL | ffd9 4984, 5015-5021, 5218, 6838, 8906, 12261, 14506, 17263, 19086, 21091, 24367, 26611, 29065-29119, 30907, 32894, 36035-36064, 38212-38241 | 125-F9, 126-F10, 127-F8, 128-F7, 129-F9, 130-F6 (divide part), 131-F7
- A 5-bit material id is mapped to flags through a 28-31-level `if` chain. The DXIL keeps it as a branch ladder (a 29-input phi, DXIL line 1939). The 46-entry `_75` array is indexed by 0-3 only | ffd9 5309-5545, 10724-10960, 17590-17826, 22861-23044, 29417-29654, 34577-34816; 4665-4669 | 125-F10, 126-F9, 128-F6, 130-F6 (lookup part), 131-F8
- The off-screen guard chain `_400 ? false : (…)` is re-evaluated inside the block it guards (4682). Probably folded by -O3; not checked in the DXIL | ffd9 4682 onward (about 60-66 per slice) | 125-F13, 129-F10, 131-F13
- Dead `WaveActiveBallot`/`WaveReadLaneAt` and 64-bit walk-address leftovers before each site. The wave ops survive in the DXIL (114/72), the ALU around them does not | ffd9 6942-6966, 12391-12424, 19193-19227, 24497-24530, 31014-31035 and the same before every site | 126-F6, 127-F11, 128-F8, 129-F8, 130-F5
- Quad permutes (177/27/78) written as `WaveReadLaneAt` with a per-lane index (`uint _28278 = (WaveGetLaneIndex() & 3u) << 1u;`, 10300; `WaveReadLaneAt(_641, _28282 | ((78u >> _28278) & 3u))`, 10304), where `QuadReadAcross*` fits 32×1×1 groups; the file already uses `QuadReadLaneAt` (17134) | ffd9 10300-10304, 16072-16095, 22440-22444, 27976-28000, 34163-34165 | 126-F11, 127-F12, 128-F9, 129-F7, 130-F8 (quad part)
- The same G-buffer texels, constants and dither hash are re-fetched for the second pass, for ray 2 and for the second pixel, in sibling branches that dxc cannot merge | ffd9 8849-8914, 10322/10384, 16028-17095, 22459-22541, 32837-32902, 39525-39912, 36035-36064/38212-38241 | 126-F5, 127-F6, 128-F10, 130-F8 (re-fetch part), 131-F9, 131-F7 (dither part)
- Console legacy multiply (`((a == 0.0f) || (b == 0.0f)) ? 0.0f : a*b`, 13677) and signed-zero/NaN `min`/`max` emulation (6803) add 3-5 ALU per operation, also where an operand is a nonzero constant | ffd9 6803, 13677-13693, 15532-15549, 25795-26015, 27565-27752, 28059-28743 | 127-F4 (legacy part), 129-F2, 126-F7, 131-F6 (legacy part)
- The hit-triangle attribute fetch uses per-lane non-uniform typed `Buffer<float4>` and raw loads, with its `view_shifts` slot reloaded 5-6 times | ffd9 20496-20542, 22176-22222, 37519-37629, 39186-39294 | 128-F11, 131-F6
- Continuation rays restart a full traversal from the root after a back-face hit within 0.4 (12757 tests record bit 13); this is the console's algorithm | ffd9 12757-12821, 14893-14949 and the other continuation sites | 127-F3
- All 32 lanes store to the one tile texel in two textures (`_328 = _304 >> 3u`, 4654); 28792/40287 carry a per-lane bit, so the last writer wins | ffd9 28792, 28797, 40287, 40289 | 129-F11, 131-F10
- One 32-lane wave per group (`[WaveSize(32)] [numthreads(32, 1, 1)]`, 40319-40320) may cap resident groups; register pressure (rank 5) probably limits first | ffd9 40319-40320 | 125-F12, 131-F11
- A replaced program keeps the translation's binding interface, and the translator still runs for it (README 30-32, 194-195) | README.md:30-32, 194-195 | 132-F8
- Rejected (see above): the unused `groupshared uint _81[512]` is dropped by dxc | ffd9 159 | 125-F11

## Shortcuts in this area
No slice found a comment beginning `shortcut:` in ffd9788ba9fec033.compute.hlsl, its `.views`, README.md, trace_shadow_rays.hlsli or view_heap_layout.hlsli. One outside the area is cited because it sets rank 1's cap:

| path:line | text | effect |
|---|---|---|
| crates/larp-shader/src/emit/lower.rs:838 (cited by 127 as 836-841) | `// shortcut: a genuine loop of more iterations than this is cut short too.` | narrows behaviour only |
| crates/larp-shader/src/emit/lower.rs:14836-14841 (the compute value, 4,096, that the ffd9 loop carries) | `// shortcut: a pixel loop past 128 iterations, a vertex or mesh loop past 256 or a compute loop past 4,096 is cut short.` | narrows behaviour; it also bounds rank 1's cost at 4,096 passes |

## Measured-cost comments in this area
- None in the area's files.
- Outside the area, cited by 132: apps/larp/build.rs:136-139: "dxc peaks near 260 MB on the largest (3 MiB) source and near 110 MB on `191ecaed66eea3b1`, so the default four workers stay near 1 GB." This is build-time memory only.

## Themes and unknowns
- **The program is the decompiled translation, kept verbatim except at the sites.** Most findings follow from that:
  - every console scalar constant read became a t252 → t253 → raw-load chain (rank 4);
  - every float op is `precise` (rank 3);
  - console idioms are emulated in ALU: legacy multiply, signed-zero min/max, `v_mul_hi` as 64-bit multiplies, DPP as `WaveReadLaneAt`, jump tables as if-ladders;
  - the walk's scratch registers are carried live through each query (rank 5);
  - leftover ballots and lane reads stay, because dxc does not delete wave ops.
  The hand edits are limited to the sites and the waterfalls, and one of those waterfall edits is broken (rank 1).
- **Per-candidate work in the query loops** is the same pattern in ffd9's 36 bodies and in the shared TraceShadowRays body (rank 2): loop-invariant lookups are not hoisted, records are read as dwords, and the sample index is non-uniform. Hoisting is a mechanical change in both.
- **The DXIL answers questions the HLSL leaves open.** The shipped containers sit in `target/shader-replace/`, and `dxc -dumpbin` settled several open points:
  - the 4,096-pass loop survives;
  - `_81` is dropped;
  - the dead wave ops survive;
  - no `fast` flags;
  - which loads are merged.
- **Unknowns, and what would settle them:**
  - Dispatches per frame and lanes per dispatch of ffd9 and of the five TraceShadowRays programs. Every per-frame figure needs these. The diagnostics report "host ray tracing, query programs per frame" (README 302-304), or a GPU capture, would give them.
  - Non-opaque candidates per ray, which size rank 2 and the 65,535 candidate-cap low finding. A GPU capture with ray-query statistics, or counters in the candidate loop, would give them.
  - How many lanes reach rank 1's loop. A single frame's GPU capture would show long-tail waves of ffd9 at about 0.4-0.8 ms each.
  - The register count and occupancy of the ffd9 container (rank 5) and of the `-Od` cascade container (rank 7): from the driver's ISA, e.g. via Nsight.
  - The user's NVIDIA driver version, which decides whether rank 7 applies: the log line "shader replacement using -Od variant" (shader_replace.rs:970-974) says so at run time.
  - The share of mixed waves at ffd9's `_114792` split and at the TraceShadowRays fixed/heap split (rank 6).
