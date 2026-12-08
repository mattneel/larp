# Performance audit of the code

Audit of the tree at commit `5e93cb0`. It lists what the code does that costs frame time, stalls a thread,
or grows over a session, with the lines, the basis of each cost figure, and a direction for a fix.

## 1. Coverage

Scope: every code file tracked in the repository, 943,508 lines.

| part | lines |
|---|---:|
| Rust (`crates/`, `apps/`, tests, build scripts) | 286,391 |
| `shaders/replace/` (HLSL and their sidecars) | 634,117 |
| vendored D3D12 Memory Allocator and its shim (C++) | 14,657 |
| build and configuration files | 4,120 |
| `tools/` | 3,805 |

How it was read. The scope does not fit one reader, so it was split:

1. 250 slices, each read line by line by its own reader agent, each writing a findings report
   (2,530 findings: 103 rated high, 664 medium, 1,763 low).
2. Each reader's own read calls were checked against its slice: 943,488 lines are covered by a read range.
   The other 20 lines (three sidecar files of `shaders/replace/`) I read myself.
3. 18 reviewer agents, one per area, re-read every slice report and re-read the cited code for every high
   and medium finding, then confirmed, shrank or rejected it. Their 18 reports are in
   `docs/performance-audit/areas/` and hold every finding that survived, the lows included.

What I read myself:

- In full: the ranked tables, switch-only tables, rejected tables and themes of all 18 area reports; all
  low-finding lists; the detail sections of `gpu-submission`, `gpu-draws-descriptors`,
  `gpu-memory-copies-textures`, `gpu-pipelines-rt-upscalers-misc` and `hle`.
- In part: the detail sections of the other 13 area reports (fix directions only).
- The code at every range marked ✔ below (about 2,900 lines in 31 files), to check the finding against it.
- Not read by me: the 250 slice reports, and the code outside the ✔ ranges. A range without ✔ rests on the
  slice reader and the area reviewer, who both read it.

Not read by anyone: `docs/`, `locales/`, `.github/`, `LICENSE`, `README.md`, `CONTRIBUTING.md`, `AGENTS.md`,
`Cargo.lock`, dotfiles (41 files, 9,379 lines, none of it code), the binary
`crates/larp-formats/src/bcpack-tables.bin`, and `target/`.

Basis of each cost figure, marked in the text:

- **[code]** what the lines do. Read, not inferred.
- **[comment]** a figure the authors wrote in a code comment from one of their own runs. Several come from
  frames of 375-800 ms or from Wine, and section 2 shows that some no longer hold.
- **[arith]** arithmetic from counts the code or a comment states.
- **[log]** a line in the logs already on this machine's disk. No run was made for this audit.
- **[inference]** not shown by code or log.

A code audit cannot say how often a line runs per frame unless the code says so. Where a size depends on
that, the entry says "size unknown", and section 9 names the counter that already holds the answer.

## 2. What the logs already on disk say

These are the program's own lines in `logs\play.log` (7 Dec, package build `543866d`, 4K, about three and
a half minutes in the world) and in `logs\card-times-head.*` (build `5e93cb0`, 4K, 74 minutes, standing in
one place once in the world). They bound several findings and contradict some comment figures.

Configuration the code reports:

| line | value |
|---|---|
| host wave lanes | min 32, max 32 |
| recording threads | 8, "async compute off" |
| thread placement | title threads and the layer's frame threads bound to processors 0-15 (of 32) |
| pipelines | draws and dispatches wait for every pipeline being made, "however long": on |
| graphics pipelines kept resident from earlier runs | 4,660 |
| DLSS | preset M |
| NVIDIA shader heap | driver default, 512 MiB |
| card memory | 9.2 GB in use of a 23.4 GB budget |

In play (`play.log`, 23:47:50 to 23:51:00):

| figure | value |
|---|---|
| frame | 26-35 ms (28-38 fps) |
| the card | 94-100 % busy |
| submit thread "preparing" a frame | 3.0-7.8 ms |
| of that, title-memory copies | 0.0-0.1 ms, 0.2-0.3 MB |
| copying back what shaders wrote | 0.0 ms, 0.0 MB |
| waiting for the card inside submissions | 0.0-2.2 ms |
| Reflex sleep before each game tick | 10-21 ms on average |
| time between presents, 99th percentile | 30-40 ms; 46-59 ms in the five reports from 23:50:15 to 23:50:35 |

Card time by kind of work (`card-times-head.tsv`, last 300 reports, ms a frame):

| kind | ms |
|---|---:|
| compute dispatches, about 1,900 a frame | 17.2 |
| mesh draws with a pixel program | 5.1 |
| the layer's own passes (DLSS 2.8, structure builds 0.6, depth twins 0.3) | 4.2 |
| vertex draws | 3.9 |
| between lists (about 1.0 of it is this table's own read-backs) | 1.9 |
| mesh draws without a pixel program | 0.7 |
| host compute queue | 0.00 |

Inside the 17.2 ms of dispatches:

| | ms |
|---|---:|
| translated programs | 15.6 |
| programs with a replacement in `shaders/replace/` (25 of the 86 were dispatched) | 1.6 |
| of those, `6d7fe7745ab9c6d8` alone, 3 dispatches a frame | 1.34 |
| the 34 programs of 0.1 ms or more | 7.6 |
| the 177 programs of 0.02 ms or more | 14.0 |

What follows from these lines:

- In those sessions the card is the limit and the title's CPU side waits for it (the Reflex sleep).
  Section 4 (card time) is what sets the frame rate there. Sections 5 and 6 set hitches, and the frame rate
  once the card is no longer the limit.
- All of the card's work runs on the graphics queue. The second host queue runs nothing. With the title's
  async compute on it runs 2.4-2.7 ms a frame, and the frame is no shorter (G1, measured since).
- Card time is spread over hundreds of small translated dispatches, so what every dispatch and every
  translated instruction pays (G2, G3, G6) counts for more than any one program.

Comment figures the logs contradict, and findings that did not apply in any logged session:

| finding | the comment says | the logs say |
|---|---|---|
| C5 title buffer copies replayed | 14,042 copies, 6.8 MB, "19 ms" a frame | 0.0-0.1 ms, 0.3 MB |
| C6 snapshot and compare | 375 MB, 51 + 35 ms a frame | 0.0 ms, 0.0 MB copied back |
| windows of title memory (4 MiB each) | 803 windows, 3.3 GB | 0 alive |
| numbered copies, up to 1,023 | about 50 named a frame | 0 alive |
| D2 placed-view textures kept for the run | grows | 12, unchanged over 74 minutes standing and 3.5 minutes of play |
| the title told the whole process's commit as its use | "27 GB against a limit of 13.5 GB" | the title never asked, in any of four logs |
| most of G5 (replaced programs) | | 1.6 ms a frame in all in the logged scene; `ffd9788ba9fec033` and five of the six programs of G4 not dispatched there |

No log on disk covers a long session in motion, so nothing here confirms or rules out any entry of
section 7 as the slowdown after playtime.

## 3. First to fix

Ordered by the evidence that the cost is real on this machine, then by size. G1 stood first here. Measured
since (section 4, G1), it is not a cost on this machine and is off this list.

| # | finding | why first |
|---|---|---|
| 1 | G2, G3 wave-64 programs run as two wave-32 halves with group barriers; exactness emulated per instruction | [log] translated dispatches are 15.6 of 32 ms; [code] the barrier form is the default and the cheaper forms are hash-listed |
| 2 | G6 barriers that drain the card around copies and constants | [log] about 1,900 dispatches a frame; each drain is paid per site |
| 3 | G8 DLSS preset M | [log] 2.8 ms a frame, the largest single entry |
| 4 | G4 diagnostics counters in release ray-tracing programs | pure waste inside the heaviest program (1.34 ms); a small edit |
| 5 | S1 a draw waits on its thread for a pipeline to be made | [log] on; no limit on the wait |
| 6 | S2, S3 settles and held submissions under process-wide locks | every waiter queues behind one lock |
| 7 | S4-S7 streaming work on the frame's threads | this is what the code does more of when the camera moves (section 8) |
| 8 | C1-C3 a lock and a copy per draw record, per descriptor write, per table entry | [log] the title's `ExecuteCommandLists` calls take 5-7 ms a frame inside the layer |
| 9 | C10 title, recording and frame threads hard-bound to half the processors | [log] bound to 0-15 |
| 10 | section 7: structures that only grow; audio decode on one thread | candidates for the slowdown after playtime; none shown by a log |

## 4. Card time

### G1. The title's async compute is switched off, and its compute queues share one direct queue

Measured after the audit. No gain is available here, and nothing was changed.

- **Where.** `apps/larp/src/subrender.rs:828` ✔ patches "async compute's switch" to 0 whenever the added
  recording threads are placed (8 by default; line 692 ✔ logs "async compute off").
  `crates/larp-gpu/src/queues.rs:75-88` ✔ makes the host's second queue `D3D12_COMMAND_LIST_TYPE_DIRECT`
  and puts all four title compute queues on it. `host.rs:10445-10458` ✔: every send of the layer's own to
  the graphics queue is ordered behind the newest compute flight, whether or not that flight names what
  the send writes.
- **Why the two exclude each other** (decompiled from the title, build `b99f876b`). With the switch on,
  `frame_run_render_phases` (image `+0x43c38a0`) makes each recording thread a second context, for
  compute (`+0x1c2b790`). Every context of either kind takes one of 12 track indices when it is
  constructed (`+0x5eb21b0`, from a mask set to `0xFFF` at `+0x247116e`). The index is the context's
  block in every texture's state record, which is allocated as 12 blocks (`+0x48d790`), and its element
  of the title's tables by context: 461 instructions in 128 functions read it (`ctx+0x12190`). The render
  thread's context and five threads' two each take 11. A sixth thread's two do not fit.
- **Measured.** Build `5e93cb0` with `LARP_CARD_TIMES`, in the world, standing where the save loads, the
  first three minutes of each run, ms a frame (medians of the 5 s reports). The third run is a throwaway
  build that leaves out every wait between the two queues the layer adds of its own.

  | | 8 threads, async off (the default) | 5 threads, async on (the title as built) | 5 threads, async on, the layer's waits left out |
  |---|---:|---:|---:|
  | frame | 31.3 | 29.4 | 32.4 |
  | graphics queue, work | 30.19 | 25.30 | 28.07 |
  | compute queue, work | 0.00 | 2.39 | 2.55 |
  | graphics queue idle between lists | 1.62 | 4.50 | 4.92 |
  | of that, the next submission not yet sent | 0.37 | 1.55 | 2.14 |
  | frame minus all card work | 1.1 | 1.7 | 1.8 |

  The scene's own work differs from run to run (mesh draws 4.6-6.6 ms), so the last row is the one to
  compare. In play with the title as built (diagnostics build, the layer's counters, per frame): 13
  compute submissions; 9.0 waits put on the compute queue for the graphics queue, 5.8 of them the title's
  own value waits, 0.8 the layer's sends, 2.3 a texture both touch; 3.6 waits put on the graphics queue
  for compute flights, 2.6 the title's own, 1.0 the layer's sends.
- **What follows.**
  - The title sends 2.4-2.7 ms of its dispatches a frame to async compute, not the 17 ms this entry implied.
  - With it on, the graphics queue stands idle about 3 ms a frame longer: the five threads hand over the
    next submission later (+1.2 to 1.8 ms), and the title's own waits hold the graphics queue for compute
    results.
  - The default, 8 threads with async compute off, is 0.6 ms a frame ahead of the title as built.
  - The layer's own waits between the queues are not what prevents overlap: leaving them out changes
    nothing.
- **Not done.** 8 threads with async compute on needs 17 track indices where the title has 12: every table
  the 461 instructions index moved, and every texture's state record grown. The bound of what that could
  gain is the compute queue's 2.4-2.7 ms less the title's own waits, under 2 ms a frame.

### G2. Console wave-64 compute programs run as two host waves of 32 with group barriers

- **Where.** `crates/larp-shader/src/emit/lower.rs:7402-7422` ✔: a group barrier before every LDS access
  of a split program. `lower.rs:5485-5522` ✔: a value that crosses the two halves goes through LDS with
  two group barriers; a guarded first-lane read takes four (`11161-11191`). `lower.rs:7459`: every program
  barrier of a storing program also carries a device-scope UAV fence. `emit/mod.rs:563-573` keeps the
  barrier form first; the forms without barriers (lane pairs, local waves, own barriers, made values) are
  enabled per program hash (`emit/by_hash.rs:187-325`; `emit/made.rs:8-19` lists 7 programs).
- **Cost.** [code] Per LDS access and per cross-half value, per loop iteration, for the whole group.
  [log] The host runs waves of 32, so every such program takes this path. How many programs and accesses:
  size unknown (`lds_counts`, `lower.rs:7409`, counts them at translation).
- **Fix.** Place a barrier only between a write and a later access that can cross halves. Batch a block's
  exchanges behind one barrier pair. Try the lane-pair and made-value forms for every program and fall
  back where they refuse, instead of listing hashes. A group-scope fence in place of the device-scope one.

### G3. Console arithmetic and memory semantics emulated instruction by instruction

Each is a multiplier on every program that uses the instruction. None depends on whether the program can
observe the difference. Counts per frame are not in the code.

| what | where | per use |
|---|---|---|
| every f16 result computed in f32, then rounded to f16 in integers | `lower.rs:5067-5147` ✔, `11594-11609`, `11925-11937` | about 40 integer ops; a packed f16 FMA is 80-90 host instructions for 1 |
| float min/max with a signed-zero fix-up; `v_med3` | `lower.rs:5031-5045`, `5198-5211` | +6 ops; about 14 for med3 |
| precise f32 division step by step | `lower.rs:10519-10667` | about 110 ops for one divide |
| typed vertex fetch converted in ALU | `lower.rs:8799-9082` | about 24 ops per 8-bit channel, per vertex per attribute |
| title memory by address: directory load, remainder, fault store, non-uniform handle | `lower.rs:4397-4539`, `4744-4788` | two dependent round trips where the console has one; 4 lookups for a 16-dword load |
| BVH node test in software (programs with no replacement) | `emit/intersect.rs:146-540`; a second lookup per 32-bit box node at `223-241` | 6-7 loads and 100-150 ops per node per lane |
| sampler chosen by a wave-uniform branch: one sample per candidate | `lower.rs:13527-13535`; 40 programs in `by_hash/chosen_samplers.rs` | one extra sample per site |
| byte and 16-bit buffer stores as two or four global atomics | `lower.rs:14030-14057` | per store |
| register moves indexed by M0 as a select tree over every register to the file's end | `emit/lower/perm.rs:184-208` | about 157 ops where 36 would do (CS_PrescalarizeLightLoop) |
| mesh programs declare their maximum output counts and cull one by one | `lower.rs:6326-6393` | per mesh group |
| stripped forms: a host wave with no lane walks the skipped region; a loop can run to the 4,096 limit | `ir.rs:706-741`, `lower.rs:14842-14845`, `emit/by_hash.rs:408-426` | per empty wave; 51 programs carry the repair, the rest do not |

- **Fix.** Keep f16 chains in f32 and narrow only where the bits are observed, or emit native 16-bit
  arithmetic. Plain min/max where the sign of zero cannot be observed. Recognise the division idiom and
  emit one divide. Typed views where the host converts exactly enough. One directory lookup per scalar
  load. Make the "gone" repair the default for every stripped form.

### G4. Diagnostics counters compiled into six release ray-tracing programs

- **Where.** `rt_count` in `shaders/replace/08e50a381bf0a55d`, `0fa0a1fcb90a8d21`, `381ef16494cc782d`,
  `41d9434155880e8a`, `6d7fe7745ab9c6d8`, `8e5d070d8d4793ea` (`.compute.hlsl`), up to 14 call sites each:
  a wave count and an `InterlockedAdd` per wave. The buffer is `host.shared_buffer` (`rt.rs:245-249` ✔), a
  custom heap in pool L0, which is system memory (`host.rs:17617-17626` ✔). It is bound at every dispatch
  (`draw.rs:3592-3597`). Only `#[cfg(feature = "diagnostics")]` code reads it (`rt.rs:171-172` ✔).
- **Cost.** [code] Same-address atomics on system memory from every wave, for counts nothing reads.
  [log] Bounded above by the whole of `6d7fe7745ab9c6d8`, 1.34 ms a frame. The other five were not
  dispatched in the logged scene. The atomics' share is unknown.
- **Fix.** Compile the counters out of release containers, or bind a buffer in the card's memory.

### G5. Replaced programs (`shaders/replace/`)

[log] 1.6 ms a frame in all in the logged scene, 1.34 of it one program. The rows below cost where the
title dispatches the program; dispatch counts and candidates per ray are scene data. The files are the
translation turned into HLSL and kept bit-exact, so the same costs recur in all of them.

| what | where | basis |
|---|---|---|
| a waterfall loop whose continue flag is always true runs 4,096 passes, then the lane loses its output | `ffd9788ba9fec033.compute.hlsl:15587-15654` ✔ | [code] about 20,000 dependent loads for each wave that holds such a lane; also wrong output. Not dispatched in the logged scene |
| `RAY_FLAG_FORCE_NON_OPAQUE`: every triangle a ray crosses returns to shader code | `a74a0746279f960d`, `aeb93e0888250bd3` (all sites), `b58eb3ca6ee46427` (8 sites), `3592426e3e9142d8`, `306e8053bb5c7b83`, `36f04a4ed0ad1d9b`, and the facing sites of 14 more | [code] the console walk forces it too. Face-only sites (keep the nearest back face) could be two opaque face-culled queries resolved in hardware |
| the alpha-test body of each non-opaque candidate reloads dispatch-invariant table and shift words, reads a 32-byte transform as 8 single dwords, rounds to half in about 25 integer ops | every RTShadowTrace variant, the V-buffer programs, `trace_shadow_rays.hlsli:119-557` | [code] the DXIL keeps the loads inside the loop (`rayQuery_Proceed` is not read-only, so dxc cannot hoist them) |
| the same ray traced at two sites on branches chosen per lane: a mixed wave traverses twice | `0f9382de73901605` sites 2/3, `22f3f0f74693bff9`, `221925bf9ed4e06e`, `3adb6fc86da11a5b`, `ca91c1392fd098a4`, `d5f6125b52723fc9`, `f76abe011ea678b3`, `f22a76fcb967ee59` | [code] |
| rays traced where the result is multiplied by an exact 0 | `b0f711280e298008.compute.hlsl:1380-1932` | [code] one or two traversals per such lane |
| `precise` on nearly every float op; the legacy multiply as two compares and a select | all translated files (5,000-6,000 `precise` lines in the largest) | [arith] 0.1-0.4 ms per group of nine programs if they are ALU-bound |
| every constant read as table slot, shift, then single dword, again in each pixel block and after each trace | all translated files; the `ffd9` DXIL keeps 479 of 651 table loads | [code] |
| group barriers standing in for a 64-lane wave: 10 per distinct bin in the bin-count waterfalls, one per march pass | `ca91c1392fd098a4:5158-5237`, `d5f6125b52723fc9:5157-5236`, `f76abe011ea678b3:3332-3411`, `0f9382de73901605:3333-3412`, `136986812880cead:384-507` | [code] |
| per-thread set-up before the tests that send most threads away | `a10179ab7eda0dc3:2610-2640`, `926c46bab3b86bd6:2307-2319`, `6871d6e4b3ac9a10:2623-2643` | [code] about 20 fetches a thread |
| all the work of a 32-group sort done in group 0 | `a1bf269d5b19f025.compute.hlsl:103-235` | [code] serial on one SM |
| every thread repeats its group's 64-slot reduction three times | `1f1fbd86759b3da2.compute.hlsl:301-375` | [arith] about 0.13 ms at 1920x1088 |
| the `heap` line of a `.views` sidecar: every dispatch walks the heap-structure registry on the recording thread | `002e93a6cc2aa355.compute.views:8` ✔ and four more; `rt.rs:1866-1934` | [code] three lock takes and four allocations per dispatch |

- **Fix.** Most of it is mechanical and reaches every file at once if done where the files are made:
  hoist the invariant table and shift loads out of candidate loops, `Load4` for rows, the hardware half
  conversion, drop `precise` where the result is not compared for equality. Fix the `ffd9` loop. Give
  face-only sites two opaque queries.

### G6. Barriers that drain the card

| what | where |
|---|---|
| each copy of constants on the card: two transitions and a null-resource UAV barrier, per bind | `host.rs:12647-12699` ✔ |
| each title copy done on the card: an ALL→ALL global barrier before and one after, copies not grouped | `barriers.rs:936-948` ✔, `list.rs:1222, 1246` |
| the title's wait for earlier work (0x420): ALL / COMMON to ALL / COMMON, its flags dropped | `barriers.rs:1102-1109` ✔, `list.rs:2042-2055` |
| each legacy transition entry its own ALL→ALL texture barrier call | `barriers.rs:1086-1098` ✔ |
| a prelude list with a global UAV barrier per list with card fills; each split dispatch a clamp dispatch, a global barrier and two pipeline switches | `barriers.rs:938-941`, `draw.rs:6958-7063` |
| ray-tracing builds: unconditional and back-to-back global UAV barriers | `rt.rs:3475, 3521-3524, 3571` |

- **Cost.** [code] Each drains every stage before it and holds every stage after it. Counts per frame are
  not in the code, and no log line counts them: what a barrier costs the work around it is inside that
  work's stretch of card time.
- **Fix.** One barrier pair around a run of copies. Batch a list's constant copies into its prelude.
  Decode the 0x420 flags into stage-scoped sync. One group per `ResourceBarrier` call.

### G7. The layer's own passes

| what | where | basis |
|---|---|---|
| depth textures with unordered access copied whole to a colour twin and back at each UAV transition, plus a plane pass | `host.rs:12245-12326` ✔, `barriers.rs:771-783, 1053-1071` | [log] 0.34 ms a frame, 12 stretches |
| every bottom-level build or update copies its triangles into a positions pool, one dispatch per geometry | `rt.rs:3309-3330, 3454-3457` | [log] builds 0.59 ms and position copies 0.07 ms a frame |
| the bottom-level table uploaded whole at every top-level build; a fresh GPU buffer per build call | `rt.rs:1058-1103, 3123-3137` | [code] |
| the present copies the picture into the back buffer in a submission of its own | `host.rs:17016-17094` | [log] 0.09 ms a frame |
| card-copy compare and fetch shaders move one dword per load and reduce serially in thread 0 | `host.rs:4459-4492, 4618-4656` | [code] |

### G8. DLSS preset M requested for every mode

- **Where.** `dlss.rs:351-352` ✔, `895-907` ("Unset or blank is M"). [log] "preset M".
- **Cost.** [log] 2.8 ms a frame at 4K output. What another preset would take is not in the code.
- **Fix.** Choose the preset per mode by its card time (`LARP_DLSS_PRESET` already selects one).

### G9. Smaller, per draw

- Quad-mask pixel variants drop early depth and start with a kill (`lower.rs:2730-2749`, `draw.rs:2609-2638`).
- Rectangle lists go through a geometry stage emitting 6 vertices (`emit/rect.rs:36-94`).
- Root signatures declare every range volatile, deny no stage, and turn root UAVs into one-view tables
  (`pipeline/host.rs:765-811, 1380-1396`).

### G10. Driver work the layer leaves alone

- `host.rs:3111-3116` ✔: the driver's background shader recompilation is never controlled. [comment]
  "while those threads ran, the same shot took 1,000-1,200 ms a frame, and 830-950 ms from the moment they
  stopped". Fix: `ID3D12Device6::SetBackgroundProcessingMode`, held during play.
- [log] The NVIDIA shader heap is at the driver's default of 512 MiB; `larp.exe nv-profile --mb 2048`
  raises it and needs an administrator shell.

## 5. Stalls and hitches

### S1. A draw or dispatch whose pipeline is not resident blocks its thread until the pipeline is made

- **Where.** `pipeline/make.rs:643-679` ✔ (`ready`), `768-779` ✔ (`waits_for_all`, on where the title's
  watchdog is fed), `857-904` ✔ (`wait_for`: the title's thread makes it itself, or waits with no limit).
  `make.rs:180-206, 284-295` ✔: a graphics pipeline warmed from its blob is released again unless a draw
  asked for it in an earlier run.
- **Cost.** [log] On, with 4,660 kept. [comment] "a tenth of a second mostly" for a blob load; compiles up
  to 2.7 s (graphics) and 14 s (compute); "1,050 first uses in 19 minutes of driving, 809 made by title
  threads". Each first use of a pipeline in a new place is a hitch of that length.
- **Fix.** Never make or wait on the title's thread for a draw that does not last: draw with a fallback for
  a frame while a worker makes it. Keep warmed pipelines resident inside a memory budget.

### S2. Settles: waits for the card under the process-wide submission lock

- **Where.** `host.rs:10853-10920` ✔ (`submit` takes `Host::submitted`, then `settle` or `relay_wait`),
  `7083-7105` ✔ (`settle_now`), `7203-7229` ✔ (`relay_wait`), `fence.rs:114-126`. A `CopyMemoryToMemoryX`
  is recorded as a closure (`list.rs:1855-1872` ✔), a `Step::Run`, which makes its whole submission settle
  every flight (`host.rs:6928` ✔). `shadow.rs:2693-2761` asks for a settle whenever memory is not watched
  or more than 512 runs differ.
- **Cost.** [code] The submitting thread waits for everything the card still has, and every other thread
  that needs the lock waits behind it. [log] 0.0-2.2 ms a frame of waiting for the card. The rate of each
  cause is unknown.
- **Fix.** Wait only for the flights that write what is read. Record the memory copy as a plain copy step.
  Release the submission lock while waiting where ordering allows.

### S3. Held submissions released on the calling title thread under two locks

- **Where.** `queue.rs:120-135` ✔ (`RELEASING`, held "for the whole pass, waits for the card included"),
  `385-568` (✔ to 470).
- **Fix.** Take the parts off the queue under the lock, drop both locks, then submit.

### S4. Texture uploads read and detiled on the submitting thread

- **Where.** `texevents.rs:3645-3667` ✔: `take` reads every upload the one texture thread has not reached.
  `855-984`: one `larp-textures` thread. `resource.rs:1673-1702`: a texture's host copy is created on the
  thread that first makes a view of it ([comment] 0.31 ms each). `resource.rs:3551-3554`: a title `Unmap`
  detiles the whole texture on the title's thread.
- **Cost.** [code] Whatever is unread at a submission is detiled on the thread the frame waits on.
  [arith] 22 MB of BC7 is 5-10 ms. Bytes per drain are counted only in diagnostics builds.
- **Fix.** Let a submission go with the uploads already read. Add detile workers. Create host copies ahead
  on a worker.

### S5. Each change of a physical-page mapping is 3-7 system calls under one table lock

- **Where.** `crates/larp-hle/src/modules/xmem.rs:1106-1192` ✔, `1377-1407`, `1682-1747`. The table is held
  while waiting for readers in place (`1135-1149` ✔; the comment lists the fix). `1432-1445, 1711-1718`
  with `watch.rs:1703-1801`: a re-map of unchanged pages drops their guard and clean state, so unchanged
  bytes are copied again.
- **Cost.** [comment] "650-1,100 times a frame" while streaming, from runs of 486-801 ms frames.
  `UnmapViewOfFile2` invalidates the TLB on every core. The rate at this machine's frame time is unknown.
- **Fix.** Do not cut and join views for single-page changes on Windows. Wait for readers before taking
  the table. Keep guard state across a re-map of the same section offset.

### S6. Placing a texture searches every fragmented heap under the pool's write lock

- **Where.** `crates/larp-gpu/d3d12ma/D3D12MemAlloc.cpp:4859-4997`, `shim.cpp:126-131` (the retry repeats
  the search). `D3D12MemAlloc.cpp:8666-8680, 8984-8989, 9086-9104`: a 64 MiB `CreateHeap1` on the placing
  thread under the same lock.
- **Cost.** [code] Grows with fragmentation, so with play time. Size unknown.
- **Fix.** Stop after the best-fit bucket when the bitmap shows no larger block. Skip heaps whose largest
  free block is too small. Make a spare heap ahead on a layer thread.

### S7. Other work on the frame's threads

| what | where | basis |
|---|---|---|
| the change log holds 4,096 entries; an overflow is a pass over all 83,000 slots | `draw.rs:3873` ✔, `descriptor/stage.rs:146-148` | [comment] "0.1 s at best" |
| the sweep runs on the submitting thread under the submission lock, once a second | `host.rs:1205-1228` ✔, `10824-10844` ✔ | [code] |
| the once-a-minute memory line walks the working set on the presenting thread | `host.rs:2290-2320` ✔, `shadow.rs:1698` | [comment] "several ms at 30 GB and more" |
| DLSS feature made on the title's render thread at a frame reset | `dlss.rs:1699-1710` | [code] |
| committed resources zero-filled on the creating thread | `resource.rs:1113` | [arith] 5-10 ms for a 4K RGBA16F target |
| a mip level read back for a CPU reader waits for the whole graphics queue, once per level | `host.rs:9557-9563`, `mips.rs:2376-2447` | [code] |
| save calls named "async" do all disk work, with a flush per blob, on the calling thread | `xgamesave.rs:248-293, 459-528, 1004-1028` | [code] |
| a title `ReadFile` holds a reading-in-place span across the whole disk read; a remap waits for it holding the table | `files.rs:545-605`, `watch.rs:1610-1690` | [code] |
| DirectStorage files opened synchronous and buffered: reads of one file queue one at a time | `dstorage.rs:137-145, 1329` | [code] |
| a zeroed buffer allocated per DirectStorage request, plain reads copied twice | `dstorage.rs:1121-1127, 1199, 1303` | [code] |

## 6. CPU per frame on the title's, recording and submitting threads

[log] In play the Reflex sleep before each game tick is 10-21 ms, so none of this set the frame rate there.
The submit thread's preparing took 3-8 ms a frame (`play.log`) and the title's `ExecuteCommandLists` calls
5-7 ms a frame inside the layer (`card-times-head`). Work on the recording threads is in no log line.

### C1. Each 92-byte draw record is announced with its own locked call and its own copy

- **Where.** `apps/larp/src/heap_events.rs:1208-1226` ✔ (`drawpacket_built`), `1073-1113`, `1425-1486`.
  `crates/larp-gpu/src/heapfeed.rs:637-711` ✔ (`written`: the process-wide `FEED` lock, a clock read, a
  copy inside it). `heapfeed.rs:344-383` ✔: copies merge only when contiguous in both source and
  destination, and records are padded to 96 bytes (`staging.rs:113`), so they do not.
- **Cost.** [comment] about 12,000 copy regions a frame. [arith] 1.1-2.3 ms of title CPU, serialised.
- **Fix.** Gather a thread's announcements and flush them sorted under one lock. Cut at the real length.

### C2. Every descriptor the title writes runs the host making path on the writing thread

- **Where.** `descriptor.rs:1145-1149` ✔ (`record` → `mirror`), `1664-1720` ✔ (`placed_record` always
  remakes the slot; `copy_simple` mirrors slot by slot), `descriptor/host.rs:1689-1983` (a stripe lock held
  across driver calls).
- **Cost.** [arith] 14,000 constant views and tens of thousands of placed views a frame: about 9 ms summed
  over the recording threads.
- **Fix.** Mark a buffer view's slot dirty and make it at the draw that reads it. Remake a placed view only
  when its backing resource changed.

### C3. Table lists make views for entries the stage does not read

- **Where.** `draw.rs:5652-5732` ✔, `6257-6266` ✔. One global `MOVED` count makes every standing list walk
  its entries again (`draw.rs:5750-5796`); list-wide counts make every entry owed again (`1402-1419`).
- **Cost.** [arith] 7-20 ms summed over the recording threads.
- **Fix.** Fill only the entries the stage reads. Per-entry generations.

### C4. The heap buffer-view pass refreshes every unwatched host copy whole, every frame

- **Where.** `draw.rs:3826-3868` ✔ (once a frame, on the first list that binds t255), `4056-4081` ✔.
- **Cost.** [comment] "The pass costs some 30 ms a frame this way". Not in any info-level log line
  (`HEAP_BUFFER_MICROS` is printed at debug level).
- **Fix.** Write-watch those buffers, or track title writes into them, and copy only changed pages.

### C5. Title buffer copies replayed through the kernel, one call per copy

- **Where.** `host.rs:12609-12623` ✔ (`defer_copy`), `13424-13460` ✔, `14139-14159` ✔ (`ReadProcessMemory`
  per copy, with five range lookups ahead of it).
- **Cost.** [comment] 14,042 copies and "19 ms" a frame. [log] 0.0-0.1 ms and 0.3 MB a frame in play: at
  the comment's size it does not occur on this machine in those sessions.

### C6. Ranges shaders may write: snapshot before, byte compare after, one kernel write per changed run

- **Where.** `shadow.rs:1006-1018` ✔ (`take_snapshots`), `1081-1142` ✔, `2313-2405` ✔ (`writing`, two locks
  per declaration), `661-694` ✔ (`store_runs`: one `NtWriteVirtualMemory` per run inside one hold of the
  guards' lock), `host.rs:14190-14235` ✔.
- **Cost.** [comment] 375 MB and 51 + 35 ms a frame. [log] copying back 0.0 ms and 0.0 MB in play.

### C7. Guarded view memory: a fault and two protection changes per rewritten 64 KiB block

- **Where.** `watch.rs:792-878` ✔ (`guard`), `952-985` ✔ (`protect`), `1814-1853` ✔ (the fault handler
  takes the one `GUARDS` mutex). `shadow.rs:3046-3084` ✔: any title write copies the whole 64 KiB page.
- **Cost.** [comment] 2,000-2,900 protection changes a frame, "most of the 68 ms a frame of 'guards'"
  (from older runs). Not in any log line here.
- **Fix.** Treat blocks the title rewrites every frame as always dirty on Windows too (`hot` is on only
  under Wine). Make the protection calls after letting `GUARDS` go. Copy 4 KiB runs.

### C8. Every in-place read of title view memory takes three or four process-wide locks

- **Where.** `safecopy.rs:330-361` ✔; `watch.rs:1036-1053`: when `GUARDS` is momentarily held the read
  falls to `ReadProcessMemory`.
- **Cost.** [comment] 19,592 reads a frame. [arith] 1.2-3 ms summed.
- **Fix.** Per-thread read spans; answer from per-block atomics.

### C9. Locks and strings per recording call

- An uncontended mutex per recording call on the list's own state (`list.rs:170-179` ✔,
  `host.rs:12068-12116`): [arith] 1-3 ms a frame summed.
- A `Mutex<BTreeSet<String>>` probe, and a `String` per (list, pipeline) per frame
  (`host.rs:12597-12603` ✔), read only when a submission is reported slow.
- Placed-view resolution takes up to four global mutexes per use; its per-thread cache is off by default
  (`resource.rs:3046-3055, 3302-3313, 3394-3398`).
- Root views without the engine's size are treated as 64 KiB (`draw.rs:1973-2001`).

### C10. Title, recording and frame threads hard-bound to half the processors

- **Where.** `crates/larp-hle/src/modules/placement.rs:207-229` ✔ (`better`: the cores under the largest
  third-level cache), `276-401` (✔ to 300). `LARP_CORES=fast` is the default (`placement.rs:12-37` ✔). The
  input poll thread is bound too (`gameinput.rs:894-901`).
- **Cost.** [log] `bound="0-15"` of 32. A ready bound thread cannot run on an idle processor outside the
  mask. What that costs with 8 recording threads, the title's own threads and the frame threads on 16
  processors is not in the code.
- **Fix.** A soft preference (`SetThreadSelectedCpuSets`) in place of a hard mask; leave the audio mixer
  and the input poll unbound.

### C11. Input and audio on title threads

- 244 `GetAsyncKeyState` calls every 8 ms poll, 30,500 a second (`gameinput.rs:1868-1890` ✔).
- Every raw-mouse packet is its own `WM_INPUT` through the whole handler and the title's procedure
  (`gameinput/mouse.rs:2184-2202, 2555-2630`).
- Opus packets decoded inside `XApuEnqueueCommand` under the connection's lock (`apu.rs:255-348`).
- Convolution reverb computed inside `XDspSubmitCommand` on the calling thread (`dsp.rs:208-252`).

### C12. Build and release-profile leftovers

- No target CPU is set, so the build is baseline x86-64 (`.cargo/config.toml:1-5`); thin LTO, no PGO
  (`Cargo.toml:68-72`).
- D3D12MA is built without `NDEBUG`: its asserts run in release (`crates/larp-gpu/build.rs:22-29`).
- No compile-time `tracing` level cap: disabled `debug!`/`trace!` sites stay as a level check each.
- Statistics that only diagnostics builds read are kept in release on hot paths: the card clock's extra
  signal and wake per send (`host.rs:7965-8003`), `regions::why` in `take_exact` (`shadow.rs:3124, 3135`),
  `made::log` formatting every frame line, global `DRAWN`/`DISPATCHED` counters per draw.

## 7. What grows or degrades over a session, and audio

No log on disk shows a long session in motion, so none of these is shown to be the slowdown after
playtime. Each is a structure the code never shrinks, or work that gets slower as one grows.

| # | what | where | basis |
|---|---|---|---|
| D1 | placed-view shapes are numbered once and kept; at 4,194,304 every placed view takes the global `VIEWS` lock | `descriptor.rs:554-583` ✔, `801-936` ✔ | [comment] before the padding fix: "16.7 GB after 70 minutes and the frame time doubled, which is the slowdown and the stuttering sound after long play". Now "hundreds of thousands in a session", about 70 MB [arith]; whether the cap is still reached is unknown |
| D2 | resources made for placed texture views are never released | `resource.rs:3199-3206` ✔, `3394-3423` ✔ | [log] 12, not growing, in the sessions on disk |
| D3 | texture heaps go back only when empty; pools fragment and S6's search lengthens | `texheap.rs:18-24` ✔, `165-170` ✔, `d3d12ma/shim.cpp:20, 124-132` | [comment] "12 heaps made so with 600 to 870 MB free" |
| D4 | host pipelines once made are never released; the drawn list is only appended to, run over run | `pipeline/make.rs:180-264` ✔, `pipeline/created.rs:202-211, 606` | [log] 4,661 resident; [comment] about 120 KB each |
| D5 | CPU sampler view images kept for the process; each teardown and refill adds | `apps/larp/src/mips.rs:2082-2088, 2196-2199` | [code] per world reload |
| D6 | tables with no removal: the reservation table (its growth withdraws a lock-free fast path, `regions.rs:1238-1318`), `HOST_WRITTEN_AT` (an O(n) `retain` per release, `texture.rs:322-331`), texevents `SHAPES`/`written`/`filled`, the journal, thread `Mine`s, the XAsync pool, pooled host lists with 1 MiB each | the low findings of the area reports | [code] each bounded or slow; none sized |
| D7 | the decoded-result store keeps every BCPack result, no eviction up to 256 GiB, index in memory | `dstorage/store.rs:62, 390, 427` | [code] about 80 B of memory per entry |
| D8 | all XMA voices decoded one after another by one thread | `audio.rs:935-983` ✔, `1242-1285` ✔ | [code] the code logs passes of 4 ms and more; a mono block lasts 2.7 ms |
| D9 | the APU heap can be paged out; locking it is off by default | `audio.rs:233-236` ✔ | [comment] "when a long session has paged most of larp's committed memory out, a burst of new voices (a camera move) waits on those pages and the mixer misses its deadline, which is heard as crackle" |

- **Fix.** D1: take buffer width and element range out of the shape. D3: defragment pools, or release
  sparsely used heaps. D4: an LRU cap. D8: decode voices on a small pool. D9: keep the heap resident by
  default with a bounded working-set change.
- [log] Process memory in the world is 11.4-12.4 GB private and resident; the card holds 9.2 of 23.4 GB.
  The memory lines are printed every minute at info level, so the log of the next long session shows which
  figure moves.

## 8. What the code does more of when the camera moves

Read from the code's triggers, not measured:

- Textures are placed "by the thousand a second while it streams" (`texheap.rs:5-8` ✔): S4, S6, D3.
- Physical pages are re-mapped as the title's pager streams: S5, and the recopying it causes.
- New pipelines are drawn for the first time: S1.
- Views of streamed memory are rewritten and released: C2, C3, the change log of S7.
- Bottom-level structures are built and their triangles copied: G7.
- Storage requests are read and decoded: the last three rows of S7, and BCPack decode on one thread per
  request ([comment] 15-20 MB/s for BC7).
- New XMA voices start: D8, D9.

## 9. Not settled by the code, and where the answer already is

| open question | what holds the answer |
|---|---|
| time of the heap buffer-view pass (C4) | `HEAP_BUFFER_MICROS`, printed at debug level with the frame line |
| which programs take the barrier form, and their LDS accesses (G2) | `lds_counts` at translation; not logged in release |
| share of the `rt_count` atomics in `6d7fe7745ab9c6d8` (G4) | card time of that program with the counters compiled out |
| how many lanes reach the 4,096-pass loop (G5) | long-tail stretches of `ffd9788ba9fec033` in a `LARP_CARD_TIMES` table of a scene that dispatches it |
| pipeline waits in play (S1) | `BLOCKED_US` and the episode line of `pipeline/make.rs` |
| guard faults and protection changes a frame (C7) | counted in diagnostics builds only |
| what grows in a long session (section 7) | the memory lines of the next long session's log |
| register counts and occupancy of the large replaced programs | the driver's shader statistics; not in the repository |

## 10. Does not apply to the shipped configuration on this machine

- Console-only instruction traps (`clzero`, `rdpru`, `mwaitx`): Intel hosts only; this host's CPU is AMD.
- The unoptimised (`-Od`) container of `191ecaed66eea3b1`: NVIDIA drivers 616.00-620.99 only
  (`shader_replace.rs:929-934`); the installed driver is 621.47.
- Over-budget card memory paths (heap churn, copies sent to PC memory): [log] 9.2 of 23.4 GB.
- Frame generation, the performance panel, the F10 menu, Wine: only while each is in use.
- Everything in the "Only with a switch or in diagnostics builds" tables of the area reports.
- The windows of title memory, the numbered copies and the title's memory report: see section 2.

## 11. Corrections made on review

- Most of the 103 findings the readers rated high were merged, shrunk or rejected by the reviewers, each
  with the lines that show why, in the "Rejected or downgraded" table of its area report.
- Most "at 4K" lane counts in the shader slices were four times too high: the render size under DLSS is
  1920x1088.
- My own re-reading changed three entries: the sweep runs once a second, not every five; windows of title
  memory are let go when idle unless a view slot or a number holds them; graphics pipelines drawn in
  earlier runs are kept resident.
- Section 2 lists the comment figures the logs contradict. The area reports quote those comments as the
  code has them, and were written without the logs' lines of section 2.

## 12. Area reports

`docs/performance-audit/areas/` holds the 18 reviewed reports. Each has its ranked findings with what the
code does, why it costs, the lines re-read, how sure, and a fix direction; then the switch-only table, the
rejected table, every low finding, the shortcuts and measured-cost comments of the area, and its themes.

| report | ranked findings |
|---|---:|
| `gpu-submission.md` | 34 |
| `gpu-draws-descriptors.md` | 39 |
| `gpu-memory-copies-textures.md` | 42 |
| `gpu-pipelines-rt-upscalers-misc.md` | 19 |
| `shader-translator-a.md` | 15 |
| `shader-translator-b.md` | 4 |
| `hle.md` | 20 |
| `app-game-loader-core-config-tools.md` | 21 |
| `formats-d3d12ma.md` | 11 |
| `replaced-shaders-1.md` to `replaced-shaders-9.md` | 108 |

The 250 slice reports (4.3 MB) are in `target/audit/slices/`, which git ignores.
