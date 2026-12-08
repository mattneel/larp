# Area: replaced-shaders-6 (`shaders/replace`, HLSL: 9ad3577822ed8af2, a10179ab7eda0dc3, a1b20bc47e3c9597, a1bf269d5b19f025, a41f0b553a07e79d, a74a0746279f960d, a96bb7e19625fc8d, aeb93e0888250bd3, afeea48bbb9913ad, b0f711280e298008, b1e1f8b58b12a8bb)

## Reports read

| slice id | lines of the report | findings in it |
|---|---|---|
| shaders-077 | 1-208 (208) | 13 (F1-F13) |
| shaders-078 | 1-146 (146) | 11 (F1-F11) |
| shaders-079 | 1-228 (228) | 18 (F1-F18) |
| shaders-080 | 1-145 (145) | 9 (F1-F9) |
| shaders-081 | 1-181 (181) | 10 (F1-F10) |
| shaders-082 | 1-182 (182) | 12 (F1-F12) |
| shaders-083 | 1-145 (145) | 11 (F1-F11) |
| shaders-084 | 1-137 (137) | 10 (F1-F10) |
| shaders-085 | 1-117 (117) | 8 (F1-F8) |
| shaders-086 | 1-142 (142) | 9 (F1-F9) |
| shaders-087 | 1-141 (141) | 9 (F1-F9) |
| shaders-088 | 1-159 (159) | 12 (F1-F12) |
| shaders-089 | 1-136 (136) | 10 (F1-F10) |
| shaders-090 | 1-161 (161) | 12 (F1-F12) |
| shaders-091 | 1-143 (143) | 10 (F1-F10) |
| shaders-092 | 1-143 (143) | 9 (F1-F9) |

173 slice findings in all.

How I checked, besides re-reading the HLSL lines cited below: `shaders/replace/README.md` 1-311, `apps/larp/build.rs` 1-60 and 149-218, `crates/larp-gpu/src/shader_replace.rs` 880-1066. I also disassembled the containers the build already made, `target/shader-replace/<hash>.compute.dxil`, with the Windows SDK's dxc (`dxc -dumpbin`, output to a temp folder; nothing in the repo written, nothing built). Each container is newer than its source (for example `9ad3577822ed8af2`: source mtime 1796613337, container 1796614056), so the disassembly is of the code a launch loads. "DXIL" below means that disassembly. Counts from it:

| hash | DXIL lines | container bytes | `rawBufferLoad` | `fmul` / `fadd`+`fsub` (none `fast`) | ops with `fast` | `fcmp oeq …, 0.0` | i64 `mul … 954437177` | `waveActiveBallot` calls | `rayQuery_Proceed` | group-shared globals kept |
|---|---|---|---|---|---|---|---|---|---|---|
| 9ad3577822ed8af2 | 18,019 | 136,748 | 794 | 860 / 673 | 63 | 836 | 2 | 38 | 13 | none (`_77[512]` dropped) |
| a10179ab7eda0dc3 | 15,698 | 119,708 | 493 | 945 / 561 | 20 | 1,150 | 0 | 0 | 0 | `g_lds[2]`, `g_count`, `g_meet` |
| a1b20bc47e3c9597 | 4,595 | 31,072 | 206 | 242 / 215 | 5 | 70 | 0 | 10 | 9 | none |
| a1bf269d5b19f025 | 554 | 4,408 | 8 | – | – | – | 0 | 0 | 0 | `lds[640]` |
| a41f0b553a07e79d | 36,865 | 248,596 | 1,696 | 3,096 / 2,296 | 48 | 539 | 12 | 65 | 25 | none (`_81[512]` dropped) |
| a74a0746279f960d | 5,199 | 36,832 | 180 | 68 / 101 | 44 | 56 | 0 | 1 | 7 | `_66[512]` kept |
| a96bb7e19625fc8d | 20,613 | 134,904 | 848 | 1,750 / 1,329 | 32 | 308 | 4 | 36 | 9 | none (`_77[512]` dropped) |
| aeb93e0888250bd3 | 6,048 | 43,548 | 238 | 84 / 104 | 28 | 86 | 0 | 1 | 7 | `_66[512]` kept |
| afeea48bbb9913ad | 6,396 | 44,548 | 203 | 264 / 247 | 18 | 277 | 0 | 5 | 6 | none |
| b0f711280e298008 | 4,498 | 32,316 | 135 | 218 / 195 | 5 | 202 | 0 | 4 | 9 | `_57[640]` kept |
| b1e1f8b58b12a8bb | 18,065 | 115,704 | 745 | 1,630 / 1,209 | 22 | 188 | 4 | 32 | 9 | none (`_68[512]` dropped) |

dxc marks an ordinary float op `fast`; an op declared `precise` comes out with no fast-math flag (the few `fast` ops above are the non-`precise` ones). So almost every float multiply and add in these containers is precise, which is what the slice reports infer from the source.

A scale fact the slice reports leave out: the upscaler is DLSS, so the title renders below 3840x2160 and the slices' "at 4K" lane counts are upper bounds. For example, at DLSS Quality (2560x1440, an assumption, not in the code) a "one ray per 2 pixels" pass is about 1.84 M lanes, not 4.1 M.

## Ranked findings that apply to the shipped program

Every program here applies to the shipped program as far as the layer is concerned: the build compiles every replacement at `-O3` (`apps/larp/build.rs:196`, `:199`), the release package carries `target/shader-replace/` (README 22-23), no `LARP_*` switch is needed to use them (`LARP_SHADER_REPLACE=0` turns them off), and `apply` takes the `-O3` container for every hash but `191ecaed66eea3b1` (`shader_replace.rs:914-915`, `:992-993`). None of these programs declares `positions` or `heap` in its `.views`, so no diagnostics counters are compiled in. What the code cannot say is how often the title dispatches each program and over how many groups: no Rust names nine of the eleven hashes, and `bvh.rs:278-279` only names two. Every per-frame figure below is therefore per dispatch, with the lane count stated.

| rank | title | where (path:lines) | runs | estimated cost at the scale above, with the arithmetic | kind | verdict | slice finding ids |
|---|---|---|---|---|---|---|---|
| 1 | The two probe-gather programs trace every ray `RAY_FLAG_FORCE_NON_OPAQUE`: every triangle the ray crosses leaves hardware traversal for a shader loop. At site 3 a hardware-only form gives the same answer | a74a0746279f960d.compute.hlsl:150-153, 619, 1543, 3118-3160; aeb93e0888250bd3.compute.hlsl:147-149, 643, 1594, 3792-3834 | per probe ray (one wave per probe, one lane per ray), 3 sites, and once per triangle candidate inside each | Each candidate is a round trip from the RT core to the SM, and the wave waits for its lane with the most candidates. Site 3 (t max 10,000, mask 0xFF) only keeps the nearest back face (committed) and the least front-face t. Two opaque face-culled queries give the same result with no round trips. Example only: 4,096 probes × 32 rays × 10 candidates is 1.3 M shader round trips per site per dispatch, where an opaque query has none. The probe count per frame is not in the code | GPU time | confirmed; the size per frame cannot be told (the dispatch's group count is not in the code) | 085-F1, 085-F2, 089-F1 |
| 2 | The alpha-test body, run for every non-opaque candidate, reloads dispatch-uniform table slots and view shifts (6 loads, 2 extra dependent levels), reads the 32-byte UV transform as 8 single dwords, and rounds to half in software | 9ad3577822ed8af2.compute.hlsl:143-781 (called 2835, 3073, 3337 and in sites 3-5); a41f0b553a07e79d.compute.hlsl:147-1624 (12 bodies); a96bb7e19625fc8d.compute.hlsl:140-630; b1e1f8b58b12a8bb.compute.hlsl:138-626; a1b20bc47e3c9597.compute.hlsl:115-203; afeea48bbb9913ad.compute.hlsl:704-759, 957-994; a74a0746279f960d.compute.hlsl:685-722, 1609-1642; aeb93e0888250bd3.compute.hlsl:700-746, 1651-1697 | per non-opaque candidate, per traced ray, on lanes whose flags lack CULL_NON_OPAQUE | 6 extra uniform loads and 2 serial cache latencies per candidate, ahead of the record → instance → texture slot → sample chain. Example: 1.84 M rays × 2 candidates × 6 loads is 22 M extra loads per dispatch, plus 2 serial L1/L2 latencies (about 2 × 200-400 cycles) on the critical path of each candidate in a loop the whole wave waits on. That is tens of µs to about 0.1 ms per RT-shadow dispatch; candidates per ray are not in the code | GPU time | confirmed. The DXIL keeps the loads inside the candidate block (a96b DXIL 3204-3297: `add i32 %20, 256` → `rawBufferLoad` table → `rawBufferLoad` shift, then the same for `%20, 32` and `%20, 672`). Whether NVIDIA's compiler then hoists them cannot be told | 077-F1, 078-F4, 079-F11, 080-F1, 081-F3, 083-F2, 084-F1, 085-F3, 086-F1, 087-F1, 088-F2, 089-F2, 090-F5, 091-F3, 092-F1 |
| 3 | The console's float semantics are emulated on nearly every op: `precise` everywhere (no FMA contraction or folding), the legacy-multiply zero guard (`a==0‖b==0 ? 0 : a*b`), signed-zero min/max and `frac` clamps | all RT-shadow programs throughout (e.g. 9ad3577822ed8af2.compute.hlsl:1103-1106; a41f0b553a07e79d.compute.hlsl:6205, 12166-12168; a96bb7e19625fc8d.compute.hlsl:4770-4771; b1e1f8b58b12a8bb.compute.hlsl:953, 1505); a10179ab7eda0dc3.compute.hlsl:126, 187-193 (`lmul`, `fmin_c`, `fmax_c` in the march and `light_one`); afeea48bbb9913ad.compute.hlsl:1286-1301; b0f711280e298008.compute.hlsl:1070-1093 (in the per-light loop) | every lane, on every executed path (a10179 and b0f7: per march pass or per light) | DXIL: 0 `fast` on 1,750 fmul + 1,329 fadd/fsub (a96b), 3,096 + 2,296 (a41f), 1,630 + 1,209 (b1e1); 308 / 539 / 188 / 836 (9ad) / 1,150 (a10179) compares to 0.0 for the guards. If a lane runs about a third of a96b's static code: about 600 unfusable mul+add pairs plus about 100 guards × 3 ops ≈ 900 extra ALU ops. × 1.84 M lanes ≈ 1.7 G ops ≈ 0.08 ms at about 2×10^13 FP32 ops/s (the GPU rate is an assumption, not from the repo). About the same per dispatch for a41f, b1e1 and 9ad, and per march pass in a10179 | GPU time | confirmed (DXIL counts above); the share of the programs' time that is ALU, as against ray or memory latency, cannot be told | 077-F2, 078-F1, 079-F4, 080-F3, 081-F1, 081-F6, 082-F1, 083-F5, 083-F6, 084-F3, 084-F7, 085-F5, 086-F4, 087-F2, 087-F5, 088-F1, 088-F3, 089-F9, 090-F1, 090-F2, 091-F4, 091-F7, 092-F3 |
| 4 | Title constants are read per lane through a three-deep chain (t252 slot → t253 shift → raw view), one dword at a time, each with a wrap select and clamp, and are re-resolved at each use and on each sibling branch | every translated program (e.g. 9ad3577822ed8af2.compute.hlsl:4336-4346; a41f0b553a07e79d.compute.hlsl:11176-11178, 14115-14119; a96bb7e19625fc8d.compute.hlsl:5963-5980; afeea48bbb9913ad.compute.hlsl:66, 1349-1353/1671-1675/2019-2023/2352-2356; a10179ab7eda0dc3.compute.hlsl:1203-1879 `light_one`) | every lane, per dispatch | DXIL: 1,696 (a41f), 848 (a96b), 794 (9ad) and 745 (b1e1) `rawBufferLoad` against 2-3 `cbufferLoad` each. If a lane issues about 350 of them: 1.84 M lanes × 350 / 32 ≈ 20 M warp load instructions, about 0.1 ms of load issue at about 160 G warp instructions/s (82 SMs × 1/clock × 2 GHz, an assumption), largely overlapped with the traces; plus 2 serial latencies at the head of each chain | GPU time | confirmed (the counts are read, and the DXIL keeps the separate dword loads); how much overlaps with ray latency cannot be told | 077-F3, 078-F2, 079-F8, 079-F15, 080-F5, 080-F6, 081-F4, 081-F5, 082-F2, 082-F11, 083-F7, 084-F6, 085-F8, 086-F5, 086-F6, 087-F3, 087-F4, 088-F4, 088-F5, 088-F10, 089-F4, 090-F7, 090-F8, 091-F5, 092-F5, 092-F7 |
| 5 | A per-lane test picks one of two whole copies of the program, or one of two trace sites (sky against geometry, a depth-equality test). A wave that holds both kinds of lane runs both, traces included, one after the other | 9ad3577822ed8af2.compute.hlsl:859-864, 5648-5654; b1e1f8b58b12a8bb.compute.hlsl:686-691, 6310-6319; a41f0b553a07e79d.compute.hlsl:2016, 7303/7571 against 8445-8490/8726; 10379, 15675/15942 against 16832/17097; 18519-18520, 20447/20693 against 21441/21749 | per wave that straddles a sky silhouette or a depth edge | Such a wave pays for both traversals and both candidate loops. If 10% of waves are mixed (an example; the share is the scene's), that is about +10% of the dispatch's tracing time | GPU time | confirmed, but rarer: only waves on silhouettes or depth edges. It is the console program's own branch structure | 077-F4, 081-F2, 083-F1, 091-F1 |
| 6 | RTDistantLODLightShadow traces sites 1-4 even where the result is multiplied by an exact 0 (the screen-space march already found the occluder) | b0f711280e298008.compute.hlsl:1380, 1515-1541 (`_2650`), 1588, 1716, 1853-1868, 1932; 2185, 2281, 2374-2376, 2437 | per lane per light segment, at up to 4 sites | One or two full traversals, with their candidate loops, per lane whose march factor is 0. A wave pays for its slowest lane. Share of lanes unknown | GPU time | confirmed: `_8647` feeds only `_8690` → `_8691` → `_8693 = _8691 * _8692`, used only as `((_8691 == 0.0f) \|\| (_8692 == 0.0f)) ? 0.0f : _8693` (1932). `_8692 = asfloat(_2650)` is 0 once the first march sample hits (1515-1541); the share of such lanes cannot be told | 090-F3 |
| 7 | The water volumetrics run the whole per-lane setup (about 20 texture fetches, about 70 constant loads and about 200 ALU ops) on every thread, before the tests that send most lanes away | a10179ab7eda0dc3.compute.hlsl:2610-2640 (setup 473-1168) | every thread of the dispatch | Half-size of the render: 0.92 M threads (DLSS Quality, assumed) to 2.07 M (4K). × about 20 fetches is 18-41 M fetches, about 30-60 µs at about 650 Gtexel/s (assumed), plus about 0.2-0.4 G ALU ops, for threads that are out of the image, "leave" at 2626, or are stored dry at 2632. The share of water pixels is the scene's | GPU time | confirmed: `K = setup(lx, ly, gid);` (2617) runs before `if (live)` (2619) and the leave test (2626); the header (24-27) puts setup inside each copy on the console | 079-F1 |
| 8 | The ray-tile sort does all its work in group 0: 256 threads each walk n/256 words serially, 4 times. Groups 1-31 only pass the barriers | a1bf269d5b19f025.compute.hlsl:103-235 (131-145, 171-183, 188-196, 222-234) | once per dispatch of the scattering classify pass, (32,1,1) groups | About 4 × ⌈n/256⌉ dependent load → LDS-atomic iterations on one SM. For example n = 32,400 tiles gives 127 words per thread, about 500 serial iterations × 0.3-0.5 µs of latency each ≈ 0.15-0.25 ms of the pass. n is not in the code | GPU time | confirmed (`uint t = (g << 8u) + index;` 107, `first = chunk * t` 132: groups ≥ 1 have `first ≥ n`); it is the console's own shape (header 12-17) | 079-F16 |
| 9 | Huge single functions (up to 26,894 lines, 12 inline queries) carry dozens of values across every `TraceRayInline`/`Proceed`, in one-wave (32-thread) groups: register pressure and low residency for latency-bound passes | a41f0b553a07e79d.compute.hlsl:1626-26885, 26887-26888; 9ad3577822ed8af2.compute.hlsl:10289-10291; a96bb7e19625fc8d.compute.hlsl:12742-12743; b1e1f8b58b12a8bb.compute.hlsl:11809-11810; a10179ab7eda0dc3.compute.hlsl:424-471, 1187 (`static Setup K`); aeb93e0888250bd3.compute.hlsl:147-149; b0f711280e298008.compute.hlsl:2621 | every dispatch of these programs | not computable from source or DXIL (the register count is the driver's). The 248,596-byte a41f container has 1,696 raw loads and 25 `Proceed` calls in one function | GPU time | cannot tell: needs the SASS register count and residency (Nsight). The one-wave groups follow README "Per stage" (keep the console's group size) | 078-F3, 079-F7, 080-F3, 081-F10, 082-F9, 083-F3, 084-F2, 089-F10, 090-F11 |

Rank 1 is high: it multiplies traversal work for a whole class of dispatches. Ranks 2-9 are medium (rank 9 as claimed by its readers, unsettled). Nothing in these programs grows over a session: no counter, list or loop bound here depends on play time, so none of this explains the user's later fall to the high teens or the audio crackle.

## Details

### The programs in these reports

All eleven are compiled the same way: `dxc -nologo -T cs_6_6 -E main -HV 2021 -O3 -Qstrip_reflect -Qstrip_debug`, validated (`apps/larp/build.rs:118`). Each includes `view_heap_layout.hlsli`, so each is built twice, into `target/shader-replace/` (1,000,000-slot heap) and `heap-2097152/` (`build.rs:193-199`). None gets the `-Od` sidecar, which is only for `191ecaed66eea3b1.compute` (`build.rs:194`, `:200-203`). `apply` takes `o3_variant` for them (`shader_replace.rs:992-993`). No fast-math or 16-bit flags are passed.

| hash | name from its header comment | lines | what it does in a few words | ray-query sites | how it is compiled |
|---|---|---|---|---|---|
| 9ad3577822ed8af2 | RTShadowTrace32TemporalHQ_OneOver4RPP | 10,296 | shadow ray per 2×2 block (sky / geometry copies), temporal filter of 4 pixels per lane; `[WaveSize(32)] [numthreads(32,1,1)]` | 6: near 0/3, continuation 1/4 (`RAY_FLAG_ACCEPT_FIRST_HIT_AND_END_SEARCH`, mask 0xE5, scene0), far 2/5 (+SKIP_PROCEDURAL, per-lane cull/CULL_NON_OPAQUE, mask 0xA0, scene1); t max 4096; cap 65535 candidates | -O3, both heap variants; 136,748 B |
| a10179ab7eda0dc3 | CS_TransmissionVolumetrics_VolumePortalsOnly | 2,641 | water in-scatter/transmittance over the half-size image, 6-segment march, cluster lights, froxel slices; 8×8 threads = one console wave of 64 | 0 | -O3; 119,708 B |
| a1b20bc47e3c9597 | CS_RTDistantShadowTrace32_Tiled_d6296256_Wrapped (pass_rt_dirshadow_dispatch) | 1,959 | distant directional shadow, 8×4 pixels per 32-lane wave | 4: `ACCEPT_FIRST_HIT_AND_END_SEARCH \| CULL_BACK_FACING_TRIANGLES`, mask 0xA0, cap 65535 | -O3; 31,072 B |
| a1bf269d5b19f025 | CS_SortRayTiles | 235 | two-pass LDS radix sort of the ray-tile lists, (32,1,1) groups of 256 threads | 0 | -O3; 4,408 B |
| a41f0b553a07e79d | RTShadowTrace32TemporalHQ_OneOver2RPP_TiledFarOnly | 26,894 | tiled far-only shadow trace, 2 pixels per lane, G-buffer decode, temporal reprojection; one wave per group | 12, all far: `ACCEPT_FIRST_HIT_AND_END_SEARCH \| SKIP_PROCEDURAL_PRIMITIVES`, runtime `516 \| cull \| (0 or 0x80)`, mask 0xA0, t max 4096, cap 65535 | -O3; 248,596 B |
| a74a0746279f960d | IrradianceCache_GatherVBuffer | 3,853 | one probe per wave, one ray per lane; hit material/vertex fetch, probe texels, counters | 3, all `RAY_FLAG_FORCE_NON_OPAQUE` (sites 1-2 mask 0x58 on t248, site 3 mask 0xFF t max 10,000 on t249); caps 65534 and 2^32-1 | -O3; 36,832 B |
| a96bb7e19625fc8d | RTShadowTrace32TemporalHQ_OneOver2RPPFarOnly | 12,749 | far-only shadow trace, two pixels per lane (8×4 tile), bilateral upsample | 4 far, flags as a41f | -O3; 134,904 B |
| aeb93e0888250bd3 | Primary_GatherVBuffer | 4,564 | probe gather like a74a (one probe per wave), G-buffer-like record out | 3, all `RAY_FLAG_FORCE_NON_OPAQUE` as a74a | -O3; 43,548 B |
| afeea48bbb9913ad | CS_RTDistantShadowTraceLeakPlugTemporalUpsample4X32_Tiled | 2,618 | contact ray then far shadow ray in two parts for a pixel quad, 4× temporal upsample | 3: rq1 contact (t max 20, CULL_NON_OPAQUE, empty loop), rq2/rq3 far with alpha bodies, cap 65535 | -O3; 44,548 B |
| b0f711280e298008 | RTDistantLODLightShadow | 2,627 | per-tile light list in LDS, per-light screen-space march + shadow ray | 4: `ACCEPT_FIRST \| CULL_FRONT \| SKIP_PROCEDURAL` + per-lane CULL_NON_OPAQUE, mask 0xC0, every candidate committed | -O3; 32,316 B |
| b1e1f8b58b12a8bb | RTShadowTrace32TemporalHQFarOnly | 11,816 | far-only shadow trace, sky / geometry copies, 8×4 tile per wave | 4 far, flags as a41f | -O3; 115,704 B |

### 1. The two probe-gather programs trace every ray `RAY_FLAG_FORCE_NON_OPAQUE`

- **What the code does.** `static RayQuery<RAY_FLAG_FORCE_NON_OPAQUE> _1010;` and the same for `_1611` and `_3611` (a74a0746279f960d.compute.hlsl:151-153). Every trace passes `2u` as its flags: `_1010.TraceRayInline(_48, 2u, 88u, _6ident);` (619) and `_3611.TraceRayInline(_53, 2u, 255u, _8ident);` (3118). In aeb93e0888250bd3 it is the same: 147-149, 643, 1594, 3792. Each `Proceed()` that returns therefore runs shader code. At sites 1-2 that code is a material-record body; at site 3 it is:
  ```
  float _4768 = _3611.CandidateTriangleRayT();
  bool _4769 = _3611.CandidateTriangleFrontFace();
  ...
  if (_4771 != 254u) { _3611.CommitNonOpaqueTriangleHit(); }
  ```
  (a74a 3150-3158; aeb9 3826-3833). The site-3 loop stops only at `site3_count == 4294967295u` (a74a 3144-3149; aeb9 3818-3823).
- **Why it costs.** An opaque triangle is resolved inside the RT core. A FORCE_NON_OPAQUE candidate stops traversal, returns to the SM, runs the body, and resumes. The 32 lanes of a probe wave each have their own candidate count, and the wave runs until the lane with the most is done. Site 3's ray reaches t 10,000 with mask 0xFF, so before the first back-face commit shortens it, every front face the ray crosses is a round trip.
- **What I re-read.**
  - a74a 1-60: the header's site table says `| Flags | FORCE_NON_OPAQUE |`. The console's walk took every triangle as a candidate, so the translation's flag is the console's.
  - a74a 148-156, 612-622, 3108-3165, and aeb9 3815-3835 and 3860-3872: what site 3 leaves is used only to compare the committed back-face t (`_4447`) with the least front-face t (`_4445`), via `bool _4458 = (_4447 < _4445) && ...` (aeb9 3869).
  - Whatever the candidate order, every front face nearer than the nearest back face is reported. The test therefore has the same outcome as with the nearest back face (an opaque query with `RAY_FLAG_CULL_FRONT_FACING_TRIANGLES`) and the nearest front face (`RAY_FLAG_CULL_BACK_FACING_TRIANGLES`), except on exact ties. Both of those run wholly in hardware.
  - Sites 1-2 decide commit from the material record (a74a 685-722), so they can become opaque only for geometry the host builds `D3D12_RAYTRACING_GEOMETRY_FLAG_OPAQUE`.
- **How sure; what it depends on.** The mechanism and the equivalence at site 3 are read from the code. The cost per frame depends on how many probes the title gathers per frame and on the triangles per ray. Neither is in the repository: `bvh.rs:270-284` does not list these hashes.
- **Direction of a fix.**
  - Site 3: two opaque face-culled queries (or one per face kind) in place of the non-opaque loop.
  - Sites 1-2: build the host bottom levels with the opaque flag where the material record always commits, and drop FORCE_NON_OPAQUE for those.
  - Add `RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES` to the template flags.

### 2. Alpha-test bodies reload dispatch-uniform table slots and shifts for every non-opaque candidate

- **What the code does.** Every RT-shadow program runs the console's alpha test as `siteN_commits(...)` inside `while (rq.Proceed())` whenever `rq.CandidateType() == CANDIDATE_NON_OPAQUE_TRIANGLE` (9ad3577822ed8af2.compute.hlsl:2825-2840). In 9ad's body (143-246):
  - The table slot of the record buffer is read from `table_lists` at `a0` three times (`uint b7 = asuint(asfloat(table_lists.Load<uint>((a0 >> 2u) * 4 + 0)));` 160, again 168 and 238), each followed by its `view_shifts` load (161, 169, 239).
  - The instance table at `a5 + 32` and the UV-transform table at `a5 + 672` are resolved the same way (191-193, 198-200). `a0` and `a5` are user-data values, so all of these are the same for every candidate, lane and wave of the dispatch.
  - The 8 dwords of the UV transform are 8 separate clamped `Load<uint>` (201-216).
  - The texture index comes from the instance record, then a `NonUniformResourceIndex` `SampleLevel` (216), a software f32→f16 rounding (217-242), and the cutoff load (243).
  
  The same body shape is in a41f (12 bodies, 147-1624), a96b (140-630), b1e1 (138-626), a1b2 (115-203), afeea (704-759, 957-994), and, without the sample, a74a (685-722, 1609-1642) and aeb9 (700-746, 1651-1697).
- **Why it costs.** The record load cannot issue until the slot and then the shift have arrived: two serial cache latencies per candidate that buy nothing, and 6 load instructions. All of it sits in the loop the whole wave waits on (accept-first, 32 lanes, the wave runs as long as its lane with the most candidates).
- **What I re-read.** 9ad 143-246 and 2815-2848 show the above. a96b's DXIL, 3181-3300, shows `-O3` did not hoist it. The candidate block `; <label>:2823` recomputes `%2828 = add i32 %20, 256` and then `rawBufferLoad` of t252 (`%2834`) and of t253 (`%2842`) before the record load (`%2855`). It does the same again for `add i32 %20, 32` (`%2883` → `%2888` → `%2895`) and `add i32 %20, 672` (`%2912` → `%2917`). Within one body the three `a0` reloads were merged into one. slice 083 found the same in a41f's DXIL (`%18227 = add i32 %16, 256`).
- **How sure; what it depends on.** The loads are confirmed in the container. Two things are not known: how many non-opaque candidates a ray meets on lanes without `CULL_NON_OPAQUE` (the per-lane dither decides that, e.g. a96b 2642-2673), and whether NVIDIA's compiler hoists the read-only loads past `Proceed`. I rate it medium, not high (080-F1 and 092-F1 said high). It adds a fixed cost per candidate to a loop that is the console's own; it does not multiply the work.
- **Direction of a fix.**
  - Resolve the three slots and shifts (and their handles) once before `TraceRayInline` and pass them into `siteN_commits`.
  - Read the transform with two `Load4` at one clamped base (the wrap case `b < s` is the rare branch).
  - Use `f16tof32(f32tof16(x.y))` for the cutoff compare (low entry below).
  - The larger lever is outside the HLSL: opacity data for the host structures (opaque flags or opacity micromaps), so fewer candidates reach the body.

### 3. Console float semantics on nearly every op: `precise`, legacy-multiply zero guards, signed-zero min/max

- **What the code does.** The translated programs declare nearly every float temporary `precise`, e.g. `precise float _1161 = _1158 * _1160;` / `float _1165 = (_1162 || _1163) ? 0.0f : _1161;` (9ad3577822ed8af2.compute.hlsl:1103-1106). The hand-written a10179 does it through `#define P precise` and `float lmul(float a, float b) { P float r = a * b; return (a == 0.0f || b == 0.0f) ? 0.0f : r; }   // v_mul_legacy_f32` (126, 187). Its `fmin_c`/`fmax_c` (188-189) add an or/and/compare/select around each min/max.
- **Why it costs.** A `precise` mul followed by an add cannot be contracted to one FMA, folded (`x + 0.0f`, `0.0f * x`), or reassociated. Each legacy multiply adds two compares, an or and a select. In b0f7 this sits inside the per-light loop (1025-1308); in a10179, inside the 6-pass march and `light_one`.
- **What I re-read.** a10179 126 and 187-193. The DXIL counts in the table at the top: a96b has 1,750 fmul and 1,329 fadd/fsub without `fast`, against 32 `fast` ops, and 308 `fcmp oeq …, 0.0`; a41f has 3,096 / 2,296 and 539; 9ad has 860 / 673 and 836; a10179 has 1,150 zero compares. The `mad()` calls come out as `dx.op.tertiary` opcode 46 (FMad), which the driver may fuse; the separate `precise` mul/add pairs may not be.
- **How sure; what it depends on.** The instruction overhead is certain. Its time is about 0.05-0.1 ms per RT-shadow dispatch by the arithmetic in the table, if that part is ALU-bound, which a ray-latency-bound pass may not be. It depends on the dispatch size, which is not in the code.
- **Direction of a fix.** The headers (e.g. a10179 100-104) keep the console forms wherever it is not shown that no operand is infinite or NaN. Drop `precise` and the guard where the operands are constants, unorm-decoded values, clamped weights or normalised vectors. Keep them only for the comparisons that decide a shadow or a hit (t min/t max, depth equality).

### 4. Constants read per lane through t252 → t253 → raw view, dword by dword, re-resolved at each use

- **What the code does.** Each read of a title constant table is `uint _x = asuint(asfloat(table_lists.Load<uint>(...)))`, then `view_shifts.Load` of that slot, then `heap_ByteAddressBuffer(slot).Load<uint>((min(((o < shift) ? k : o), 2147483584u) >> 2u) * 4 + 0)` for each dword. For example `float _15638 = asfloat(heap_ByteAddressBuffer(_15593).Load<uint>((min(((_15631 < _15602) ? 68u : _15631), 2147483584u) >> 2u) * 4 + 0));` (a96bb7e19625fc8d.compute.hlsl:5974). A `float4` row is 4 such loads (a41f0b553a07e79d.compute.hlsl:14115). The slot is resolved again at each use: `_142+320` 13 times in one slice of a41f (082-F2); `_107` 10 times in b1e1's second half (092-F5); afeea's 4 output pixels each redo the same `table_cbv` rows, 9 dwords and 4 reciprocals in sibling `else` branches (afeea 1349-1353, 1671-1675, 2019-2023, 2352-2356).
- **Why it costs.** These values are uniform for the dispatch, and the console read them with scalar loads. Here each lane issues the chain. GVN merges only the copies that dominate one another; repeats in sibling branches, or after a `Proceed` loop or a UAV store, stay. Each dword load also carries the wrap select and clamp, and the per-address clamp keeps dxc from forming `Load4`.
- **What I re-read.** The DXIL counts: 1,696 / 848 / 794 / 745 `rawBufferLoad` (a41f / a96b / 9ad / b1e1) against 2-3 `cbufferLoad` per program. a96b DXIL 3181-3300 shows the single-dword form (`i8 1` mask) with a `UMin` and a select before each load. In b1e1 670-680 the same table `_216`'s slot is re-read at 677 and 693, within lines of each other.
- **How sure; what it depends on.** The instruction counts are certain. On NVIDIA, uniform addresses coalesce to one transaction and hit L1, so the cost is load issue and the latency at the head of each chain. How much of that hides under the traces cannot be told.
- **Direction of a fix.** In the hand-maintained files, resolve each table's slot and shift once at the top of `comp_main` (they depend only on user data). Read rows with `Load4` at one clamped base. Reuse the values across the per-pixel copies and the sites.

### 5. A per-lane choice between two copies of the program (or two trace sites) makes mixed waves run both

- **What the code does.**
  - **9ad.** `bool _372 = 0.0f == _343;` / `if (_372)` (9ad3577822ed8af2.compute.hlsl:859, 864) sends sky-centre lanes to a copy with sites 0-2, and the rest to a near-identical copy with sites 3-5 (5648-5654).
  - **b1e1.** `bool _306 = 0.0f == _281;` / `if (_306)` (b1e1f8b58b12a8bb.compute.hlsl:686, 691), with sites 0-1 in the first copy and 2-3 in the second (`else` at 6317).
  - **a41f.** `bool _1325 = 4294967295u == _661;` (2016), a per-pixel depth-equality test, puts site 2 under `if (_1325)` (7303, trace 7571) and site 3 on the other side (`_20718 = false;` 8445, vote 8490, trace 8726). Sites 6/7 (10379, 15675, 16832) and 8/9 (`_54724 = ... (9.9999997e-06f > abs(_54716))`, `if (_55354)`, 18519-18520, 20447; `else` 21441) are split the same way.
- **Why it costs.** In a 32-lane wave holding both kinds of lane, the two traversals and their candidate loops run one after the other under partial masks, so the wave pays for both.
- **What I re-read.** 9ad header 65-71 (site table). b1e1 669-719 and 6317-6320. a41f 2016, 7303, 8445, 8461, 8490, 18517-18520, 20447, 21441, and the `TraceRayInline` lines (3946 … 25500).
- **How sure; what it depends on.** The split is read; it is the console program's own branch structure, kept by the translation. Only waves that straddle a sky silhouette or a depth edge pay. How many do is a property of the scene, so the cost is "the mixed share of the dispatch's tracing time". The slices' 2× figure applies only to those waves.
- **Direction of a fix.** Choose the trace pixel and ray parameters per lane first, then run one shared decode and one trace site, branching only after the trace.

### 6. RTDistantLODLightShadow traces rays whose result is then multiplied by an exact 0

- **What the code does.**
  - The screen-space march sets `_2650` (b0f711280e298008.compute.hlsl:1380, then 1515-1541). Once the first march sample hits, `_2582` is 0, and every later step only scales it, e.g. `uint _2596 = ... ? asuint((_2585 == 0.0f) ? 0.0f : _2586) : _2582;`.
  - Sites 1-2 (1588, 1716) then trace. Their only output that is read, `_8647`, feeds `_8690`, `_8691` and `precise float _8693 = _8691 * _8692;` (1853-1868, with `float _8692 = asfloat(_2650);`). That is used only as `precise float _8876 = (-1.0f) + (((_8691 == 0.0f) || (_8692 == 0.0f)) ? 0.0f : _8693);` (1932). Sites 3-4 (2185, 2281) feed `_15271 = _15269 * _15270` with `_15270 = asfloat(_9390)` (2374-2376, 2437) in the same way.
- **Why it costs.** Where the march factor is 0, the trace's result cannot change the output, but each such lane still runs one or two full traversals, and its wave waits for it.
- **What I re-read.** 1510-1600 and a grep of every use of `_8647`, `_8648`-`_8650`, `_8690`, `_8691`, `_8693` and `_2650` (1372, 1380, 1541, 1679-1693, 1834-1837, 1853-1868, 1932, 2000-2002). `_8648`-`_8650` reach only `_9391`-`_9393`, which nothing reads (090-F3).
- **How sure; what it depends on.** The dataflow is read. The saving equals the share of lanes already occluded in screen space, which is the scene's.
- **Direction of a fix.** Guard sites 1-2 with `_2650 != 0u` and sites 3-4 with `_9390 != 0u`, and leave their outputs at the miss values. The output is the same bit for bit.

### 7. The water volumetrics run the full per-lane setup on every thread

- **What the code does.** `main` calls `K = setup(lx, ly, gid);` (a10179ab7eda0dc3.compute.hlsl:2617) before the out-of-image test is used (`if (live)`, 2619), before the leave test `if (!(m14 > m19))` (2626), and before the dry store (2629-2634). `setup` (473-1168) makes 2 gathers, about 18 samples and loads, about 70 constant loads and the phase and hash ALU (079-F1 lists them).
- **Why it costs.** The header says the console runs setup inside each copy, for the copy's lanes only (24-27: "setup() (0x1d8-0x1e1c), the per-lane part of a copy"). Here threads outside the image, threads that leave, and dry threads pay it and then do nothing with it. The arithmetic is in the table: 18-41 M fetches per dispatch.
- **What I re-read.** 2599-2641, and the header 1-123. The header (9-10) also records that this file already halves the translation's samples (68 → 49) by running setup once, not once per copy.
- **How sure; what it depends on.** The ordering is read. The waste equals the share of non-water and out-of-image threads, which the code does not show.
- **Direction of a fix.** Compute only u, v (and what the gathers need) first. Run the gathers and the leave/dry tests, then call the rest of `setup` only where `copy1 || copy2`.

### 8. CS_SortRayTiles does all its work in one group

- **What the code does.** `uint t = (g << 8u) + index;` (a1bf269d5b19f025.compute.hlsl:107), `uint chunk = (n + 255u) >> 8u;` and `uint first = chunk * t;` (131-132). In groups 1-31, `t ≥ 256`, so `first ≥ n` and `mine` is false. Group 0's 256 threads each walk `chunk` consecutive words, 4 times (histogram 137-145, scatter 171-183, histogram 188-196, scatter 222-234). Each word is a typed `RWBuffer<float4>` load and an LDS `InterlockedAdd`; each scatter word also loads and stores a whole element (179-180, 230-231).
- **Why it costs.** It is a serial, latency-bound walk on one SM: about 4 × ⌈n/256⌉ dependent iterations per thread, and lanes of a wave read addresses `chunk × 16` bytes apart, so nothing coalesces.
- **What I re-read.** The whole file, 1-235. The header (2, 12-17) says the console dispatches (32,1,1) and that groups 1-31 do nothing ("in groups 1 to 31 it is at least 256, so the range is empty"). This is the console's own shape.
- **How sure; what it depends on.** The shape is certain. Its time depends on n, the list's count, which is read at run time (118). A pass after it that depends on its output waits for it.
- **Direction of a fix.** Interleave words across lanes (`i = first_lane + k·256`) so loads coalesce, or spread the work over the 32 groups with a multi-group radix sort. Store only x where nothing reads y, z, w (079-F17).

### 9. Huge single functions with large state live across each ray query, in one-wave groups

- **What the code does.**
  - **a41f.** `comp_main` runs 1626-26885 with 12 inline queries. Each site carries the walk's "scratch" registers through the trace, e.g. `_19680 = _13876; // the walk's scratch: its value at E` (a41f0b553a07e79d.compute.hlsl:7606), and 23-30-value phi groups after the sites (083-F3).
  - **Group size.** Every program but a10179 and a1bf is `[WaveSize(32)] [numthreads(32, 1, 1)]`.
  - **a10179.** It keeps a `static Setup K;` of about 90 scalars and 57 static view handles live through the march (a10179 1187, 240-348).
  - **aeb9 and a74a.** They declare their three `RayQuery` objects `static` (aeb9 147-149, a74a 151-153).
- **Why it costs.** Inline ray queries are latency-bound and need many resident warps. A large live set raises the register count of the whole program. One-warp groups are also capped by the per-SM resident-block limit before the warp limit.
- **What I re-read.** a41f 60-87 (the header's scratch columns and "Not established: the scratch values above"), and 26887-26888 via the slice reports. The DXIL is one function per program (a41f: 36,865 lines, 25 `Proceed` calls).
- **How sure; what it depends on.** Cannot tell. Neither HLSL nor DXIL shows the registers NVIDIA's compiler allocates, or the occupancy that results. The per-SM block limit of this GPU is not in the repository. README "Per stage" asks that the console's group size be kept unless the program is rewritten to do one console group's work with another.
- **Direction of a fix.** Read the SASS register count and achieved occupancy in Nsight for a41f, a96b, b1e1 and 9ad first. If it is the limit, drop the scratch carries the headers call unestablished, recompute cheap values after the trace, or split decode from trace.

## Only with a switch or in diagnostics builds

| title | where | which switch or build | cost when on | ids |
|---|---|---|---|---|
| (none in this area) | the eleven sources have no `#if`/`#ifdef` beyond `view_heap_layout.hlsli`'s include guard and heap-size default; no `.views` declares `positions` or `heap`, so no diagnostics counter (`u252`) is bound | – | – | – |

Two switches touch these programs only as a whole and carry no cost finding: `LARP_SHADER_REPLACE=0` (the translation runs instead; `shader_replace.rs:306-307`), and `LARP_NVIDIA_SHADOW_REPLACE` (only for `191ecaed66eea3b1`, `shader_replace.rs:914-915`). The latter is read by `std::env::var` on every `apply` call (`shader_replace.rs:946`), once per program replaced, not per frame (077 and 090 notes).

## Rejected or downgraded

| slice finding id | what it claimed | why it is wrong or smaller, with the lines that show it |
|---|---|---|
| 080-F1 | high: the candidate body's uniform reloads | medium (rank 2). The reloads are real and stay in the DXIL (a96b DXIL 3204-3297), but they add 2 cached latencies and 6 loads to each candidate. They do not multiply the work, and the candidate count is the scene's |
| 092-F1 | high: alpha body per candidate in an "effectively unbounded" loop | medium (rank 2). The per-candidate alpha test is the console's own walk (header 8-19 of each file). The host-only overhead is the reloads of rank 2; the cap is the console's (next row) |
| 080-F2, 077-F5, 082-F5 (cap part), 088-F2 (cap part), 090-F12, 079-F13 (cap part) | the candidate cap of 65535 does not bound work; a lane can test more than the console | low. The cap is the console's own literal and test. The header proves the host never stops earlier and may go on where the console stopped (9ad 50-63, a41f 59-63), because a candidate is never more than a node visit. The work per ray is set by the scene's candidates, which the console paid as well. A lower cap would change shadows |
| 089-F3 | medium: sites 1/2 may run 16× the passes of the earlier build, which stopped at 4,096 | low. The translator's 4,096 bound was not a working limit: its trip ended the program (aeb93e0888250bd3.compute.hlsl:17-18 "4096 passes, whose trip ended the program"; a74a 17-18). The console's caps (65534, 2^32-1) are restored on purpose |
| 085-F2 | medium: site 3's cap is 2^32 | merged into rank 1. The cap is the console's (a74a 26-27); the cost is that of the non-opaque loop |
| 086-F3 | medium: every lane traces when any lane of the wave votes | low. It is confirmed: `uint _3548 = 1u;` … `bool _3566 = int(_3548) > int(0u);` (a96b 2786-2807). But it is the console's scalar branch, only mixed waves at the light terminator pay, and whether those lanes' results are read is not established (a96b 3345 reads `_7976` across lanes) |
| 092-F2 | medium: the continuation path re-decodes the same pixel | low. It is confirmed: `_23522` at 8913 repeats `_16550` at 6479 (b1e1f8b58b12a8bb.compute.hlsl). But it runs only on lanes that reach the `else` at 8911, the console's code does the same, and the cost is about 10 texture fetches and 30 cached loads per such lane: under about 20 µs even if a third of 1.84 M lanes take it |
| 091-F2 | medium: up to 3 lanes of a 2×2 block trace the identical ray | low. It is confirmed (`_349`/`_350` from the argmax of the block, b1e1 694-713). But only sky lanes (`_306`, own depth 0) in a block that also holds geometry trace (an all-sky block takes `_352` at 714-719), so only silhouette blocks pay |
| 079-F3 | medium: lights walked per lane give divergent record loads and non-uniform descriptors | low. The per-lane walk visits each lane's own bits of the same mask in the same order (a10179 header 68-73; loop 2477-2499). Its trip count is at most the console's OR-walk's. On NVIDIA a per-lane load with equal addresses is one transaction, and there is no scalar-load path to lose. What remains is extra transactions where lanes hold different lights at the same pass |
| 078-F3 | medium: one 32-lane wave per group | cannot tell (rank 9): the register count and the per-SM block limit are not in the repository |
| 077-F13 and the notes of 080, 081, 082, 084, 086, 087, 088, 091, 092 | an unused `groupshared uint _77/_81/_68[512]` (2 KiB) may survive and cost occupancy | wrong for 9ad, a41f, a96b and b1e1: their DXIL has no `addrspace(3) global` at all, so dxc dropped the arrays. It holds only for a74a and aeb9, whose `_66[512]` stays because of its write-only stores (085-F7, 089-F8), and for b0f7's `_57[640]` (090-F11) |
| 077-F7, 079-F12 | the software half rounding keeps `.x`, and `.y` is dead | detail wrong, finding kept: `(... | (y_bits << 16u)) >> 16u) & 65535u` keeps channel 1 (`.y`), and the `.x` conversion is dead (9ad 242; a1b2 198 with its comment "the sample's channel 1 (as f16)", 196) |
| 084-F1 | far-ray t max `asfloat(1166016512u)` = 5000.0 | detail wrong: 0x45800000 is 4096.0, as the other reports say; the finding is merged into rank 2 |
| 083-F5, 083-F6, 081-F6, 084-F7, 085-F5, 087-F5, 088-F3, 089-F9, 091-F7 | low: `precise` / legacy-multiply emulation | raised into the merged rank 3 (medium). Per site it is small, but it covers every program and the whole body (DXIL counts at the top) |
| 080-F5, 080-F6, 081-F4, 081-F5, 083-F7, 084-F6, 085-F8, 086-F5, 086-F6, 087-F4, 088-F4, 088-F5, 088-F10, 089-F4, 091-F5, 092-F5, 092-F7, 079-F8, 079-F15, 082-F11, 090-F7, 090-F8 | low: repeated table/shift loads, scalar dword loads | raised into the merged rank 4 (medium), on the same reasoning |

## Low findings

- The candidate cap is the console's literal (65535 / 65534 / 2^32-1), counted per candidate where the console counted node visits. It never stops a ray earlier than the console would, and the work per ray is the scene's (downgraded; see above) | 9ad3577822ed8af2.compute.hlsl:2825-2841; a41f0b553a07e79d.compute.hlsl:3947-3963 and the 11 other loops; a96bb7e19625fc8d.compute.hlsl:8835-8856, 11382-11403; aeb93e0888250bd3.compute.hlsl:691-699, 1642-1650; afeea48bbb9913ad.compute.hlsl:674-683; a1b20bc47e3c9597.compute.hlsl:637-655 | 077-F5, 079-F13, 080-F2, 082-F5, 088-F2, 089-F3, 090-F12
- Ray-query template flags without `RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES` (9ad's near and continuation sites, a1b2's four sites, the probe gathers), though only triangle candidates are handled | 9ad3577822ed8af2.compute.hlsl:2822-2824, 3060-3062, 7572-7574, 7787-7800; a1b20bc47e3c9597.compute.hlsl:634-636, 794-815, 1219-1240, 1376-1397 | 077-F6, 078-F10, 079-F13
- Software f32→f16 round-to-nearest-even (about 20-40 integer ops) per alpha candidate, where only channel 1 is kept; also the LDS keys of a10179. `f16tof32(f32tof16(x.y))` would do, if its rounding is the console's | 9ad3577822ed8af2.compute.hlsl:217-242 (and its other 5 bodies); a1b20bc47e3c9597.compute.hlsl:178-200; a41f0b553a07e79d.compute.hlsl:244-265 (and 11 more); a96bb7e19625fc8d.compute.hlsl:235-256; afeea48bbb9913ad.compute.hlsl:737-759, 972-994; a10179ab7eda0dc3.compute.hlsl:204-223 | 077-F7, 079-F10, 079-F12, 080-F4, 086-F2, 090-F6
- Dead walk remnants: unused `WaveActiveBallot`/`WaveReadLaneAt` and 64-bit node-address math. The DXIL keeps the wave ops (a41f: 65 ballots and 48 lane reads, as in the HLSL); whether the driver drops them is unknown | 9ad3577822ed8af2.compute.hlsl:2767-2792, 3014-3029; a1b20bc47e3c9597.compute.hlsl:592-593, 678-700; a41f0b553a07e79d.compute.hlsl:17036-17070, 20622-20657; a96bb7e19625fc8d.compute.hlsl:8778-8811, 11309-11346; b1e1f8b58b12a8bb.compute.hlsl:8459-8537 | 077-F8, 079-F14, 083-F8, 088-F7, 092-F8
- Division by 9 through a 64-bit multiply-high (DXIL: 2-12 `mul i64 … 954437177` per program), and the console's unsigned-division sequence for a divisor that is only 1 or 2 | 9ad3577822ed8af2.compute.hlsl:2667-2668, 7418; a41f0b553a07e79d.compute.hlsl:1965-1970, 3768, 7370, 10354, 12150, 16930, 18688-18693, 21583; a96bb7e19625fc8d.compute.hlsl:962-993, 5186, 6966, 8679, 11205; b1e1f8b58b12a8bb.compute.hlsl:2659, 5202, 8220, 10735; a74a0746279f960d.compute.hlsl:202-235; aeb93e0888250bd3.compute.hlsl:214-253 | 077-F12, 078-F6, 080-F8, 081-F7, 082-F6, 083-F9, 084-F9, 085-F6, 086-F8, 087-F6, 088-F8, 091-F6, 092-F8
- A 5-bit material id mapped to a flag word through a ~30-deep nested if chain (sometimes wrapped in exec-mask predicates), where a 32-entry `static const uint` table would do | 9ad3577822ed8af2.compute.hlsl:1341-1576, 6076-6312; a41f0b553a07e79d.compute.hlsl:2313-2552, 5928-6167, 10676-10915, 14315-14551, 19046-19281, 22700-22936; a96bb7e19625fc8d.compute.hlsl:1231-1467, 3695-3984, 7233-7471, 9711-10004; b1e1f8b58b12a8bb.compute.hlsl:1221-1459, 3699-3992, 6787-7025, 9233-9526; b0f711280e298008.compute.hlsl:297-532 | 077-F9, 078-F7, 080-F9, 081-F8, 082-F8, 083-F10, 084-F8, 086-F7, 087-F8, 088-F9, 090-F10, 091-F8, 092-F4
- Quad swaps (patterns 177/78/27) done with `WaveReadLaneAt` on computed lanes rather than `QuadReadAcrossX/Y/Diagonal`. On NVIDIA both are a shuffle, plus a few ALU ops for the index | 9ad3577822ed8af2.compute.hlsl:3921-3988, 5710-5716, 8666-8693; a41f0b553a07e79d.compute.hlsl:13897-13901, 22279-22283, 26064-26092; a96bb7e19625fc8d.compute.hlsl:9361-9367, 11918-11941 | 077-F11, 078-F8, 082-F12, 084-F10, 088-F12
- The 2×2 depth block is read as four point loads, and the chosen texel is loaded again, where one `GatherRed` would do | 9ad3577822ed8af2.compute.hlsl:871-877; a41f0b553a07e79d.compute.hlsl:1726, 1746-1752, 1780 | 077-F10, 080-F7
- The same texels, constants or whole pixel decodes are fetched again after a trace, on sibling branches, or on the continuation path (downgraded 092-F2), and a10179's two gathers are made twice | 9ad3577822ed8af2.compute.hlsl:5820/8623, 849/7369/8654; a41f0b553a07e79d.compute.hlsl:12095/13143, 13919/13975, 20460/21526, 22301/22357/26404; a96bb7e19625fc8d.compute.hlsl:11911, 12254, 12261, 12332; b1e1f8b58b12a8bb.compute.hlsl:915/5877, 6479/8913/11405, 8166/8933/11452; a10179ab7eda0dc3.compute.hlsl:488-491/2620-2623 | 078-F9, 079-F2, 082-F3, 083-F11, 084-F5, 088-F6, 091-F10, 092-F2, 092-F6
- Dynamically indexed `static const` arrays (`_71`, `_75`) where only 2-8 entries are reachable | 9ad3577822ed8af2.compute.hlsl:5659-5673, 818-820; a41f0b553a07e79d.compute.hlsl:10166-10171; a96bb7e19625fc8d.compute.hlsl:664-666, 754-756 | 078-F11, 081-F9, 086-F9
- A wave-wide vote enters a trace block, and every lane in it traces (the per-lane guard is a constant `int(1u) > int(0u)`), including lanes whose own test failed. It is the console's scalar branch; whether those lanes' results are read is not established (downgraded 086-F3) | 9ad3577822ed8af2.compute.hlsl:7360, 7541-7556; a41f0b553a07e79d.compute.hlsl:13131-13415, 16861-17097; a96bb7e19625fc8d.compute.hlsl:2599, 2786-2825, 5101-5108, 5323-5338 | 078-F5, 082-F4, 083-F4, 086-F3, 087-F9
- The bounds-test chain `_395 ? false : (...)` and the exec-mask selects (`_223 ? x : (_24834 ? x : true)`) are re-evaluated in every condition where they are already known | a41f0b553a07e79d.compute.hlsl:10760-15794; a96bb7e19625fc8d.compute.hlsl:9448-12614 | 082-F7, 088-F11
- The post-hit normal fetch walks record → index buffer → 3 vertex normals through per-lane descriptors: the console's own work, on hit lanes only | a41f0b553a07e79d.compute.hlsl:12578-12925, 13543-13794, 22031-22163, 24790-24932, 25786-25917 | 082-F10, 084-F4
- Up to 3 sky lanes of a 2×2 block trace the identical ray (only in blocks on a sky silhouette; downgraded) | b1e1f8b58b12a8bb.compute.hlsl:694-713, 2788-2858 | 091-F2
- All 32 lanes store to one tile texel or one typed-buffer element (wave-uniform address) | a96bb7e19625fc8d.compute.hlsl:730, 6709-6711; aeb93e0888250bd3.compute.hlsl:3272; b1e1f8b58b12a8bb.compute.hlsl:652, 719, 11784-11786 | 086-F9, 087-F7, 089-F6, 091-F9, 092-F9
- Per-lane `InterlockedAdd(…, 1)` to a wave-uniform counter (`_400`/`_338` from `WaveReadLaneFirst`), where the same file aggregates another counter with `WaveActiveSum` (a74a 3771-3779) | a74a0746279f960d.compute.hlsl:3331-3340; aeb93e0888250bd3.compute.hlsl:4005-4013, 3778-3785 | 085-F4, 089-F5
- A 6-dword record is written as six typed `RWBuffer<float4>` stores (the interface requires the typed view) | aeb93e0888250bd3.compute.hlsl:3746-3751, 4546-4548 | 089-F7
- Group-shared arrays that are write-only or oversized and survive in the DXIL: `_66[512]` in a74a and aeb9 (2 KiB per 32-thread group, written, never read), and `_57[640]` in b0f7 (2.5 KiB, at most 128 dwords written, clamp at 682). 077-F13's `_77[512]` in 9ad is dropped by dxc (no `addrspace(3)` global in its DXIL) | a74a0746279f960d.compute.hlsl:150, 612, 1536, 3105-3106; aeb93e0888250bd3.compute.hlsl:146, 636, 1587, 3786; b0f711280e298008.compute.hlsl:111, 682 | 077-F13 (wrong), 085-F7, 089-F8, 090-F11
- b0f7's candidate loop commits every non-opaque candidate. OR-ing `RAY_FLAG_FORCE_OPAQUE` into the flags of lanes without 0x80 would give the same result with no round trip (at most one per ray, since accept-first) | b0f711280e298008.compute.hlsl:1588-1604, 1716, 2185, 2281 | 090-F4
- b0f7 rebuilds the per-tile light list in every 32-thread group by testing every light (the console's design); its t252 load sits inside the loop | b0f711280e298008.compute.hlsl:663-714 | 090-F9
- a10179 emulates the 64-lane console wave's reductions with group barriers, about 24 per copy | a10179ab7eda0dc3.compute.hlsl:365-421, 1992-2576 | 079-F5
- a10179 redoes pass-invariant work in every march pass: two emulated 64-bit divisions and a texture load | a10179ab7eda0dc3.compute.hlsl:2432-2450 | 079-F6
- a10179 writes the froxel slices from one lane, in a loop of up to 68 passes (the console's shape, `store_slices` 1971-1986) | a10179ab7eda0dc3.compute.hlsl:1971-1986, 2017, 2553, 2561, 2580 | 079-F9
- a10179 walks the lights per lane with `NonUniformResourceIndex` shadow, gobo and projection views (downgraded 079-F3: the trip count is at most the console's) | a10179ab7eda0dc3.compute.hlsl:2477-2499, 1326 | 079-F3
- The sort's scatter reads a whole float4 element to keep y, z, w, and its scan sums up to 63 LDS bins serially per thread, twice | a1bf269d5b19f025.compute.hlsl:151, 179-180, 202, 230-231 | 079-F17, 079-F18
- The driver compiles a 248,596-byte, one-function container (a41f) at pipeline creation: load time, and the reason `191ecaed66eea3b1` needed `-Od` on Blackwell (`shader_replace.rs:900-904`); not measured | a41f0b553a07e79d.compute.hlsl (whole) | 084-F2

## Shortcuts in this area

None. Every one of the 16 slice reports states that no comment in its lines (nor in the `.views` files) begins `shortcut:`.

## Measured-cost comments in this area

None. The only near matches, "t min as max(t min, 0): read from the walk's box test, not measured on a ray with t min < 0", are correctness notes, not costs: 9ad3577822ed8af2.compute.hlsl:76, a41f0b553a07e79d.compute.hlsl:82, a96bb7e19625fc8d.compute.hlsl:74, b1e1f8b58b12a8bb.compute.hlsl:74.

## Themes and unknowns

**Themes**

- **These are the console's programs, faithfully translated.** Most of the cost found is fidelity, not a slip:
  - `precise` on every op, the legacy-multiply and signed-zero emulation, and the console's caps;
  - scalar constant reads turned into per-lane raw-view chains;
  - the console's branch structure (two copies, vote-gated traces, a one-group sort).

  The hand-written files (a10179, a1bf) already state where they could not drop a console form (a10179 100-104; a1bf 64-79). The `From a translation` files (9ad, a41f, a96b, b1e1, a74a, aeb9) are decompiler output with "every name … a number of the decompile". The cheapest wins in them are mechanical edits, not changes of behaviour:
  - hoist the dispatch-uniform table slots and shifts (ranks 2 and 4);
  - load rows with `Load4`;
  - use hardware half conversion;
  - guard b0f7's dead traces (rank 6);
  - order a10179's setup after its early-outs (rank 7).
- **Opacity.** It decides how much of the RT work runs in shader code. The probe gathers force every triangle non-opaque (rank 1). The shadow traces send every alpha-tested candidate to a body (rank 2) on lanes without the per-lane `CULL_NON_OPAQUE`. Opaque geometry flags or opacity micromaps on the host structures (`crates/larp-gpu/src/rt.rs`, outside this area) would shrink both.
- **The same body and the same patterns are copied many times.** One alpha body exists in 6-12 copies per program, and the four RTShadowTrace variants (9ad, a41f, a96b, b1e1) share every pattern. A fix to one carries to the others and, by slice 083's list, to the sibling RTShadowTrace32 replacements in other areas.
- **Nothing here grows over a session.** No counter, list or allocation in these programs depends on play time. They cannot explain the frame rate falling into the high teens after a while, the choppiness, or the audio crackle. Their cost is a fixed GPU share per frame, whenever the title dispatches them.

**Unknowns, and what would settle them**

- **How often each program is dispatched per frame, and over how many groups.** No Rust names nine of the eleven hashes. Which RTShadowTrace variant the title uses at the user's settings is also unknown (OneOver4RPP, OneOver2RPP_TiledFarOnly, OneOver2RPPFarOnly or TemporalHQFarOnly). A GPU capture (PIX or Nsight) of one frame, with each dispatch's duration and group count, settles this and turns every estimate above into a measured figure.
- **Non-opaque candidates per ray on lanes without `CULL_NON_OPAQUE`** (rank 2), and **triangle candidates per probe ray** (rank 1). Counting `Proceed` passes per ray in a capture build settles both. The layer's diagnostics counters do not cover replacements without `positions`.
- **Register count and residency** of a41f, a96b, b1e1, 9ad and a10179 (rank 9), and whether NVIDIA's compiler hoists the loop-invariant loads past `Proceed` (rank 2) or deletes the dead wave ops. The SASS in Nsight settles all three; the DXIL cannot.
- **The scene shares:** mixed waves at silhouettes and depth edges (rank 5); lanes with a zero march factor (rank 6); non-water threads (rank 7); the sort's list count n (rank 8). Each needs a capture or a counter.
- **The internal render resolution under DLSS** (the "at 4K" lane counts in the slice reports are upper bounds).
