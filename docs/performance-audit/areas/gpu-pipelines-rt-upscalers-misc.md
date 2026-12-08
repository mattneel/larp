# Area: gpu-pipelines-rt-upscalers-misc
## Reports read
| slice id | lines of the report | findings in it |
|---|---|---|
| larp-gpu-001 (build.rs, aftermath.rs, allocators.rs, askwhy.rs, barriers.rs) | 182 | 14 |
| larp-gpu-003 (capture.rs, cardmem.rs) | 173 | 13 |
| larp-gpu-010 (dlss.rs) | 103 | 7 |
| larp-gpu-011 (dlssfg.rs, dof.rs) | 145 | 11 |
| larp-gpu-029 (mvfg.rs, NIS_Main.hlsl, nullviews.rs, nvapi.rs, object.rs, output_mode.rs, overlay.rs) | 143 | 10 |
| larp-gpu-032 (passrec.rs, perf_flags.rs, pickwatch.rs) | 171 | 13 |
| larp-gpu-033 (pieces.rs, pipeline.rs) | 237 | 19 |
| larp-gpu-034 (pipeline/blobs.rs + tests) | 174 | 13 |
| larp-gpu-035 (pipeline/created.rs + tests) | 111 | 8 |
| larp-gpu-036 (pipeline/host.rs + tests) | 121 | 9 |
| larp-gpu-037 (pipeline/make.rs) | 177 | 12 |
| larp-gpu-038 (pipeline/manifest.rs, pipeline/samplers.rs, pix/events.rs, pix/format.rs, pix/mod.rs) | 104 | 7 |
| larp-gpu-039 (pix/wire.rs, planes.rs, poolheap.rs, primitive.rs, query.rs) | 151 | 11 |
| larp-gpu-045 (rt.rs 1-2628) | 198 | 16 |
| larp-gpu-046 (rt.rs 2629-5255) | 159 | 13 |
| larp-gpu-047 (safecopy.rs, sampler.rs, shader_cache.rs, shader_replace.rs) | 146 | 11 |
| total | 2,546 | 187 |

## Ranked findings that apply to the shipped program
| rank | title | where (path:lines) | runs | estimated cost at the scale above, with the arithmetic | kind | verdict | slice finding ids |
|---|---|---|---|---|---|---|---|
| 1 | **high** — A draw or dispatch whose pipeline is not resident blocks the title's thread until it is made (often made on that thread), with no limit for this build; graphics pipelines warmed at start are released by default, so each is made again at its first draw | crates/larp-gpu/src/pipeline/make.rs:643-679, 768-779, 857-904 (wait); 180-206, 251-264, 284-295, 1291-1307 (release policy) | per first draw/dispatch in play of a pipeline not kept resident (first run: every graphics pipeline; later runs: those not in `drawn-pipelines.txt`; pipelines the title creates in play) | the file's own figures: "a tenth of a second mostly" per blob load (make.rs:764-767), graphics compiles up to 2.7 s (717-719), compute up to 14 s (1120-1121); "139 in the first second of one run, a 1.6 s frame" (1319-1320); "1,050 first uses in 19 minutes of driving, 809 made by title threads" (7-10): 809 × ~0.1 s ≈ 80 s of title-thread stall in 19 min, ≈ 3 frames lost per event at 31 ms | stall or hitch | confirmed (the in-play rate on a warm run is lower: drawn pipelines of earlier runs are kept, make.rs:181, 426-440, default on) | 037-F1, 037-F2 |
| 2 | **high** — Ray-tracing counters live in system memory and every wave of six replacement RT programs does PCIe atomics on them; release builds never read them (instance misses too) | crates/larp-gpu/src/rt.rs:245-249, 3151-3154; host.rs:17617-17626; shaders/replace/08e50a381bf0a55d.compute.hlsl:128-136 (and 0fa0a1fc…, 381ef164…, 41d94341…, 6d7fe774…, 8e5d070d…) | every dispatch of the 6 replacements (RT on), once a wave per `rt_count` site reached (8-14 call sites per program); per missing instance in each top-level build | at the DLSS render size (0.5 × 4K = 1920×1080 = 2.07 M lanes / 32 = 65k waves) × 2-3 counter calls per trace site × 2-6 sites ≈ 0.3-1 M system-memory atomics per dispatch onto ≤16 addresses; at even 1 ns each, serialized, 0.3-1 ms of GPU per dispatch; the true per-atomic cost over PCIe is not in the code | GPU time | confirmed (behaviour); cannot tell (GPU cost: needs a timing with the counters on a device-local buffer or compiled out) | 045-F1, 046-F5 |
| 3 | **high** — Every read of title view memory in place takes the global SPANS mutex twice, the VIEWS mutex, and GUARDS.try_lock; the span drop `notify_all`s | crates/larp-gpu/src/safecopy.rs:330-361; watch.rs:1454-1466, 1676-1683, 1036-1053; titleviews.rs:148-162 | per title-memory read outside the committed heaps (refreshes, copies, fills, RT/draw reads) | module's own count: 19,592 reads a frame (safecopy.rs:8-10); × 3-4 lock/unlock pairs ≈ 60,000-80,000 lock operations a frame; at 20-40 ns uncontended ≈ 1.2-3 ms CPU a frame summed over threads, all on one shared line, if all reads take this path | frame time on the CPU | confirmed (mechanism); the share of reads on this path vs the lock-free committed-heap path (safecopy.rs:319-329) cannot tell | 047-F1, 047-F4 |
| 4 | **medium** — Full ALL→ALL global barriers where narrower would do: before and after each on-card title copy, for each title 0x420 pipeline sync (flags dropped), per legacy transition entry | crates/larp-gpu/src/barriers.rs:936-948, 975-991, 1086-1109; list.rs:1222, 1246, 2042-2055 | per on-card copy (2), per 0x420 sync (1), per legacy transition entry (1) | each is a full GPU drain plus refill (typically 5-20 µs of idle GPU, inferred); 100 of them a frame ≈ 0.5-2 ms GPU; counts a frame not in the code (diagnostics `SYNC_420`, site stats) | GPU time | confirmed (behaviour); cannot tell (count a frame) | 001-F1, 001-F2, 001-F6 |
| 5 | **medium** — Resident host pipelines are never evicted; the drawn-pipeline list kept resident at start grows run over run and every in-play first use stays resident | crates/larp-gpu/src/pipeline/make.rs:181, 251-260, 466-479, 541-543; created.rs:202-211, 832-836 | per pipeline made and kept (start, every in-play first use) | ~120 KB per pipeline (make.rs:21-23: 11.7 GB for 95,000); "few thousand a session draws with" → 0.3-1.2 GB held, more each run until every drawn pipeline; 4 GiB commit floor stops only warm-up retention | memory; growth over a session | confirmed, but bounded by the distinct pipelines ever drawn | 037-F3 |
| 6 | **medium** — Depth textures with unordered access are copied whole to and from a colour twin at each transition into or out of UNORDERED_ACCESS (plus a depth-plane pass) | crates/larp-gpu/src/barriers.rs:771-783, 1053-1071 | per title texture barrier entry taking a depth+UAV texture into or out of UAV | 4K D32 ≈ 33 MB per direction; round trip 66 MB ≈ 0.07-0.15 ms GPU at ~900 GB/s plus drains, per transition; count not shown | GPU time | confirmed (behaviour); cannot tell (count a frame) | 001-F3 |
| 7 | **medium** — Each pipeline switch locks the list's `pipelines` mutex and inserts the debug name String into a BTreeSet (cleared at every reset) that only error paths read | crates/larp-gpu/src/draw.rs:3367-3371; host.rs:12598-12603, 12032; pipeline/host.rs:891 | per bound-PSO change (up to ~9,500 draws+dispatches a frame); a String allocation per (list, pipeline) a frame | ~5,000 switches × 40-80 ns (lock + O(log n) string compares) ≈ 0.2-0.4 ms, plus ~1,000-3,000 allocations a frame ≈ 0.05-0.1 ms, summed over recording threads | frame time on the CPU | confirmed | 036-F4 |
| 8 | **medium** — `walks_unbuilt`/`walks_bound` lock a global mutex and string-scan a Vec of every program said so far, on every bind | crates/larp-gpu/src/rt.rs:1966-1974, 1981-1992; draw.rs:3387-3398 | per bind of a stage that reads title memory by address (any program with `global_*` title-memory access, larp-shader lower.rs:4565-4648) and traces no host structure | lock (~20-40 ns) + k × 16-char compares per bind; k = programs hitting the path (not shown); e.g. 1,000 binds × 30 programs × 5 ns ≈ 0.15 ms + lock contention | frame time on the CPU | confirmed (behaviour); cannot tell (programs and binds a frame) | 045-F2, 045-F3 |
| 9 | **medium** — The live bottom-level table is rebuilt whole (all map entries walked, ~3N refcounts, sort) after any bottom-level change, and uploaded whole into upload memory at every top-level build, where the GPU binary-searches it per instance | crates/larp-gpu/src/rt.rs:1058-1103, 3127-3137, 3955-3998 | rebuild: per top-level build after a bottom level changed; upload: per top-level build (every frame, rt.rs:4172) | N bottom levels (not shown): N = 20,000 → 20N = 400 KB copied a build (~40-80 µs on the recording thread) and ~60k atomic increments + sort per rebuild (~0.3-1 ms); GPU: ~15 dependent upload-heap reads per instance | frame time on the CPU; GPU time | confirmed (behaviour); cannot tell (N and change rate) | 045-F6, 046-F2 |
| 10 | **medium** — Field-at-a-time guarded reads of BVH build descriptions: each 56-byte geometry is 11 separate `read_into` calls, plus header, posts, dests | crates/larp-gpu/src/rt.rs:2010-2018, 2592-2603, 2552-2554, 2160-2164, 2081, 2085 | per geometry per prebuild/build/rehydrate (describe runs in prebuild and again in `geometry`) | ~25-30 guarded reads a geometry × 50-200 ns each (safecopy path, rank 3) ≈ 2-6 µs a geometry; 500 geometries a frame ≈ 1-3 ms; geometry count not shown | frame time on the CPU | confirmed (behaviour); cannot tell (geometries a frame) | 045-F7 |
| 11 | **medium** — A fresh placed (or committed) GPU buffer for every build call: decoded inputs, each top level's instance copy, rehydrate scratch, post-build sizes (a 64 KiB piece kept per slot) | crates/larp-gpu/src/rt.rs:3054-3055, 3123, 3428-3431, 3493-3501, 3551-3555; heaps.rs:335-400 | per build/rehydrate call; per top-level build (every frame) | CreatePlacedResource + SetPrivateDataInterface ≈ 10-30 µs each × 3-5 a frame ≈ 0.05-0.15 ms on the title's recording thread; above 32 MiB a committed resource (ms) | frame time on the CPU | confirmed | 046-F1, 046-F9 |
| 12 | **medium** — Every bottom-level build and update copies all its triangles into the positions pool, one dispatch per geometry | crates/larp-gpu/src/rt.rs:3309-3330, 3454-3457, 3643-3701 | per BLAS build/update/rehydrate (updates in place too, 3320-3322) | 36 B written + ~3× read per triangle: 1 M triangles updated a frame ≈ 150 MB ≈ 0.15-0.2 ms GPU, plus a tiny dispatch per geometry; triangles a frame not shown | GPU time | confirmed (behaviour); cannot tell (triangles a frame) | 046-F4 |
| 13 | **medium** — A kernel `ReadProcessMemory` instead of an in-place copy whenever the GUARDS lock is momentarily held or a remap overlaps | crates/larp-gpu/src/safecopy.rs:332-349; watch.rs:1041-1045; host.rs:14151-14158 | per title-memory read that finds GUARDS busy | module's own figure: 75.9 ms for 19,592 kernel reads ≈ 3.9 µs each (safecopy.rs:8-10) against a memcpy; a burst of 100 such reads ≈ 0.4 ms | frame time on the CPU | confirmed (behaviour); cannot tell (rate of GUARDS contention); the slice's "grows with play" is not shown by the code | 047-F2 |
| 14 | **medium** — The pieces' global STATE mutex is held across buffer/heap creation (256 MB reserved or committed buffers, own buffers over 8 MB, chunk heaps), and every piece lookup on the recording threads takes it | crates/larp-gpu/src/pieces.rs:686-747, 405-468, 473-512, 1000-1060 | creation: when streaming needs a new large buffer, an own buffer or a chunk heap; lookups: per constant view in a piece, per declared write, per submission's `take` | a resource/heap creation is ms; during it every title thread asking a piece lookup waits (a frame-wide hitch); uncontended lookups ~20-50 ns each | stall or hitch | confirmed, but rarer: the long holds come only when streaming grows the pieces' memory (comment pieces.rs:42-43: four large buffers in one drive) | 033-F1, 033-F2 |
| 15 | **medium** — DLSS feature creation (and the old one's release) runs inside the title's FidelityFX dispatch, on its render thread, under the list's state lock and the global NGX lock | crates/larp-gpu/src/dlss.rs:1675-1710, 1429-1518, 746-751 | at each title frame reset (start, settings changes) and when the size or exposure stops fitting | NGX CreateFeature for a 4K output allocates GPU resources: tens to hundreds of ms [INFERENCE], once per reset; DLSS FG's evaluate at present waits on the same lock | stall or hitch | confirmed, but rare: only at a frame reset (how often the title resets outside settings changes is not shown) | 010-F1 |
| 16 | **medium** — DLSS preset M (transformer model) is asked for every quality mode unless `LARP_DLSS_PRESET` is set | crates/larp-gpu/src/dlss.rs:351-352, 893-902, 1473-1482 | per frame (one evaluate at 3840×2160 output) | evaluate GPU time is NGX's; a transformer preset costs more per output pixel than CNN presets [INFERENCE]; difference at 4K not measured | GPU time | confirmed (default); cannot tell (cost vs other presets) | 010-F3 |
| 17 | **medium** — `CS_ShadowRenderTiledCascades` (191ecaed66eea3b1) runs its `-Od` (unoptimised) build on RTX 50xx with drivers 616.00-620.99 | crates/larp-gpu/src/shader_replace.rs:906-937, 968-976; apps/larp/build.rs:196-202 | every dispatch of the shadow-cascade program, every frame, on that driver range | a whole-pass GPU cost every frame; -Od vs -O3 difference not measured | GPU time | cannot tell: the user's driver version, and the -Od pass's GPU time | 047-F8 |
| 18 | **medium** — The overlay panels are rasterized, resampled and encoded on the present thread when they change (per-pixel `powf` for FP16 back buffers), with a new upload buffer each time | crates/larp-gpu/src/overlay.rs:998-1066, 566-604; pipeline/make.rs:1627, 1713-1716 | up to 4 times a second while the F9 panel or the menu shows, or while a batch of ≥10 pipelines is being made in play (progress panel) | several ms of single-thread CPU per redraw for a large panel (~700k px; with FP16 ~2 M `powf` ≈ 20-40 ms); the 40-column progress panel is far smaller | stall or hitch | confirmed, but rarer: only while a panel shows; the FP16 path only if the title presents a 16-bit float texture (host.rs:14389-14395), not shown | 029-F6, 029-F7 |
| 19 | **medium** — On a card with a 10 GB budget or more the title's alias pool is not packed: every pool resource gets its own VRAM | crates/larp-gpu/src/cardmem.rs:262-282; poolheap.rs:228-232 | from start and each frame reset, held for the session | module's own figures: 1,072 vs 387 MiB (530 resources), 1,645 vs 476 MiB (644): 685-1,169 MiB more VRAM | memory | confirmed (by design: "a card with room keeps a host copy of its own", cardmem.rs:259-260) | 039-F1 |

## Details

### 1. A draw or dispatch whose pipeline is not resident blocks the title's thread until it is made
- What the code does: `ready` (make.rs:629-680) queues the pipeline on its first ask and, on the default path, `if waits_for_all() { wait_for(p, frame); }`. `waits_for_all()` is `HEARTBEAT.load(Ordering::Relaxed) != 0` (make.rs:768-779), and apps/larp/src/run.rs:68-69 sets the heartbeat for this title build (`if let Some(heartbeat) = larp_loader::watchdog_heartbeat(...) { ... feed_watchdog_at(heartbeat); }`). `wait_for` (make.rs:857-904): `let here = claim(p); if here { ... make_here(p); } else { ... while p.made.get().is_none() { held = done.wait_timeout(held, Duration::from_secs(1)) ...` — no limit. Graphics pipelines that nothing asked for are made only for their blob and released: `let keep_resident = compute || keep_quad || keep_graphics_pipelines() || keep_drawn || world;` (make.rs:194) and `release_if_unasked` marks them `warmed` and `NOT_QUEUED` (284-295), after which `queue` skips them (`queue_skips_warmed`, 1295-1307), so only the first draw brings them back, through the blocking path above.
- Why it costs: the render/record thread the frame waits on is held for a blob load ("a tenth of a second mostly", 764-767) or a full compile (graphics up to 2.7 s, 717-719; compute up to 14 s, 1120-1121). The file's own count: "139 in the first second of one run, a 1.6 s frame" (1319-1320). Other title threads that need that thread's work stall too; audio fed from title threads can underrun.
- Lines re-read: make.rs:1-31, 145-300, 400-680, 684-910, 1270-1410; run.rs:39-84. They show the unbudgeted wait for this build, compile on the title thread (`make_here`), and the default release of warmed graphics pipelines. `keep_drawn_pipelines_enabled()` is on unless `LARP_KEEP_DRAWN_PIPELINES=0` (426-440), so graphics pipelines drawn in earlier runs are kept resident; `LARP_KEEP_WORLD_LOAD` (keeping the world-load set) is opt-in (1393-1402) and off in the shipped launcher.
- How sure: the blocking and its lack of limit are read. How often it happens depends on the drawn list from earlier runs and on new areas; the "1,050 first uses in 19 minutes" figure (7-10) may predate drawn-pipeline keeping. Quad-mask variants do not wait (`BudgetedWait::SkipQuadVariant`).
- Direction of a fix: never make or wait on the title thread for non-lasting draws (skip the draw or use a fallback for a frame while a worker at raised priority makes it); keep warmed pipelines resident within a memory budget (LRU) and/or re-create the world-load set in the background by default.

### 2. Ray-tracing counters in system memory hit by per-wave atomics in release builds
- What the code does: `let (counts, data) = host.shared_buffer(crate::hostmem::Pool::RayTracing, u64::from(dwords) * 4)?;` (rt.rs:246); `shared_buffer` is `Type: D3D12_HEAP_TYPE_CUSTOM, CPUPageProperty: D3D12_CPU_PAGE_PROPERTY_WRITE_BACK, MemoryPoolPreference: D3D12_MEMORY_POOL_L0` (host.rs:17621-17626), i.e. system memory. draw.rs:3592-3597 binds it at `SLOT_RT_COUNTS` for every bind that declares it, in every build. The replacement HLSL does `rt_counts.InterlockedAdd(RT_COUNTS_AT + 4u * i, n, was);` once a wave (08e50a381bf0a55d.compute.hlsl:128-136) at each committed-hit position test (e.g. lines 1686-1687); 6 replacements carry it (8-14 calls each, all `[numthreads(32, 1, 1)]`). The INSTANCES pass binds the same buffer for misses (rt.rs:3151-3154). The CPU reads the buffer only under `#[cfg(feature = "diagnostics")] counts_data` (rt.rs:171-172, 263-264). apps/larp/build.rs:118-202 compiles the HLSL with `-O3`/`-Od` and no define that removes the counters.
- Why it costs: system-memory atomics from the GPU cross PCIe and do not combine in the GPU's L2; all waves of a dispatch target the same ≤16 dwords, so they serialize. At 65k waves per render-size pass and several counter calls per wave, this is hundreds of thousands of PCIe atomics per dispatch, for counts nothing reads.
- Lines re-read: rt.rs:159-175, 223-313, 3100-3170; host.rs:17596-17643; draw.rs:3576-3603; the six .hlsl/.views files; apps/larp/build.rs:118-202 (grep).
- How sure: the behaviour is certain; the GPU time per atomic (driver and PCIe dependent, possibly non-returning posted atomics) is not in the code. Depends on RT being on (it is) and on how many waves reach the hit sites.
- Direction of a fix: compile `rt_count` (and the miss counter) out of release replacements, or bind a device-local buffer and copy it back only in diagnostics builds.

### 3. Every in-place read of title view memory takes three or four global locks
- What the code does: safecopy.rs:332-361: `let Some(_held) = crate::watch::title_memory_reading_now(src as usize, len) else {` (locks SPANS, watch.rs:1676-1683), `let shown = crate::titleviews::shown(src as usize, len);` (locks VIEWS, titleviews.rs:148-162), else `let why = crate::watch::read_only_why(src as usize, len);` (`GUARDS.try_lock()`, watch.rs:1041), and the `Span` drop locks SPANS again with a linear `position` and `SPANS_LEFT.notify_all()` when anyone waits (watch.rs:1454-1466).
- Why it costs: the module's own count is 19,592 reads a frame in the refresh phase (safecopy.rs:8-10); each read outside the committed heaps does 3-4 global lock/unlock pairs on lines shared by every reading thread and by the runtime's remaps. Uncontended that is 1.2-3 ms of CPU a frame summed; contended, more.
- Lines re-read: safecopy.rs:1-33, 299-368; watch.rs:1030-1060, 1438-1470, 1659-1698; titleviews.rs:140-165; host.rs:14111-14159 (every `read_into`/`read_title` goes here).
- How sure: the locks per read are read. The share of the 19,592 reads that lie in committed heaps (lock-free, safecopy.rs:319-329) is not shown; the diagnostics `step_read` counters would give it.
- Direction of a fix: per-thread or sharded read spans (only remaps need to see them), and answer `shown`/`read_only_why` from an epoch snapshot or per-block atomics so a read takes no global lock.

### 4. Full ALL→ALL global barriers where narrower would do
- What the code does: on-card title copies are bracketed by `Wait::CopyBefore => Global { sync: [SYNC_ALL, SYNC_COPY], access: [ACCESS_COMMON, ACCESS_COMMON] }` and `Wait::CopyAfter => Global { sync: [SYNC_COPY, SYNC_ALL], ... }` (barriers.rs:942-944, recorded per copy at list.rs:1222 and 1246); the title's 0x420 wait becomes `record(&list.list7, &[FULL], &[]);` (barriers.rs:1102-1109) with `flags` and `control` dropped (`let _ = (this, flags, control);`, list.rs:2042-2055); each legacy transition entry becomes its own `sync: [SYNC_ALL, SYNC_ALL]` texture barrier call (barriers.rs:1086-1098).
- Why it costs: each SYNC_ALL→SYNC_ALL barrier drains every stage before and blocks every stage after; graphics and compute cannot overlap across it. Back-to-back copies are not grouped (2N barriers for N copies).
- Lines re-read: barriers.rs:922-998, 1079-1118; list.rs:1169-1269, 2032-2055.
- How sure: behaviour read. The number of on-card copies, 0x420 syncs and legacy transitions a frame is not in the code (diagnostics site counters give it).
- Direction of a fix: group consecutive on-card copies under one pair of barriers; decode 0x420's flags into stage-scoped sync/access; batch one `ResourceBarrier` call's transitions into one group with sync derived from the states.

### 5. Resident host pipelines are never evicted; the kept set grows run over run
- What the code does: `let keep_drawn = !compute && keep_drawn_pipeline(&self.key);` (make.rs:181) keeps every graphics pipeline named in `drawn-pipelines.txt`; every first ask appends to it (`super::created::note_drawn(&p.key)`, make.rs:640; created.rs:202-211, appended at 606); `made` is a `OnceLock` set once (`let _ = self.made.set(made);`, 260) and nothing releases it. The 4 GiB commit guard (`DRAWN_LOW_COMMIT_HEADROOM_BYTES`, 417-419) only stops further warm-up retention.
- Why it costs: the file's own figure is 11.7 GB for 95,000 resident pipelines (make.rs:21-23), ~120 KB each; every pipeline the user has ever drawn is made resident at each start and held, plus every pipeline first drawn in this session.
- Lines re-read: make.rs:180-264, 411-561; created.rs (grep: 62, 202, 606, 832-836).
- How sure: no eviction or pruning code exists in make.rs or created.rs (the list is only appended). The resident size per pipeline is the file's figure.
- Direction of a fix: cap the resident set (LRU by last frame used, released back to its blob) and age drawn keys that recent runs did not draw.

### 6. Depth+UAV textures copied whole to and from a colour twin at each UAV transition
- What the code does: barriers.rs:771-783 pushes `self.twins.push((true, at, twin, r.sub));` when an entry goes into UNORDERED_ACCESS and `(false, ...)` when it leaves; `title_groups` then runs `list.twin_out(...)` before and `list.twin_in(...)` after the barrier call (barriers.rs:1056-1071).
- Why it costs: a whole-subresource copy each way (33 MB at 4K D32), plus, per the slice, a depth-plane pass with SYNC_ALL whole-texture barriers; the console does none of it.
- Lines re-read: barriers.rs:745-813, 1028-1078.
- How sure: behaviour read; how many such transitions a frame (tiled lighting, shadow maps per resource.rs:359-363 as cited) is not shown.
- Direction of a fix: skip the copy back when the twin was not written and the copy in when the title discards; longer term, have the shaders use the twin for the whole span.

### 7. Pipeline name String set per pipeline switch
- What the code does: on every change of bound PSO, `list.used_pipeline(&p.name);` (draw.rs:3371) → `let mut pipelines = self.pipelines.lock()...; if !pipelines.contains(name) { pipelines.insert(name.to_owned()); }` (host.rs:12598-12603). `name` is `format!("{shaders:?}")` (pipeline/host.rs:891), e.g. "[compute 191ecaed66eea3b1]". The set is cleared at each list reset (host.rs:12032), so the String allocations recur every frame. Readers are only the slow-submission (>250 ms), device-removed and 5 s-unfinished paths (host.rs:11416, 11494-11498, 11505, 14022) and diagnostics.
- Why it costs: a mutex and a BTreeSet probe per switch, an allocation per (list, pipeline) per frame, on the title's recording threads, for data almost never read.
- Lines re-read: draw.rs:3335-3403; host.rs:12589-12607, 11404-11423, 11479-11513, 14009-14028; pipeline.rs:68-72; pipeline/host.rs:884-898.
- How sure: certain on behaviour; switch count a frame not shown (bounded by ~9,500 draws+dispatches).
- Direction of a fix: record the PSO pointer (already `list.keep(&p.pso)`) and resolve names only when a slow submission is reported.

### 8. `walks_unbuilt`/`walks_bound`: global mutex and string scan per bind
- What the code does: `static SAID: Mutex<Vec<String>> ...; let mut said = SAID.lock()...; if !said.iter().any(|h| h == hash) {` (rt.rs:1983-1991; same in `walks_bound`, 1968-1970), called from `bind` for every stage with `plan.memory && !plan.structures` (draw.rs:3397-3398) or `walks_listed` (3387-3388). `plan.memory` is `host.root_srvs.contains(&SLOT_MEMORY)` (pipeline/host.rs:531), which larp-shader emits for any `global_load_*`/`global_store_*`/`global_atomic_*` on title memory (lower.rs:4565-4648), not only for BVH walkers.
- Why it costs: a process-wide lock shared by all recording threads plus a linear scan per bind, forever, to log a line once per program.
- Lines re-read: rt.rs:1955-2001; draw.rs:3376-3399; pipeline/host.rs:395-418, 700-721; larp-shader lower.rs:4389-4423 and the grep of `memory(` callers.
- How sure: behaviour read. The slice's arithmetic (2,000 binds × 100 programs) overstates the list: SAID holds only programs that reach this path. Its size and the binds a frame are not shown.
- Direction of a fix: decide "said" once per pipeline stage at creation (a flag on `Stage`).

### 9. The bottom-level table: rebuilt whole on any change, uploaded whole per top-level build
- What the code does: `live()` returns the cached table only `if ... *made_at == at` (BOTTOMS unchanged); otherwise it walks the map twice, builds six Vecs, clones every buffer/lease/span/range and `buffers.sort_unstable_by_key` (rt.rs:1058-1103) under `LIVE` and `MAP`'s read lock. Each top-level build then does `std::ptr::copy_nonoverlapping(table.as_ptr().cast::<u8>(), data, table.len() * 8)` and the offsets into `l.scratch` upload memory (rt.rs:3127-3137), and the INSTANCES shader binary-searches it per instance.
- Why it costs: O(N) CPU and ~3N atomic refcount operations per rebuild on the recording thread (and the read lock delays `released()` on the title's pager path); 20N bytes written to upload memory every frame; log2(N) dependent reads from upload memory per instance on the GPU.
- Lines re-read: rt.rs:1039-1128, 3100-3170, 4165-4185 ("A top level is built every frame").
- How sure: behaviour read; N and the frequency of bottom-level changes are not shown (diagnostics "structures alive").
- Direction of a fix: maintain the table incrementally and keep it in a device-local buffer updated only when it changes.

### 10. Field-at-a-time guarded reads of BVH descriptions
- What the code does: `let (index_format, vertex_format) = (r(g + 16)?, r(g + 20)?);` etc. (rt.rs:2595-2603): 11 reads per 56-byte geometry, each `crate::host::read_into(at as *const u8, bytes)` (rt.rs:2017) → `regions::touches_taken` → `safecopy::read` (host.rs:14114-14145), which outside the committed heaps takes the locks of rank 3.
- Why it costs: ~25-30 guarded reads per geometry per call instead of one per structure.
- Lines re-read: rt.rs:2004-2018, 2584-2613; host.rs:14111-14159; safecopy.rs:312-361.
- How sure: behaviour read; geometries a frame and whether the descriptions lie in a committed heap (lock-free path) are not shown.
- Direction of a fix: one `read_into` per 56-byte description / 24-byte header / build description into a plain struct.

### 11. A fresh GPU buffer for every build call
- What the code does: `let Some(out) = buffer(u64::from(job.count) * 64, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, "ray tracing instances")` per top level (rt.rs:3123), `buffer(decoded, ...)` per call that decodes (3055), the rehydrate scratch (3428-3431) and `post_build` (`shared_scratch`, 3493-3501). `buffer()` → `crate::heaps::buffer` → `device.CreatePlacedResource(...)` + `SetPrivateDataInterface` + a `Box` (heaps.rs:347-399), committed above `MOST`. Post-build pieces are kept per title slot in `SLOTS` (3554).
- Why it costs: driver resource creation and destruction per call on the title's recording thread, every frame for top levels.
- Lines re-read: rt.rs:555-583, 3036-3063, 3100-3170, 3439-3502, 3551-3555; heaps.rs:335-400.
- How sure: behaviour read; calls a frame not shown (diagnostics `C_CALL_BUILDS`/`C_TOPS`).
- Direction of a fix: per-frame linear sub-allocation from persistent buffers (and a grow-only scratch).

### 12. Every bottom-level build or update copies its triangles into the positions pool
- What the code does: for each non-top job with triangles, in place or not, `writes.push((k, r.clone()));` (rt.rs:3309-3328), then `write_copies` (3454-3457) runs the TRIANGLES pass, one `Dispatch` per geometry.
- Why it costs: extra GPU bandwidth per triangle updated each frame (skinned BLAS), for every structure whether or not a replacement ever reads its positions.
- Lines re-read: rt.rs:3299-3338, 3439-3457.
- How sure: behaviour read; triangles a frame not shown (diagnostics `X_TRIANGLES`).
- Direction of a fix: one dispatch per call over a per-geometry table; copy only bottom levels the replacement programs can hit.

### 13. Kernel read when GUARDS is momentarily held
- What the code does: `Err(std::sync::TryLockError::WouldBlock) => return 1,` (watch.rs:1044); safecopy then `not_in_place(2 + usize::from(why), len); ... return false;` (safecopy.rs:344-348) and the caller falls to `ReadProcessMemory` (host.rs:14151-14158).
- Why it costs: 3.9 µs per kernel read (the module's own 75.9 ms / 19,592) instead of a memcpy, exactly when another thread holds the guards (write-fault handling, protection changes).
- Lines re-read: watch.rs:1030-1053; safecopy.rs:330-361; host.rs:14139-14159.
- How sure: behaviour read; the contention rate is not shown (the always-on `NOT_IN_PLACE` counters, safecopy.rs:123-130, would give it). The slice's claim that it grows with play is not supported by the code read.
- Direction of a fix: a reader lock or per-block atomic state instead of `try_lock` failing to the kernel.

### 14. Pieces' STATE mutex held across buffer/heap creation
- What the code does: `make` holds `let mut g = state();` across `s.room(plen)` (pieces.rs:690-747); `room` calls `new_buffer` (`crate::sparse::Sparse::new(...)` or `host.uav_buffer(crate::hostmem::Pool::Geometry, size)`, 417-437, and the `SHADOWS` write lock) and `sparse.span(offset, len)` (499). `readable`/`readable_unwritten` take the same lock (1004, 1023) on the recording threads.
- Why it costs: a driver resource or heap creation (ms) under a lock that title recording threads take per piece lookup.
- Lines re-read: pieces.rs:400-520, 686-760, 825-853, 999-1033.
- How sure: behaviour read; rarer than per frame: only when streaming needs a new large buffer, a piece over `OWN`, or a chunk with no memory.
- Direction of a fix: reserve the slot under the lock, create the resource outside it, then install it; make lookups lock-free.

### 15. DLSS feature creation on the title's render thread at a frame reset
- What the code does: in the title's `ffxDispatch`, when the feature does not fit: `let made = { let _held = lock(); make_feature(ngx, ctx, raw, wanted_render, upscale, auto_exposure) };` (dlss.rs:1699-1702), with `ctx.feature` locked; the replaced feature is dropped right after (`drop(old);`, 1710). Every title frame reset destroys and remakes the context (module doc, dlss.rs:24-29).
- Why it costs: NGX feature creation (GPU allocations, model setup) blocks the thread that records the frame, and the global NGX lock makes a frame-generation present wait too.
- Lines re-read: dlss.rs:17-37, 1599-1632, 1669-1719.
- How sure: behaviour read; creation time not in code; reset frequency not shown.
- Direction of a fix: create the feature when the context is made, off the title thread; release old features through the deferred retire.

### 16. DLSS preset M for every mode
- What the code does: `fn preset() -> u32 { let value = std::env::var("LARP_DLSS_PRESET").ok(); parse_preset(value.as_deref()).unwrap_or_else(|v| { ... PRESET_M })` (dlss.rs:895-903); "Unset or blank is M" (907).
- Why it costs: the transformer preset's per-frame evaluate at 4K output is heavier than CNN presets [INFERENCE]; it is never measured here.
- Lines re-read: dlss.rs:884-908.
- How sure: the default is certain; the GPU cost difference is not in the code.
- Direction of a fix: measure the `CARD_UPSCALING` zone for M, K and a CNN preset and pick by measurement or per mode.

### 17. -Od shadow-cascade build on RTX 50xx with drivers 616-620
- What the code does: `if is_blackwell && driver_version.is_some_and(|v| (61600..62100).contains(&v)) { return if has_od { NvidiaShadowPolicy::UseOd ...` (shader_replace.rs:929-934), and `UseOd => ... od_variant?` (968-976); build.rs compiles that sidecar with `"-Od"` (apps/larp/build.rs:200-202).
- Why it costs: an unoptimised DXIL for a full-screen-cascade compute pass every frame; the driver recovers part of it.
- Lines re-read: shader_replace.rs:893-990; build.rs grep.
- How sure: applies only on that driver range (the user's GPU is Blackwell; the driver version is not known); the GPU cost difference is not measured.
- Direction of a fix: ship an `-O1`/reduced-unroll build that does not OOM, measured against -O3.

### 18. Overlay panels rasterized on the present thread
- What the code does: `record_one` (overlay.rs:998-1066) calls `raster(panel, look)`, `squeeze(...)`, a new `host.upload_buffer(...)` and `encode(&picture, texel, data, pitch as usize)` inside the present when the panel's number changed; for `Texel::Rgba16f`, `((c + 0.055) / 1.055).powf(2.4)` per channel per pixel (overlay.rs:567-598). The pipeline progress thread shows the top panel in play whenever a batch reaches `SHOWN_FROM: u64 = 10` (make.rs:1627, 1713-1716) and updates it every 250 ms.
- Why it costs: ms-scale single-thread work on the presenting thread up to 4 times a second while a panel shows — a periodic hitch.
- Lines re-read: overlay.rs:559-605, 995-1073; make.rs:1620-1733; host.rs:14387-14397.
- How sure: behaviour read; panel sizes and whether the swap chain is FP16 are not shown. Without a panel shown the present reads one atomic.
- Direction of a fix: rasterize on a worker (as the small panel already does) and hand over a finished upload; a 256-entry lookup table for the FP16 conversion.

### 19. Alias pool not packed on cards with a 10 GB budget or more
- What the code does: `figures().is_some_and(|f| *BY_BUDGET.get_or_init(|| f.budget < SHARE_UNDER))` with `const SHARE_UNDER: u64 = 10 << 30;` (cardmem.rs:262-282); with sharing off, `poolheap::texture`/`buffer` return None and each member gets its own memory.
- Why it costs: 685-1,169 MiB of VRAM beyond the packed layout (poolheap.rs:8-26), for the session; on a 24 GB card this is residency headroom rather than frame time.
- Lines re-read: cardmem.rs:254-288; poolheap.rs:1-43.
- How sure: certain (and deliberate: "Sharing saves memory and nothing else", cardmem.rs:259-260).
- Direction of a fix: share on every card, or decide by measured headroom.

## Only with a switch or in diagnostics builds
| title | where | which switch or build | cost when on | ids |
|---|---|---|---|---|
| Aftermath asks the driver for shader debug info and resource tracking, and names every host object | crates/larp-gpu/src/aftermath.rs:56-58, 244-259, 130-132 | `aftermath` feature + `LARP_AFTERMATH` | slower start-up (94,000 pipelines) and resource creation | 001-F12 |
| Barrier statistics take global mutexes per title barrier call; `NAMED` grows over the session | crates/larp-gpu/src/barriers.rs:632-639, 1248-1271, 1285-1292, 1477 | diagnostics build | lock contention between recording threads; memory growing with distinct texture addresses | 001-F13 |
| Ask-why bookkeeping per refresh unit under a global STATS mutex | crates/larp-gpu/src/askwhy.rs:368-446, 559-706 | diagnostics build + `LARP_ASK_WHY=1` | Vec allocations and a global lock per unit | 001-F14 |
| `capture::op` does two unconditional `CHECKED.swap`s on one global atomic per recorded operation (plus `probe_cells`, `note_target`) | crates/larp-gpu/src/capture.rs:92-104, 113-117, 458-471, 980-983 | diagnostics build | ~30,000-60,000 contended RMWs a frame ≈ 1-4 ms of title-thread time (slice estimate) | 003-F1 |
| A saved frame: the present waits for the GPU, a new 33 MB committed readback, half-size conversion byte by byte on the present thread, one OS thread per picture with a bitwise CRC | crates/larp-gpu/src/capture.rs:240-257, 340-411, 268-285, 286-326 | `LARP_CAPTURE` (every power-of-two frame; with `LARP_CAPTURE_WORLD` every 8th/16th frame) | up to a frame of lost overlap + ms of allocation + ~5-8 ms conversion per saved frame | 003-F2, 003-F3, 003-F4, 003-F10 |
| A failing `DeleteFileW` each time `listed`'s frame number changes | crates/larp-gpu/src/capture.rs:92-99 | `LARP_CAPTURE` | tens of µs per call, once per present (release) or several a frame (diagnostics) | 003-F5 |
| Captured frames' operations written with one unbuffered `WriteFile` per line under a global mutex | crates/larp-gpu/src/capture.rs:156-178 | diagnostics build + a captured frame | 10,000-20,000 syscalls ≈ 50-200 ms per captured frame | 003-F6 |
| A 512 MiB cell readback buffer (and an 8 MiB byte buffer) held after the first dump | crates/larp-gpu/src/capture.rs:952-954, 997-1025, 730-778 | diagnostics build + a dump (F7 key, `now` file, `LARP_DUMP_TARGETS`) | 512 MiB of system memory for the rest of the run | 003-F7 |
| Per-draw pixel probes in dumped frames: 96 one-texel copies and 4 barrier batches per draw | crates/larp-gpu/src/capture.rs:1035-1072 | diagnostics build + a dump | ~720,000 copies per dumped frame | 003-F8 |
| Target dumps: a GPU round trip per target and per-texel boxed-closure decode on the present thread | crates/larp-gpu/src/capture.rs:1139-1214, 1308-1502 | diagnostics build + a dump | thousands of serial GPU waits per dump | 003-F9 |
| Black-frame probe creates a committed readback buffer per present when not sent ahead | crates/larp-gpu/src/capture.rs:1530-1612, 1616-1638 | diagnostics build (`read_now` frames or timing on) | tens to hundreds of µs per present | 003-F11 |
| The frame-generation feature is made again whenever the upscaler's render size changes, on the present thread under `PRESENTING` | crates/larp-gpu/src/dlssfg.rs:2120-2157 | frame generation on (layer setting; off in the shipped configuration) | a feature creation (tens-hundreds of ms) per render-size change | 011-F1 |
| One `PRESENTING` lock held across Present, submission and NGX recording by the title's present thread and the pacer | crates/larp-gpu/src/dlssfg.rs:2051-2366, 2409-2466 | frame generation on | the title's present waits on the pacer's blocking `Present` | 011-F2 |
| Whole-texture copies of the frame's picture, overlay planes, depth and motion vectors (and MVFG's own history copies) every frame | crates/larp-gpu/src/dlssfg.rs:905-916, 1424-1442, 2170-2176; mvfg.rs:565-578 | frame generation on (MVFG for the history copies) | ~200-400 MB of traffic ≈ 0.2-0.45 ms GPU per title frame at 4K, 2x | 011-F3, 011-F5, 029-F2 |
| Frame generation adds 2 + `each` submissions per title frame | crates/larp-gpu/src/dlssfg.rs:1316-1383 | frame generation on | tens of µs CPU per submission | 011-F4 |
| Pacer timing on ms-rounded condvar timeouts; the 500 µs poll is ≥1 ms | crates/larp-gpu/src/dlssfg.rs:2438-2453 | frame generation on | 0-2 ms late per generated picture | 011-F6 |
| ~60 string-keyed NGX parameter writes per evaluation under the DLSS-wide lock | crates/larp-gpu/src/dlssfg.rs:1683-1747 | frame generation on (DLSS) | a few µs per generated frame | 011-F7 |
| Sleep-poll for our lists on turning off and before a resize | crates/larp-gpu/src/dlssfg.rs:1486-1492 | frame generation on | up to 2 s, on those events | 011-F9 |
| A late picture presented synchronously on the title's thread | crates/larp-gpu/src/dlssfg.rs:1468-1482 | frame generation on | an extra submission + Present when already late | 011-F10 |
| The kept picture created with an unneeded UAV flag | crates/larp-gpu/src/dlssfg.rs:1504-1515 | frame generation on | possibly less compression on copies | 011-F11 |
| MVFG redoes the motion pipeline per generated frame, a null UAV barrier after each of ~17 dispatches | crates/larp-gpu/src/mvfg.rs:532-563 | frame generation on with MVFG | ~86 full drains per title frame at 5x ≈ 0.2-0.5 ms GPU | 029-F1 |
| MVFG rewrites all 16 descriptors of every table every frame | crates/larp-gpu/src/mvfg.rs:489-518 | frame generation on with MVFG | up to 80 view creations per title frame | 029-F3 |
| nullviews: global mutexes and a formatted String per stage bind with null entries | crates/larp-gpu/src/nullviews.rs:254-330 | diagnostics build | allocation and contention per bind | 029-F4 |
| Ring save stalls the present thread on synchronous read-back of up to 2 GiB | crates/larp-gpu/src/passrec.rs:1432-1565 | diagnostics build + `LARP_RECORD` | hundreds of ms per flash save | 032-F1 |
| Whole-texture copies (depth included) per watched execution, up to 64 a frame | crates/larp-gpu/src/passrec.rs:831-990 | diagnostics build + `LARP_RECORD` | ~2 GB a frame at the cap ≈ 4-5 ms GPU; ~80 ms a frame across PCIe in toggle mode | 032-F2 |
| Two global barriers per recorded execution with fed-heap constants | crates/larp-gpu/src/passrec.rs:672-675, 1035-1043 | diagnostics build + `LARP_RECORD` | ~8 full drains a frame per watched program | 032-F3 |
| Flash detector reduces 36 full-width rows per present with per-texel division | crates/larp-gpu/src/passrec.rs:1976-2043 | diagnostics build + `LARP_RECORD_FLASH=1` | ~0.3-1 ms per present on the present thread | 032-F4 |
| Constant ranges read from title memory twice and concatenated again at the present | crates/larp-gpu/src/passrec.rs:1011-1014, 1076-1079, 1571-1593 | diagnostics build + `LARP_RECORD` | ~4 MiB copied and ~1,000 allocations a frame at the cap | 032-F5 |
| Per watched execution strings, `Exec` records and four global mutexes | crates/larp-gpu/src/passrec.rs:613-724, 1109-1123 | diagnostics build + `LARP_RECORD` | hundreds of µs a frame for a widely used program | 032-F6 |
| Every title clear recorded with two Strings while the recorder is on | crates/larp-gpu/src/passrec.rs:731-755 | diagnostics build + `LARP_RECORD` | an allocation and lock per clear | 032-F7 |
| Toggle mode builds index text and constant pack on the present thread every present; `dropped` grows for the toggle session | crates/larp-gpu/src/passrec.rs:1792-1809, 1598-1717 | diagnostics build + `LARP_RECORD` + F8 toggle | string building per present, growing scans | 032-F8 |
| Ring (2 GiB VRAM), toggle pool (1 GiB) and staging buffers held for the rest of the run | crates/larp-gpu/src/passrec.rs:529-535, 1741-1748, 1505-1512 | diagnostics build + `LARP_RECORD` | 2 GiB VRAM + 1 GiB system memory | 032-F9 |
| Writer thread polls every 4 ms forever and takes `ALLOC` | crates/larp-gpu/src/passrec.rs:1321-1345, 1355-1376 | diagnostics build + `LARP_RECORD` (after first save/toggle) | 250 wake-ups a second | 032-F10 |
| Quadratic lookup of a copy's chunk entry at each submission | crates/larp-gpu/src/passrec.rs:1084-1105 | diagnostics build + `LARP_RECORD` toggle | up to ~10^5 compares a frame on the submit thread | 032-F11 |
| Watch match per draw/dispatch | crates/larp-gpu/src/passrec.rs:195-209 | diagnostics build + `LARP_RECORD` | tens of µs a frame | 032-F12 |
| Pick watch maps without eviction, two global mutexes per watched draw | crates/larp-gpu/src/pickwatch.rs:112-114, 132-135, 155-171 | diagnostics build + `LARP_WATCH_PICKS` | growing map, string per changed pick | 032-F13 |
| A formatted String, a global mutex and a HashMap entry per dropped draw | crates/larp-gpu/src/pipeline.rs:654-701; pipeline/make.rs:370-409 | diagnostics build | allocation and contention per dropped draw | 033-F19, 037-F12 |
| Blobs retained in process up to 1 GiB, and a linear scan to replace one | crates/larp-gpu/src/pipeline/blobs.rs:119-162, 814-820 | only when the native adapter/driver identity is unavailable (`Scope::NativeWindows(None)`, blobs.rs:172, 210) | up to 1 GiB host memory for the run | 034-F4, 034-F5 |
| Non-watchdog path lets one frame be held up to 0.5 s + 4 s | crates/larp-gpu/src/pipeline/make.rs:617, 1099, 1168, 1177-1216, 1798-1812 | a title build whose watchdog heartbeat is unknown (`waits_for_all()` false), or `LARP_PIPELINE_WAIT_MS` | seconds per frame while pipelines are made | 037-F7 |
| PIX marker decoding allocates and rescans per marker | crates/larp-gpu/src/pix/format.rs:62-128, 142-347, 392-436; pix/wire.rs:153-188, 221-266, 341-391 | PIX attached, `LARP_PIX_MARKERS`, or a diagnostics build with TRACE | several allocations per marker on recording threads | 038-F5, 039-F10 |
| Queue PIX events copy names and re-emit scopes under a per-queue mutex | crates/larp-gpu/src/pix/events.rs:53-112 | marker forwarding on (PIX) | O(depth) extra markers per out-of-order end | 038-F6 |
| Every marker call checks TRACE and emits trace events | crates/larp-gpu/src/pix/mod.rs:160-216 | diagnostics build | decode + log line per marker with TRACE on | 038-F7 |
| Pool layout cubic in the worst case and heap creation of ~400 MB under the global STATE lock | crates/larp-gpu/src/poolheap.rs:305-411, 438-463 | `LARP_ALIAS_SHARE=1` or a card budget under 10 GB (`share_pool`, cardmem.rs:262-282) | ~9×10⁷ steps worst case + CreateHeap on a title thread at a frame reset | 039-F2, 039-F3 |
| 192 copies of every top level's instance list kept | crates/larp-gpu/src/rt.rs:3383-3390, 4177-4182 | diagnostics build | ~61 MB per top level, >100 MB with several | 046-F10 |

## Rejected or downgraded
| slice finding id | what it claimed | why it is wrong or smaller, with the lines that show it |
|---|---|---|
| 033-F4 | medium: a piece making blocks the title's thread up to 1 s when 256 MB of uploads wait | downgraded to low: `wait_for_room` waits only while `s.bytes > 0 && s.bytes + len > MOST` (pieces.rs:831-847), i.e. 256 MB pending between two submissions; nothing shows play reaching that, and the waiting thread is the title's creating/streaming thread, not shown to be one the frame waits on |
| 033-F13 | medium: every created pipeline queued at creation (~94,000 at start-up) | downgraded to low: start-up/load cost on BELOW_NORMAL workers (make.rs:1311-1357, 2083-2086 per slice); no per-frame cost in play. The module doc it notes as stale (pipeline.rs:6-8) is a documentation point |
| 034-F1 | medium: blob folders and stale entries never removed | downgraded to low: disk use across sessions and driver updates (blobs.rs:165-176); no frame, memory or in-session cost |
| 034-F2 | medium: every blob load copies and BLAKE3-hashes the whole blob (17 GB at a warm start) | downgraded to low: start-up only (part of the 43-47 s menu hold, make.rs:172-174); not frame time |
| 034-F3 | medium: writer queue unbounded, single below-normal writer, queued blobs in memory | downgraded to low: transient while a cold start compiles; `forget` drops each blob once written (blobs.rs:846-853, 867-872); peak (`queue_peak`) not shown; the 4.9 GB figure (blobs.rs:124-125) is the in-process retain mode, not this queue |
| 034-F4 | medium: blobs kept in process up to 1 GiB | moved to switch-only: only when the adapter/driver identity is unavailable (`Scope::NativeWindows(None) => None`, blobs.rs:172; warning at 210) |
| 035-F1 | medium: the shader store hashed three times each start | downgraded to low: start-up and the blob writer thread only (created.rs:316-326, 680-691, 1063-1065); no frame cost |
| 036-F1 | medium: ~4 KiB Debug description formatted per graphics pipeline creation | downgraded to low: start-up across 16 workers; in play it adds microseconds to a `make_here` that takes ~0.1 s or more (make.rs:764-767), so it does not change rank 1 |
| 036-F2 | medium: on-disk name hashes every stage's DXIL per creation | downgraded to low: as 036-F1; ~0.05-0.1 ms per creation is small next to the make it precedes |
| 045-F2 | medium, arithmetic "2,000 binds × 100 programs" | kept medium but the arithmetic is unsupported: `SAID` holds only programs that reached `walks_unbuilt` (rt.rs:1983-1991), whose number is not shown |
| 045-F5 | medium: `heap_structures` rebuilds the slot view per bind | downgraded to low: called only for stages whose replacement `.views` has a `heap` line (pipeline/host.rs:718; draw.rs:3392); 5 files in shaders/replace have one, and per call the work is O(heap slots showing structures) (rt.rs:1866-1935), which is small |
| 045-F1 | "~2 ms of GPU time per dispatch" | kept high, but the figure rests on an assumed 1 ns per serialized system-memory atomic; the code shows the atomics and the system-memory placement, not their cost (rank 2) |
| 047-F2 | "a contention-driven cliff that grows with play" | the growth with play is not shown by any code read; kept medium for the mechanism (watch.rs:1041-1045) |
| 032-F1, 032-F2 | high | apply only to diagnostics builds with `LARP_RECORD` (lib.rs:67-68, 124-125 per slice); listed under switch-only |
| 003-F1, 003-F2, 003-F4, 003-F6, 003-F7 | medium | diagnostics builds or `LARP_CAPTURE` only (capture.rs:112-113 `#[cfg(feature = "diagnostics")] pub(crate) fn op`; `folder()` needs `LARP_CAPTURE`); listed under switch-only |
| 011-F1, 011-F2, 011-F3, 029-F1, 029-F2 | medium | frame generation is off in the shipped configuration: `present` returns at once when `target.1 == 0 && generated_each() == 0` (dlssfg.rs:2046-2050); listed under switch-only |
| 046-F10 | medium | diagnostics build only (rt.rs:4177-4182 `#[cfg(feature = "diagnostics")]`); listed under switch-only |
| 037-F7 | low | not the path of this build: `waits_for_all()` is true where the heartbeat is known (make.rs:768-779; run.rs:68-69); listed under switch-only |

## Low findings
- Execute-indirect barrier entries widened to also block all later compute shading, whether or not a clamp follows | crates/larp-gpu/src/barriers.rs:719-730, 1034 | 001-F4
- Title texture-barrier sides widened (SHADER_RESOURCE → GENERIC_READ, +COPY_SOURCE/SYNC_COPY, NONE sync → ALL) | crates/larp-gpu/src/barriers.rs:224-255 | 001-F5
- Per texture-barrier entry: three mutexes, Arc clones, and first-use host-texture creation on the recording thread | crates/larp-gpu/src/barriers.rs:750-793, 1053-1055 | 001-F7
- `bracket` allocates two Vecs per call and enters with SYNC_ALL; `record_textures` QueryInterfaces per call | crates/larp-gpu/src/barriers.rs:313-346, 373-381 | 001-F8
- Each clamped indirect execution gets its own compute→indirect barrier | crates/larp-gpu/src/barriers.rs:938-941 | 001-F9
- Command-allocator bookkeeping per list (several mutexes, shared atomics); resets on the title's thread | crates/larp-gpu/src/allocators.rs:77-118, 156-231 | 001-F10
- Allocators of idle threads kept out of the pool; allocator memory never released (bounded) | crates/larp-gpu/src/allocators.rs:4-9, 105, 153-168 | 001-F11
- `cardmem::look` takes a global mutex per budget question; the first call of a frame queries DXGI under it | crates/larp-gpu/src/cardmem.rs:157-181 | 003-F12
- Copies go to PC memory once card use passes 4/5 of the budget (unlikely on a 24 GB card) | crates/larp-gpu/src/cardmem.rs:248-255 | 003-F13
- One process-wide NGX mutex serialises SR evaluate, FG evaluate, creates and releases | crates/larp-gpu/src/dlss.rs:746-751, 1723-1756 | 010-F2
- DLSS feature sized from the context's maximum render size, not the size rendered | crates/larp-gpu/src/dlss.rs:1446, 1675 | 010-F4
- Release builds keep diagnostics-only statistics on the dispatch path (`JITTER` mutex, `SIZES` stores) | crates/larp-gpu/src/dlss.rs:1608-1615 | 010-F5
- Two card-zone marks back to back per DLSS dispatch | crates/larp-gpu/src/dlss.rs:1720-1722 | 010-F6
- Settings-menu status builds strings and may query the FidelityFX runtime per draw of the menu | crates/larp-gpu/src/dlss.rs:216-248 | 010-F7
- `dlssfg::present` runs `wanted()` every present with FG off; `offered_by` clones or formats an error String where no generator is offered | crates/larp-gpu/src/dlssfg.rs:214-223, 328-334, 2046 | 011-F8
- Failed interface query formats the GUID and logs a warning on every call | crates/larp-gpu/src/object.rs:100-105 | 029-F5
- Shown panels re-read from an upload-heap buffer every present | crates/larp-gpu/src/overlay.rs:868-907, 1081-1096 | 029-F8
- Painted pictures: an RGB copy made and discarded; the painter run on the present thread | crates/larp-gpu/src/overlay.rs:630-637, 698-702 | 029-F9
- Per present while a panel shows: a Vec, window-size queries and a mutex-guarded pipeline lookup | crates/larp-gpu/src/overlay.rs:796-800, 977-981, 1001 | 029-F10
- Upload memory for pieces created per 32 MB (and per request over 8 MB) on the title's thread, never recycled | crates/larp-gpu/src/pieces.rs:545-625 | 033-F3
- A piece making can wait up to 1 s for a submission when 256 MB of uploads are pending | crates/larp-gpu/src/pieces.rs:831-847 | 033-F4
- Per making and fill: Vec allocations, a sort and four acquisitions of the STATE mutex | crates/larp-gpu/src/pieces.rs:340-349, 793-827, 883-915 | 033-F5
- Index by system copy: one hash entry per 64 KiB of every piece; first-fit scans linear | crates/larp-gpu/src/pieces.rs:479-487, 521-528, 628-635, 742-744 | 033-F6
- Every buffer creation outside the arena takes the pieces' mutex | crates/larp-gpu/src/pieces.rs:672-681 | 033-F7
- Each bind of a piece takes an RwLock read and clones a shared Arc | crates/larp-gpu/src/pieces.rs:935-951 | 033-F8
- Large piece buffers are never let go (256 MB each held where committed) | crates/larp-gpu/src/pieces.rs:359-367, 488-494 | 033-F9
- Overlapping buffer objects each get their own card copy and upload | crates/larp-gpu/src/pieces.rs:699-747 | 033-F10
- Fresh 4 MB chunk mappings make the copy queue wait for the graphics queue | crates/larp-gpu/src/pieces.rs:131-136, 498-510 | 033-F11
- `pipeline::bound` does an atomic swap on the pipeline's hot line on every set_pipeline (confirmed, pipeline.rs:563) | crates/larp-gpu/src/pipeline.rs:558-570 | 033-F12
- Every created pipeline queued for a host compile at creation (~94,000 at start-up); pipeline.rs:6-8 doc out of date | crates/larp-gpu/src/pipeline.rs:733-745; pipeline/make.rs:1311-1357 | 033-F13
- Programs decoded/parsed several times per translation, including on a shader-cache hit (`stores*` three decodes, `of_builder` re-parse, `rules_for`/`differs_by_diagnostics`, concatenated key input) | crates/larp-gpu/src/pipeline.rs:340-352, 400-526; shader_cache.rs:117-131, 193, 200-207 | 033-F14, 047-F5
- BLAKE3 of every stage under a global mutex per pipeline creation | crates/larp-gpu/src/pipeline.rs:95-117, 715-723 | 033-F15
- Shader containers/translations (`SHADERS`) and every `Pending` (`SHARED`) kept for the whole run, including released pipelines | crates/larp-gpu/src/pipeline.rs:74-79, 100-117; pipeline/make.rs:1281-1287 | 033-F16, 037-F11
- An env-var read per translation (`LARP_SHADER_SAVE`) | crates/larp-gpu/src/pipeline.rs:166-174 | 033-F17
- The quad-mask pixel stage rebuilt per pipeline, not per vertex program | crates/larp-gpu/src/pipeline.rs:357-383 | 033-F18
- Blob folders and superseded entries never removed (disk growth across driver updates/translator changes) | crates/larp-gpu/src/pipeline/blobs.rs:165-176 | 034-F1
- Every blob load reads into a Vec, copies into an Arc and BLAKE3-hashes it (17 GB at a warm start) | crates/larp-gpu/src/pipeline/blobs.rs:550-571 | 034-F2
- Blob writer queue unbounded behind one below-normal writer; queued blobs held in memory | crates/larp-gpu/src/pipeline/blobs.rs:814-833, 856-891 | 034-F3
- A title thread that makes a pipeline also pays the disk read, GetCachedBlob, the copy and the queueing | crates/larp-gpu/src/pipeline/blobs.rs:696-703, 770-787 | 034-F6
- Per creation: label String clones/formats and the global `CALLS`/`TRAIL` mutexes | crates/larp-gpu/src/pipeline/blobs.rs:371-405, 717-723, 763-769; pipeline/host.rs:645-648, 884, 891, 948, 955, 1065, 1082 | 034-F7, 036-F9
- The on-disk name hashes the root signature, every stage's DXIL and the state string per creation (twice with the rectangle fallback) | crates/larp-gpu/src/pipeline/blobs.rs:430-437; pipeline/host.rs:852-862, 926, 1014-1017, 1041 | 034-F8, 036-F2
- Each entry write: ~6 file-system calls and a second full hash on the one writer | crates/larp-gpu/src/pipeline/blobs.rs:895-926 | 034-F9
- Warm-up stats each graphics pipeline's file twice | crates/larp-gpu/src/pipeline/blobs.rs:180-187, 697 | 034-F10
- Writer channel sender wrapped in a global Mutex, held with `pending` | crates/larp-gpu/src/pipeline/blobs.rs:857, 888-890 | 034-F11
- Count line formatted eagerly whatever the log level | crates/larp-gpu/src/pipeline/blobs.rs:960-1001 | 034-F12
- End of title polls up to 2 s in 10 ms sleeps | crates/larp-gpu/src/pipeline/blobs.rs:950-956 | 034-F13
- The shader store BLAKE3-hashed three times each start; a save without a seed re-keys and re-hashes everything | crates/larp-gpu/src/pipeline/created.rs:263-351, 645-691, 743-749, 1063-1065 | 035-F1, 035-F6
- The listed read keeps the whole store in memory while copying each container | crates/larp-gpu/src/pipeline/created.rs:1063-1084 | 035-F2
- Per pipeline creation: small allocations and copies building the record, even with no cache folder | crates/larp-gpu/src/pipeline/created.rs:99-171 | 035-F3
- One global `NOTED` mutex shared by creating threads, draws' first-use notes and the writer | crates/larp-gpu/src/pipeline/created.rs:174-225 | 035-F4
- Each save fsyncs on the blob writer thread; warm manifest saves rewrite, sort and fsync the whole file, copying the map under the lock the workers use | crates/larp-gpu/src/pipeline/created.rs:472-484; pipeline/manifest.rs:258-331 | 035-F5, 038-F1
- Per-state dedup map SipHashes each record's whole raw state | crates/larp-gpu/src/pipeline/created.rs:776-786 | 035-F7
- All keys kept as hex Strings, each twice, for the whole run | crates/larp-gpu/src/pipeline/created.rs:150-159, 232-243, 595 | 035-F8
- The graphics state's ~4 KiB Debug description formatted per creation (for the key and again for the blob name) | crates/larp-gpu/src/pipeline/host.rs:284-313, 923; pipeline/make.rs:84-87, 331-342, 1274-1276 | 036-F1, 037-F10
- Root signature rebuilt, serialized, copied and hash-looked-up per creation; static sampler places under a global mutex with a linear scan | crates/larp-gpu/src/pipeline/host.rs:699-842, 1374-1457; pipeline/samplers.rs:105-129 | 036-F3, 038-F4
- The `state` summary String formatted and kept per graphics pipeline in release, where nothing reads it | crates/larp-gpu/src/pipeline/host.rs:571-574, 1090-1117 | 036-F5
- The binding plan built and stored per pipeline and stage instead of per translation | crates/larp-gpu/src/pipeline/host.rs:453-538, 720 | 036-F6
- Root signatures declare everything volatile, deny no stages, and turn root UAVs into one-view tables | crates/larp-gpu/src/pipeline/host.rs:765-811, 1380-1396 | 036-F7
- A rectangle geometry stage generated per pipeline and run on every rectangle draw | crates/larp-gpu/src/pipeline/host.rs:971-990 | 036-F8
- The global QUEUE mutex taken on every draw while a quad-mask variant is being made | crates/larp-gpu/src/pipeline/make.rs:643-657, 1895-1916 | 037-F4
- One global condvar `notify_all` per pipeline made wakes every waiting title thread | crates/larp-gpu/src/pipeline/make.rs:152-154, 246-248, 265-269, 614, 889-893, 1256-1270 | 037-F5
- `K32GetPerformanceInfo` can run on a title thread every 64th kept pipeline | crates/larp-gpu/src/pipeline/make.rs:257-258, 446-464, 569-584, 1378-1381 | 037-F6
- Start-up hold polls with sleeps and waits a fixed 3 s after the queue empties | crates/larp-gpu/src/pipeline/make.rs:1563, 1590-1592, 1637-1638, 1663-1667 | 037-F8
- Two background threads wake every 250/500 ms for the whole run | crates/larp-gpu/src/pipeline/make.rs:1040-1071, 1628-1638 | 037-F9
- Every pipeline creation takes the manifest mutex several times and allocates a hex String | crates/larp-gpu/src/pipeline/manifest.rs:192-235 | 038-F2
- Start-up manifest load hashes the whole executable on one thread before listed pipelines are queued | crates/larp-gpu/src/pipeline/manifest.rs:147-185, 484-489 | 038-F3
- Each ResolveQueryData allocates a Vec of fixed-stride answer addresses and queues n deferred writes | crates/larp-gpu/src/query.rs:144-156 | 039-F4
- Nested queries: one host query per segment, one deferred add per (open query × segment) | crates/larp-gpu/src/query.rs:279-305, 420-492 | 039-F5
- A per-list mutex per draw while a title query is open | crates/larp-gpu/src/query.rs:497-509 | 039-F6
- Query chunks (heap + committed readback) created lazily on the recording thread and kept per list | crates/larp-gpu/src/query.rs:308-323, 370-417 | 039-F7
- Each present redraws every plane as a full-screen pass into the back buffer (~0.05-0.1 ms GPU per plane) | crates/larp-gpu/src/planes.rs:35-87, 350-422 | 039-F8
- Per present per plane: GetClientRect, a mutex scan, SRV/RTV creation, heap rebind | crates/larp-gpu/src/planes.rs:232-236, 333-340, 359-381 | 039-F9
- CPU rectangle-list expansion on the submitting thread per fallback rectangle draw | crates/larp-gpu/src/primitive.rs:24-50 | 039-F11
- `structure()` boxes and holds two Arcs per bind under list mutexes, without de-duplication | crates/larp-gpu/src/rt.rs:1214-1258 | 045-F4
- `heap_structures` rebuilds the slot registry's view on every bind (5 replacement programs) | crates/larp-gpu/src/rt.rs:1866-1935 | 045-F5
- Every build re-runs the driver's prebuild and clones its geometry list | crates/larp-gpu/src/rt.rs:2484-2499 | 045-F8
- `title_scratch` is quadratic in the batch size | crates/larp-gpu/src/rt.rs:2145 | 045-F9
- The structure map's write lock held across recording (copies) and across each job's allocation and bookkeeping (builds) | crates/larp-gpu/src/rt.rs:2271-2347, 3215-3218, 3248-3421 | 045-F10, 046-F8
- First-fit free lists scan linearly; slab buffer creation under `SLABS` | crates/larp-gpu/src/rt.rs:360-367, 1330-1361 | 045-F11
- Partly used slabs and every lease seen by a top level are held | crates/larp-gpu/src/rt.rs:1021-1023, 1105-1119, 1364-1384 | 045-F12
- `size_copied` locks a global mutex for every 8-byte buffer copy, without checking `made()` first (confirmed, rt.rs:915-921) | crates/larp-gpu/src/rt.rs:915-926 | 045-F13
- Placing a build or copy calls the title's arena functions and makes a fresh `Arc<Span>` each time | crates/larp-gpu/src/rt.rs:1605-1661 | 045-F14
- Top-level builds in place scan every heap slot | crates/larp-gpu/src/rt.rs:1789-1808 | 045-F15
- Host ray tracing set up on the title's thread at its first builder call (5 FXC compiles, a list run, possibly 512 MiB committed) | crates/larp-gpu/src/rt.rs:200-296, 520-553 | 045-F16
- Back-to-back and unconditional global UAV barriers around the builds (confirmed: rt.rs:3475, 3521-3524, 3571) | crates/larp-gpu/src/rt.rs:3446-3451, 3475, 3520-3525, 3570-3571 | 046-F3
- Pipeline re-bound and pool UAV barrier per top level; the title's compute state invalidated after every call with passes | crates/larp-gpu/src/rt.rs:2942-2945, 3138, 3158 | 046-F6
- The thread-local copies list loses its capacity every call; copy ranges not deduplicated | crates/larp-gpu/src/rt.rs:2932-2940 | 046-F7
- Prebuild answers allocate and take a global mutex per call | crates/larp-gpu/src/rt.rs:2694-2715 | 046-F11
- Layer compute passes reload dispatch-uniform data per lane and copy with scalar dwords | crates/larp-gpu/src/rt.rs:3893-3895, 3935-3937, 4027-4041, 4106-4111 | 046-F12
- Quantised-geometry header read and thrown away | crates/larp-gpu/src/rt.rs:2781-2783 | 046-F13
- Kernel-fallback counters are always-on shared atomics | crates/larp-gpu/src/safecopy.rs:123-130 | 047-F3
- One file per shader-cache entry: a stat, open and read per shader at start-up | crates/larp-gpu/src/shader_cache.rs:200-207 | 047-F6
- A shader-cache miss writes the entry, then reads it back and decodes it | crates/larp-gpu/src/shader_cache.rs:152-157, 200-221 | 047-F7
- `shader_replace::heap_structures` takes a global mutex per stage of every pipeline made | crates/larp-gpu/src/shader_replace.rs:1200-1206 | 047-F9
- `apply` clones the translation's DXIL only to overwrite it, and hashes the replacement for the log | crates/larp-gpu/src/shader_replace.rs:861-862, 946, 1024-1025, 1051-1064 | 047-F10
- The replacement folder read twice in full at start-up | crates/larp-gpu/src/shader_replace.rs:214-240, 292-296, 477-481, 511-529 | 047-F11

## Shortcuts in this area
- crates/larp-gpu/src/pipeline.rs:12 | "shortcut: only vertex plus pixel pipelines from streams and compute pipelines get host pipelines; mesh, tessellation and geometry stages, and the plain graphics description, keep their containers only. The 32-byte packet after the header stays zero: titles only copy it inline, which our null command-list limits keep from running." | narrows behaviour only
- crates/larp-gpu/src/pipeline.rs:797 | "shortcut: the extensions (console shader settings) are ignored, as is the rest of the description." | narrows behaviour only
- crates/larp-gpu/src/primitive.rs:8 | "shortcut: the fourth vertex is computed from vertex inputs, not from vertex shader outputs as the hardware does; that is the same for vertex shaders linear in their inputs (blits, 2D quads). Inputs in formats [`components`] does not know keep the first vertex's value, and so do components past the end of the vertex (an element that reaches into the next one, which the layout allows)." | narrows behaviour only

## Measured-cost comments in this area
- crates/larp-gpu/src/capture.rs:45-48: "the title records a frame's lists up to a whole present ahead of the one that shows them (of the 142 lists a world frame sent between two presents, 93 were recorded before the first)"
- crates/larp-gpu/src/capture.rs:264-267: "The rows are taken here; the picture is compressed and written by a thread of its own (on the submitting thread that was 18% of its time with every 8th frame saved: a run's profile)."
- crates/larp-gpu/src/cardmem.rs:5-9: "…frames take seconds until the device is removed (two release runs on a card with a budget of 7.1 GB, as a Series S: 11.8 and 13.6 GB in use at the removal)."
- crates/larp-gpu/src/cardmem.rs:32-35: "that budget stepped down while the world ran had the title retry refused loads tens of thousands of times a frame and shed slowly, so nothing here moves it"
- crates/larp-gpu/src/cardmem.rs:279-281: "as a Series S, with a host copy each, the layer held 9.4 to 9.7 GB on the card. (The system's budget is under the card's size: a card of 10 GB has about 9.)"
- crates/larp-gpu/src/passrec.rs:887-888: "A depth texture is copied whole (the crop cannot take a box of one): tens of megabytes a copy, left out with `LARP_RECORD_DEPTH=0`." (a size, not a profile)
- crates/larp-gpu/src/passrec.rs:1352-1354: "A file for each copy is some two hundred files a frame, and under Proton the writer makes a few hundred a second: the pool then stood full and ten frames in eleven were dropped."
- crates/larp-gpu/src/pieces.rs:42-43: "a drive as a Series S had 611 MB of pieces in four large buffers, 1,024 MB."
- crates/larp-gpu/src/pipeline.rs:7-8: "The title creates some 60,000 pipelines in its first 20 seconds and draws with a few dozen (decision 0007, step 3)."
- crates/larp-gpu/src/pipeline/blobs.rs:10-14: "The host's pipeline library, which this replaced, is written whole at every save: 5.35 GB with the pipelines of earlier translations in it, over 79 s under Proton, and a run that ended before a save did lost all it had compiled (two runs compiled the same 2,500 one after the other)."
- crates/larp-gpu/src/pipeline/blobs.rs:124-125: "Unbounded, a run of 94,000 pipelines kept 4.9 GB of blobs it would mostly never read again."
- crates/larp-gpu/src/pipeline/blobs.rs:252-255: "In one folder, 818 compute pipelines of one run were refused the blobs an earlier run of another interface key had written under their names, and compiled for 5 s each at the load."
- crates/larp-gpu/src/pipeline/blobs.rs:326-335: "Its own cache on an NVIDIA card holds shader module identifiers only (2,407 entries of 200 bytes in one) ... with this option, 4.2 MB and each load 1-23 ms."
- crates/larp-gpu/src/pipeline/blobs/tests.rs:146-148: "the writer is one thread below normal priority behind every test's entries, which a loaded runner has taken more than 5 s to reach"
- crates/larp-gpu/src/pipeline/created.rs:5-15: "The title creates its whole set while it loads, the same in every run: some 60,000 in its first seconds … Compiled anew the second batch takes minutes (3.5 of them on 32 threads) and the title gives it 23 seconds; with this list they are compiled while the menu shows."
- crates/larp-gpu/src/pipeline/created.rs:770-774: "Both decoding and formatting run once per distinct render state (~1.6k states across ~81k graphics pipelines) … (so cold-start unshared `GraphicsState`s never retain ~4 KiB each)."
- crates/larp-gpu/src/pipeline/host.rs:852-853: "(a stage's DXIL runs to hundreds of kilobytes)" (a size, not a timing)
- crates/larp-gpu/src/pipeline/make.rs:7-10: "(one run: 1,050 first uses in 19 minutes of driving, 809 made by title threads)"
- crates/larp-gpu/src/pipeline/make.rs:20-23: "…each of the 95,000 held its own cache of the driver's code and its SPIR-V in the host's memory for the whole run (11.7 GB resident in one run, the size of the blobs on disk)"
- crates/larp-gpu/src/pipeline/make.rs:172-174: "102,687 in 43 to 47 s of the menu's hold (two runs: 17 GB of blobs read)."
- crates/larp-gpu/src/pipeline/make.rs:413: "The resident gameplay run reached about 65 GiB of process private commit."
- crates/larp-gpu/src/pipeline/make.rs:717-719: "a graphics compile of up to 2.7 s in one run at sea with the whole frame held."
- crates/larp-gpu/src/pipeline/make.rs:764-767: "A warm run's late pipeline is rare (18 first drops in all of it) and costs one load or compile (a tenth of a second mostly; graphics ones are made on the waiting thread)"
- crates/larp-gpu/src/pipeline/make.rs:793-795: "a pipeline's first use then takes a third of a second to a second with no title thread in [`wait_for`], and the world's first frame outlasts the watchdog's 30 seconds"
- crates/larp-gpu/src/pipeline/make.rs:849-851: "in one cold run a thread that waited hid the title's next dispatch, so one pipeline was made at a time (240 compute pipelines, one or two in flight, 7 of the 8 workers idle)."
- crates/larp-gpu/src/pipeline/make.rs:1036-1039: "(2.3 s with every pipeline loaded from its blob in one run; with the blobs refused and compiled anew, 88 s in another, and three more were ended by the watchdog 30 s into it"
- crates/larp-gpu/src/pipeline/make.rs:1087-1092: "At world entry in one cold run 753 pipelines' lasting work and 562 others were dropped in one frame; ... (CS_ComputeImposterTransform: 16,294 dispatches dropped over 54 frames), and 15 of the 17 waits were lost, at 4 s a frame, until the 60 s the run had were gone."
- crates/larp-gpu/src/pipeline/make.rs:1093-1094: "it waited behind the 1,145 asked for before it, which a 4 s wait cannot outlast."
- crates/larp-gpu/src/pipeline/make.rs:1115-1122: "…its pipeline was made 0.8 s after its first bind, the driver's part in 11 ms. Graphics pipelines took a driver at most 2.1 s in those runs (90% under 0.45 s); compute pipelines up to 14 s (90% under 2.6 s)"
- crates/larp-gpu/src/pipeline/make.rs:1319-1320: "the world's first frames make them again at their draws (139 in the first second of one run, a 1.6 s frame)."
- crates/larp-gpu/src/pipeline/make.rs:1363-1364: "the world's first second made 139 at their draws in one run"
- crates/larp-gpu/src/pipeline/make.rs:1471-1472: "waits for it to be compiled on the draw thread, 0.3-1.8 s each (83 of one run's 93 in-play compiles)"
- crates/larp-gpu/src/pipeline/make.rs:1553-1554: "the menu's own first batch is created within 4 s of the first creation (58,003 graphics pipelines)"
- crates/larp-gpu/src/pipeline/make.rs:1577-1582: "create the title's second batch, some 23,500 pipelines ... the world started 23 s later with the batch still being made."
- crates/larp-gpu/src/pipeline/make.rs:1760-1763: "each of the title's five recording threads began its first wait of a frame with nothing counted yet and waited the whole half second, 2.5 s of waiting in every frame in which pipelines were being made (several runs: \"2504 ms waiting for pipelines\" in each such frame)."
- crates/larp-gpu/src/pipeline/make.rs:1835-1836: "largest shaders first took a quarter longer, 2,164 s against 1,731 s for the whole set made anew."
- crates/larp-gpu/src/pipeline/make.rs:1933-1939: "the 176 compute pipelines over 0.2 s that one run made one or two at a time took 344 s there, 427 s with eight in flight (1.24 times as long each) and 710 s with 24 ... Offline, 32 threads made the 83,579 listed pipelines anew in 253 s."
- crates/larp-gpu/src/pipeline/make.rs:1986: "concurrent D3D12 driver compiles (~400–600 MB working set each)"
- crates/larp-gpu/src/pipeline/make.rs:1989-1992: "8 workers 2,104 s and 9.9 GB private at most, 9 workers 1,854 s and 9.5 GB, 12 workers 1,723 s and 11.5 GB with 13 GB of the PC's memory still free."
- crates/larp-gpu/src/pipeline/make.rs:2523: "With a fixed wait of 10 s a run of 12 workers left 5,722 of 74,632 blobs unwritten."
- crates/larp-gpu/src/pipeline/samplers.rs:12-14: "Measured on an RTX 5080, driver 617.42: a compute pipeline loaded from its blob read 0.800 for 0.500 …" (a correctness measurement, not a cost)
- crates/larp-gpu/src/poolheap.rs:8: "A drive as a Series S had 1,739 MiB of addresses over 360 MiB of pages."
- crates/larp-gpu/src/poolheap.rs:9-11: "…1,072 MiB for the 530 resources used in one run, 1,645 for all 644."
- crates/larp-gpu/src/poolheap.rs:25-26: "…which came to 387 MiB for those 530 resources and 476 for the 644."
- crates/larp-gpu/src/rt.rs:124-125: "Not measured: the triangles alive (a copy is 36 bytes a triangle). Host structures were 144.1 MB in one run and 229.4 MB in another."
- crates/larp-gpu/src/rt.rs:1264-1265: "Not measured: the sizes of the prebuilt structures alive (the report gives their bytes against the slabs')."
- crates/larp-gpu/src/rt.rs:4174-4176: "…about 65 frames in one run (a report every 5 s at 13 frames a second), one build of a top level a frame."
- crates/larp-gpu/src/safecopy.rs:8-10: "That is a system call per range: 19,592 a frame in the refresh phase of one run, 75.9 ms with their bytes, and under Wine each one also takes the lock over the process's memory map."
- (no figures) crates/larp-gpu/src/object.rs:518-586 and crates/larp-gpu/src/rt.rs:2993-3031 are `#[ignore]` benchmarks that state no figures.

## Themes and unknowns
- **The title's own threads do the layer's slow work.** Pipeline making (rank 1, with the per-creation formatting, hashing and root-signature work of 036/034/037 riding on it), DLSS feature creation (rank 15), RT build-call buffer creation (rank 11), piece buffer/heap creation under a shared lock (rank 14), host-RT setup (045-F16), query chunks (039-F7), first-use host textures (001-F7) and overlay rasterization (rank 18) all run on threads the frame waits on. Rank 1 is the strongest candidate for "choppy" play: it is unbounded for this build and its frequency rises whenever play reaches pipelines not drawn in an earlier run.
- **Global locks on per-operation paths.** safecopy's SPANS/VIEWS/GUARDS (rank 3, and rank 10 multiplies it per BVH field), `walks_*` SAID (rank 8), the per-list pipeline-name set (rank 7), pieces' STATE (rank 14), RT's MAP/LIVE/SLOTS (045-F6, 045-F10, 045-F13, 046-F8), NGX's LOCK (010-F2). Each is cheap uncontended; together they serialize recording threads.
- **Diagnostics-only work left in release.** The RT counters (rank 2) are the expensive case (GPU atomics to system memory); `dlss.rs` statistics (010-F5), the `state` string (036-F5), `NOT_IN_PLACE` counters (047-F3) and the pipeline-name set (rank 7) are the cheap ones.
- **Full-drain barriers** (rank 4, 001-F4/F5/F9, 046-F3/F6): the layer replaces the title's scoped ordering with SYNC_ALL globals at several sites.
- **Growth over a session.** Resident pipelines (rank 5: every first use is kept, and the drawn list loads more each run), `SHADERS`/`SHARED` (033-F16/037-F11), the walks SAID list (rank 8). None of the code read grows without bound per frame; the area offers the resident-pipeline set and the safecopy contention as plausible parts of "falls further after playtime", but neither is shown to cause the late decline.
- **Unknowns and what would settle them:** the per-frame counts of on-card copies, 0x420 syncs, depth+UAV twin transitions, bottom levels alive and changed, geometries and triangles built, and reads taking safecopy's locked path — all printed by the diagnostics reports (barriers.rs:1480-1620, rt.rs:4811-5134, safecopy `step_read`); a GPU timing of the six RT replacements with `rt_count` compiled out (rank 2); the user's NVIDIA driver version (rank 17); DLSS evaluate time with presets M vs K vs CNN (rank 16); how often the title performs a frame reset (rank 15); in-play first-use events on a warm run (the "pipeline: a draw or dispatch ..." episode lines, make.rs:907-935); and the size of `drawn-pipelines.txt` on the user's machine (rank 5).
