# Area: app-game-loader-core-config-tools

## Reports read
| slice id | lines of the report | findings in it |
|---|---|---|
| larp-app-001 | 201 (1-201) | 15 (F1-F15) |
| larp-app-002 | 112 (1-112) | 7 (F1-F7) |
| larp-app-003 | 144 (1-144) | 11 (F1-F11) |
| larp-app-004 | 98 (1-98) | 6 (F1-F6) |
| larp-app-005 | 124 (1-124) | 9 (F1-F9) |
| larp-game-001 | 85 (1-85) | 4 (F1-F4) |
| larp-game-002 | 59 (1-59) | 3 (F1-F3) |
| larp-game-003 | 84 (1-84) | 5 (F1-F5) |
| larp-loader-001 | 175 (1-175) | 13 (F1-F13) |
| larp-loader-002 | 163 (1-163) | 12 (F1-F12) |
| larp-loader-003 | 75 (1-75) | 5 (F1-F5) |
| larp-core-001 | 75 (1-75) | 4 (F1-F4) |
| larp-pe-001 | 46 (1-46) | 2 (F1-F2) |
| larp-pipeline-001 | 65 (1-65) | 4 (F1-F4) |
| larp-tracy-001 | 72 (1-72) | 4 (F1-F4) |
| config-001 | 106 (1-106) | 6 (F1-F6) |
| config-002 | 86 (1-86) | 4 (F1-F4) |
| tools-001 | 144 (1-144) | 9 (F1-F9) |

Total: 123 slice findings, merged below into 21 ranked entries, 8 switch/diagnostics-only entries and the low list.

Premises checked for the whole area:
- The heap-event detours are live in the shipped program. `apps/larp/src/run.rs:281` calls `crate::heap_events::heap_events(&hash, image.base())` unconditionally; it ends with `heapfeed::hooked();` (`apps/larp/src/heap_events.rs:1571`), and `heapfeed::on()` is `HOOKED.load(Ordering::Relaxed) && !NOT_FED.load(Ordering::Acquire)` (`crates/larp-gpu/src/heapfeed.rs:123-125`). So every `if !heapfeed::on()` early-out in heap_events.rs is passed in play (unless the build's table is missing, which logs a warning).
- The added recording threads are the default: `asked` returns `(most > BUILT).then_some(most)` when `LARP_SUBRENDER_WORKERS` is unset (`apps/larp/src/subrender.rs:632-635`), and `recording_threads` is called unconditionally at `apps/larp/src/run.rs:243`.
- The package launcher described in the brief sets only LARP_CACHE_DIR, LARP_DATA_DIR, LARP_FRAME_RATE, LARP_DLSS_PATH, LARP_FSR_PATH, LARP_DS_TRIGGERS, LARP_PROMPTS, LARP_TRAINER. The repository's `docs/launchers/*.bat` set more (`LARP_PRELOAD_THREADS=high`, `LARP_DISPLAY_MODE=borderless`) and pipe stderr through PowerShell, so they are not that launcher; findings that hang on them are marked accordingly.
- The console-instruction emulation (larp-loader-001) runs only on a host CPU that lacks `clzero`/`monitorx`/`mwaitx`/`rdpru`/SSE4a (Intel). The brief names an RTX 5090 laptop but not its CPU; RTX 5090 laptops ship with Intel Core Ultra HX or AMD Ryzen HX parts. Every loader-001 finding below carries that condition.

## Ranked findings that apply to the shipped program
| rank | title | where (path:lines) | runs | estimated cost at the scale above, with the arithmetic | kind | verdict | slice finding ids |
|---|---|---|---|---|---|---|---|
| 1 | Heap-event detours announce each small range with its own locked `heapfeed::written` call (draw records, material blocks, per-LOD instance lists); none is batched and the top-down draw records cannot coalesce | apps/larp/src/heap_events.rs:1208-1226, 1073-1113, 1425-1486; callee crates/larp-gpu/src/heapfeed.rs:637-711, 348-383 | per drawpacket build (~per draw), per first bind of a rewritten material block, per CPU-path entity × LOD per view | ~7,500 draw records × ~150-300 ns (FEED mutex, two `Instant` reads, three shared `COUNTS` atomics, staging cut, 92-byte copy into WC memory) ≈ 1.1-2.3 ms of title-thread CPU a frame, serialised on one process-wide lock; plus up to ~7,500 separate 92-byte copy-queue copies (a large share of the ~12,000 measured), since descending addresses fail `prev.at + prev.len == next.at`. F2/F6 add hundreds to thousands more locked calls (counts not shown) | frame time on the CPU; stall (lock convoy on recording/job threads) | confirmed (code); per-frame counts of drawpacket builds, stamp-0 binds and entities×LODs inferred, not shown | larp-app-001-F1, larp-app-001-F2, larp-app-001-F6 |
| 2 | Console-only instructions (`clzero` loops, lone `clzero`, `rdpru`, `rdpid`, SSE4a, some `clwb`) trap on every execution; no site is rewritten | crates/larp-loader/src/console_insn.rs:498-534, 544-598; crates/larp-loader/src/crash.rs:364-397 | every execution by title code, "all through a frame" (console_insn.rs:13-14) | ~1 µs+ per exception (crash.rs:237); each 500 zeroing-loop runs a frame = 0.5 ms of title-thread time; a lone `clzero` zeroing 1 MiB = 16,384 exceptions ≈ 16 ms. Exception rate per frame not shown | frame time on the CPU | confirmed, but only on a host CPU without these instructions (Intel); the rate is not in the code (`EMULATED` debug line gives it) | larp-loader-001-F1, larp-loader-001-F3, larp-loader-001-F6, larp-loader-001-F7 |
| 3 | The writable-region cache behind clzero emulation forgets a region every 4,096 answers and holds 4 regions per thread; each miss is a `VirtualQuery` the code says takes milliseconds | crates/larp-loader/src/console_insn.rs:53-55, 397-434, 722-746 | per clzero exception not served by the thread's 4 cached regions, and every 4,096th answer per region | per console_insn.rs:17-19 a `VirtualQuery` "takes milliseconds in the title's large heaps": a thread with ~1,000 zeroing exceptions a frame pays one every ~4 frames per region (a periodic ms hitch), and a thread rotating over ≥5 regions pays it per exception | stall or hitch (title threads) | confirmed, but only on Intel hosts; query rate not shown (`QUERIES`/`memory_queries` debug line gives it) | larp-loader-001-F2 |
| 4 | CPU sampler view images and their layout objects are kept for the process; each refill after a teardown adds another full level image | apps/larp/src/mips.rs:2082, 2085-2088, 2196-2199 | per CPU sampler view fill (8 views), i.e. after each world teardown that clears them | each teardown + refill leaks the eight views' level images (sizes not shown; a 4096² BC7 level is 16 MB) plus eight ~80-byte layouts; no bound over a session | growth over a session; memory | confirmed, but rarer: growth happens per world teardown/refill, not per frame; image sizes not shown | larp-app-003-F1, larp-app-003-F5 |
| 5 | Whole ring members (per-view record writer ring, ring 14AB1A5A8+0x10, rec64 ring, RT instance rings) go up at each write-lock close, whatever the CPU wrote | crates/larp-game/src/hooks.rs:202-247; crates/larp-gpu/src/wcheap.rs:52-64 | per write-lock close, about once a frame per member (hooks.rs:223-229) | 6,976×164 B + 128×1,472 B + 24,000×64 B ≈ 1.14 + 0.19 + 1.54 = 2.87 MB a frame (+ RT instance rings) ≈ 0.29 ms of CPU copy at 10 GB/s plus copy-queue time; the per-view ring is sent whole though only "records below the count" are live | frame time on the CPU; GPU copy time | confirmed (documented behaviour); lock count per frame inferred | larp-game-001-F1 |
| 6 | At each flip the unannounced bottom-up ranges of frame heaps 1-3 are memcpy'd into upload memory inside the FEED lock on the update thread | apps/larp/src/heap_events.rs:240-256; crates/larp-gpu/src/heapfeed.rs:391-409 | per frame | ~1 ms of lock hold per 10 MB copied (10 GB/s into WC memory); every announcer (rank 1) waits meanwhile; range sizes not shown | stall or hitch (update thread, lock waiters) | confirmed; sizes not shown | larp-app-001-F5 |
| 7 | Retired transient pages go up whole at the graphics enqueue and again at their release | apps/larp/src/heap_events.rs:432-456, 459-483 | per graphics enqueue (~213 lists a frame) and per released page | each retired page crosses twice, whole (page size `g_transient_page_size` not shown); memcpy under FEED on the kicking thread | frame time on the CPU; GPU copy time | confirmed (doc comment at 425-428: "Its release later sends it again"); bytes not shown | larp-app-001-F4 |
| 8 | Adding recording threads (the default) switches the title's async compute off | apps/larp/src/subrender.rs:828, 692; crates/larp-game/src/subrender.rs:184-185, 247 | start-up; effect every frame | all async compute is serialised into the graphics stream; lengthens the GPU frame by up to the overlap it had; amount not shown | GPU time | confirmed; GPU cost cannot be told from the code | larp-app-005-F2, larp-game-003-F2 |
| 9 | Texture state records' added slots (5-7) go through a global `RwLock<HashMap>` (SipHash) behind a full register save on every access, and the map never shrinks | apps/larp/src/subrender.rs:106-131, 303-403, 792-810 | per first-use record access on the 3 added recording threads (of 8); per record allocation (`track_made`) | a few thousand accesses a frame × ~60-150 ns ≈ 0.2-0.5 ms of recording-thread time a frame (count not shown); growth 48 B leaked + map slot per distinct record address | frame time on the CPU; possible growth over a session | confirmed (code); access count and record-address reuse not shown | larp-game-003-F1, larp-app-005-F1, larp-app-005-F4 |
| 10 | Warmed graphics pipelines are released by default; a draw that first needs one in play waits for it to be made again | apps/larp/src/run.rs:52-57, 351-354; crates/larp-gpu/src/pipeline/make.rs:169-194, 441-464, 541-543 | per first draw in a session of a graphics pipeline not drawn in earlier runs (or of any, once commit headroom fell below 4 GiB) | one blocking pipeline creation from blob per such draw (ms-scale each, driver-dependent): hitches when new content appears | stall or hitch | confirmed, but smaller: pipelines drawn in earlier runs, quad variants and world-load ones stay resident by default | larp-app-004-F1 |
| 11 | Material setters lock a global mutex twice and `notify_all`; while any setter is in flight every bind takes the same mutex and may sleep | apps/larp/src/heap_events.rs:870-922, 964-992, 1107-1111 | per material setter call; per draw while `SETTING != 0` | per setter two lock round trips + a wake; per draw during overlap a global lock, and a convoy when a bind waits for another thread's setter + its FEED section; overlap counts not shown | frame time on the CPU; stall | confirmed; setter rate and overlap not shown (`SEEN[BIND_WHILE_SETTING]`, `SEEN[BIND_WAITED]`) | larp-app-001-F3 |
| 12 | One global mutex serialises the first bind of all 62 global table blocks, held across the title's whole table rewrite | apps/larp/src/hooks.rs:1325-1381 | per frame: ≤ 62 first binds, plus binds from other threads that arrive during a rewrite | up to 62 rewrites a frame serialised across all recording threads, even for different blocks; rewrite duration not shown | stall (recording threads) | confirmed; per-rewrite time and contention not shown (debug line at 1366-1370 counts waits) | larp-app-002-F1 |
| 13 | CPU readers of loaded textures get each level by a synchronous graphics-queue read-back on the asking title thread, one wait per level | apps/larp/src/mips.rs:2193, 2241, 2620-2643; crates/larp-gpu/src/mips.rs:2365, 2376-2380; crates/larp-gpu/src/host.rs:9506-9564 | first sample of a ramp texture, each CPU sampler view fill, each wind-entry level cache creation, when the level's upload memory is gone | each wait sits behind all queued graphics work (up to ~31 ms); N levels = N serial waits; other callers queue on the static `OWN` mutex | stall or hitch | confirmed; how often these readers ask in play is not shown | larp-app-003-F4 |
| 14 | `mwaitx` is emulated as a busy spin through the kernel; the intended `yield_now` is unreachable | crates/larp-loader/src/console_insn.rs:584-585; crates/larp-loader/src/crash.rs:157-159, 376-386 | per `monitorx`/`mwaitx` executed by the title | a waiting title thread burns a whole core in exception dispatch (two exceptions per wait iteration) instead of idling, competing with render, pipeline-worker and audio threads | frame time on the CPU; audio (oversubscription) | confirmed, but only on Intel hosts; whether the title waits this way in play is not shown | larp-loader-001-F4 |
| 15 | 98-100 detoured render-state setters run 1 + 3 times when called off the recording threads | crates/larp-loader/src/replay.rs:92-127, 144-160; apps/larp/src/subrender.rs:731-742 | per setter call made on a non-recording thread (render/update) | setter work ×4 on threads the frame waits on, plus 9 locked `fetch_or` per dirty-bit setter call; call count not shown | frame time on the CPU | cannot tell: how many setter calls a frame are made off the recording threads (`REPLAYED` counter answers it) | larp-loader-002-F1, larp-game-003-F3 |
| 16 | The colour ramp's per-sample address hook takes the layer's global MIPS mutex (`is_loaded`) before its own cache | apps/larp/src/mips.rs:2220-2253; crates/larp-gpu/src/mips.rs:510-514, 2064-2066 | per colour-ramp sample (`tex_colour_ramp_sample_cpu_q`) | one MIPS mutex round trip + a RwLock read + a hash per sample, contending with the stream tick that holds MIPS across allocations; samples per frame not shown | frame time on the CPU; stall | confirmed (code); sample rate cannot be told | larp-app-003-F2 |
| 17 | Each readback item over a card-written texture gets its own committed READBACK buffer, mapped and zero-filled, retired at the item's free | apps/larp/src/copyback.rs:399-442; crates/larp-gpu/src/copyback/buffers.rs:126-170, 557-591 | per `xmem_readback_item_alloc_dest_q` of such a texture (hooks.rs:1041-1052) and per free | `CreateCommittedResource` + `Map` + memset (tens to hundreds of µs each) on a title thread if items are made per frame | stall or hitch; memory churn | confirmed (code); whether the title makes items per frame is not shown | larp-app-001-F8 |
| 18 | On Blackwell with driver 616.00-620.99 the `-Od` build of CS_ShadowRenderTiledCascades replaces the `-O3` one | apps/larp/build.rs:194-204; crates/larp-gpu/src/shader_replace.rs:906-937, 968-976 | per dispatch of `191ecaed66eea3b1`, every frame | an unoptimised shadow-cascade compute pass every frame (local arrays likely in scratch); size of the slowdown not shown | GPU time | confirmed, but only on driver 616.00-620.99 (the user's driver version is not known) | larp-app-001-F9 |
| 19 | First-chance access violations, breakpoints etc. not taken by earlier handlers are fully reported from inside the vectored handler, ~43 unbuffered stderr writes each | crates/larp-loader/src/crash.rs:124-126, 388-395 | per such first-chance exception, including ones the title or a driver handles itself | ~ms of a title thread per occurrence (unwind + symbolise + console writes) | stall or hitch | confirmed (no rate limit); rate in play not shown | larp-loader-001-F5 |
| 20 | Log events are written synchronously to unbuffered stderr on the logging thread (present thread included); under a PowerShell `2>&1 \| Tee-Object` pipe a paused console blocks the writer | crates/larp-core/src/logging.rs:63-77; docs/launchers/3-Play-SeriesS-KBM.bat:60 (and the other play launchers) | per info+ event (about one frame line a second in release) | negligible while the pipe drains; when the console is paused (QuickEdit) the next `tracing::info!` on the present thread blocks until it resumes | stall or hitch | confirmed writer; cannot tell whether the package's launcher pipes stderr as `docs/launchers` do | config-001-F2, larp-core-001-F1 |
| 21 | A full `SeqCst` fence after every material bind | apps/larp/src/heap_events.rs:1107-1111 | per draw (crates/larp-game/src/hooks.rs:908 "Once per draw") | ~7,500 `mfence` a frame × ~10-50 ns (more with the title's stamp stores pending) ≈ 0.08-0.4 ms of CPU a frame, spread over the 8 recording threads (~10-50 µs each) | frame time on the CPU | confirmed; both slices rated it low, re-rated by the rubric's per-frame total to the low end of medium | larp-app-001-F13, larp-game-001-F4 |

## Details

### 1. Heap-event detours announce each small range with its own locked `heapfeed::written` call
- What the code does: after every `drawpacket_build` the detour reads the item's record pointer and announces it alone: `let record: usize = unsafe { load(item + t.draw_record_at) };` / `heapfeed::written(record, t.draw_record, Event::WriteBack);` (apps/larp/src/heap_events.rs:1220-1222). Each material bind announces each named block whose stamp is 0 alone: `if k < of.blocks && stamp(t, &of, k) == 0 {` / `block_written(t, &of, k);` (1100-1101). Each view's finish job announces each item's LOD lists one by one: `heapfeed::written(lod_list, bytes, Event::InstanceLists);` (1474-1478).
- Why it costs: `heapfeed::written` (crates/larp-gpu/src/heapfeed.rs:637-711) per call takes the process-wide feed mutex (`let mut feed = feed();`), reads the clock twice (`let held = std::time::Instant::now();`, `held.elapsed()`), does three `fetch_add`s on the shared `COUNTS` array (`count(2 * event as usize, 1)`, `count(2 * event as usize + 1, ..)`, `count(HELD_US, ..)`, heapfeed.rs:301-303), cuts staging memory and copies the bytes into it under the lock (`take(from, data, to - from);` at 406), then `push_queued`. `push_queued` merges only when `prev.offset.checked_add(prev.len) == Some(next.offset)` and `prev.at.checked_add(prev.len) == Some(next.at)` (348-358); draw records are taken "heap 1, top down" (crates/larp-game/src/hooks.rs:921-923), so each next record lies below the last and never merges. Every record is then its own copy-queue copy.
- Lines re-read: heap_events.rs:1205-1226 (the draw-record detour, behind `if !heapfeed::on()`), 1060-1113 (bind), 1421-1486 (view finish), 1493-1573 (all 17 detours placed, then `heapfeed::hooked()`); heapfeed.rs:111-125 (`on()`), 285-303 (`COUNTS`), 344-409 (coalescing, copy under the lock), 637-711 (`written`); run.rs:281 (installed unconditionally); crates/larp-game/src/hooks.rs:905-909 ("Once per draw"), 921-925 (draw record in heap 1, rebuilt each frame).
- How sure: the per-call shape is certain. The frame count is inferred: about one drawpacket build per draw (7,000-8,000) is the reader's assumption; at 150-300 ns a call that is 1.1-2.3 ms of title-thread CPU a frame, and it is serialised on one lock shared with ranks 6, 7 and 11. Whether the host-side emission (`copy_stream`/host.rs) reorders and merges the copies was not read; if it does not, the draw records alone are up to ~7,500 of the ~12,000 copy-queue copies. heapfeed's per-event counters (`COUNTS`, logged on the frame line) would give the exact split.
- Direction of a fix: gather a thread's announcements in a thread-local buffer and flush them under one lock at the kick/enqueue (sorted, so adjacent ranges coalesce), or announce heap 1's top-down region once at the flip; for the view finish, collect `(lod_list, bytes)` per view, merge adjacent and send once. Move the `Instant`/`COUNTS` accounting out of the per-call path (or per thread).

### 2. Console-only instructions trap on every execution
- What the code does: the vectored handler sends every illegal-instruction exception to `emulate` (crates/larp-loader/src/crash.rs:376-381: `let r = unsafe { crate::console_insn::emulate(&mut *(*info).ContextRecord) };`). `emulate` copies the bytes at Rip, decodes (`let mut decoded = classify(bytes.get(..room).unwrap_or(&[]), rip);`, console_insn.rs:505), and does the work: a whole `clzero` loop (`Op::ZeroLoop { limit } => {` then `return unsafe { zero(ctx, limit, next) };`, 558-563), a single line for a lone `clzero` (`unsafe { std::ptr::write_bytes(line as *mut u8, 0, LINE as usize) };`, 556), QPC for `rdpru` (570), `GetCurrentProcessorNumber` for `rdpid` (580). Only `clwb` is ever patched (`let replaced = unsafe { jump_over(ctx.Rip, len) };`, 589); the others leave the instruction in place, so the next execution traps again.
- Why it costs: a user-mode exception is a kernel round trip plus dispatch through the vectored chain (this handler is registered last, `AddVectoredExceptionHandler(0, Some(handler));`, crash.rs:125) and `NtContinue`. The code's own figures: "The handler runs very often: the title zeroes memory with a `clzero` loop all through a frame" (console_insn.rs:13-14) and "An exception costs about a microsecond" (crash.rs:237).
- Lines re-read: console_insn.rs:1-63, 494-603, 639-680; crash.rs:114-130, 142-198, 225-240, 364-397.
- How sure: certain for the mechanism, on hosts without these instructions. Not shown: the number of loop executions per frame, and the host CPU vendor. On an AMD Zen host none of this runs. The `EMULATED` count is logged at debug level at each power of two from 65,536 (console_insn.rs:524-531).
- Direction of a fix: rewrite each site at its first fault into a call to a stub (`rep stosb` for the zeroing loop with the loop's final RAX/flags, a per-line stub for lone `clzero`, `rdtscp`/`rdtsc` for `rdpru`, TSC_AUX for `rdpid`, shift/mask for SSE4a), or scan the image for the patterns at load.

### 3. VirtualQuery refresh in the clzero path
- What the code does: `const REGION_USES: u32 = 4096;` (console_insn.rs:55); a thread remembers `slots: [(u64, u64, u32); 4]` (401); `find` decrements the uses (`slot.2 -= 1;`, 419) and a region at 0 is forgotten; a miss calls `let info = query(at)?;` (732), i.e. `VirtualQuery` (714). `zero` calls `writable_end` once per region step (655), a lone `clzero` once per line (551).
- Why it costs: the module states "a `VirtualQuery` walks the pages of the region it answers for and takes milliseconds in the title's large heaps" (console_insn.rs:17-19). So every 4,096th answer per region, and every answer for a thread that cycles over five or more regions, is a millisecond-scale stall of a title thread.
- Lines re-read: console_insn.rs:13-21, 53-55, 397-434, 639-680, 706-746.
- How sure: the refresh rule is certain; the ms figure is the code's own statement, not re-measured; how many lookups per frame and how many distinct regions per thread are not shown (`QUERIES` is in the debug line). Intel hosts only. That fragmentation over a session makes it worse is the reader's inference, not shown.
- Direction of a fix: answer writability from the layer's own records of title memory (larp-hle implements the title's allocation APIs) and invalidate from those APIs instead of by a use count; or remove the need with rank 2's site patch.

### 4. CPU sampler view images leak per refill
- What the code does: `static VIEW_IMAGES: Mutex<Vec<Box<[u8]>>> = Mutex::new(Vec::new());` (apps/larp/src/mips.rs:2088), with the comment "a fill after the title's teardown cleared a view adds one" (2085-2087). `loaded_view` allocates `let mut plain = vec![0u8; l.size as usize].into_boxed_slice();` and `VIEW_IMAGES.lock().unwrap_or_else(|e| e.into_inner()).push(plain);` (2196-2199); nothing removes. `plain_layout` ends in `Box::leak(Box::new(layout)) as *mut PlainLayout as usize` (2082) for every fill and every `ramp_layout` call (2258-2261).
- Why it costs: host memory grows by the eight views' level images at each teardown + refill and is never given back.
- Lines re-read: mips.rs:2039-2202, 2255-2261. `fill` returns early while `get::<u64>(view + 8) != 0` (2105-2107), so one fill per view until the title clears it.
- How sure: the leak is certain; its size is not shown (texture sizes of the eight views), nor how often the title tears the views down (world reloads, fast travel). This grows without bound only with the number of reloads, not with frames, so it bears on long sessions with many loads.
- Direction of a fix: key the images by view index and free the previous one at refill; free or intern the layout objects.

### 5. Whole ring members uploaded at each write-lock close
- What the code does: for the taken and object rings, "a write lock's close sends the whole member up" (crates/larp-game/src/hooks.rs:205-206) and "the whole member goes up at each close of a write lock on it" (235-236); wcheap.rs:60-63: "Its initial data, and the whole buffer at the close of each write lock on it ([`unlocking`]), go up from title memory to the copy ahead of the next submission".
- Why it costs: members are 6,976 × 164 B = 1.14 MB (per-view record writer), 128 × 1,472 B = 0.19 MB, 24,000 × 64 B = 1.54 MB (rec64), plus the RT instance rings (size not stated): ≥2.87 MB a frame copied by the CPU from title memory and copied again on the copy queue, ~0.3 ms of CPU at 10 GB/s. The doc says programs treat only "whole records below the count (`FarScatter`)" as live (hooks.rs:228-229), so the per-view ring likely sends more than was written.
- Lines re-read: crates/larp-game/src/hooks.rs:195-252; crates/larp-gpu/src/wcheap.rs:39-72, 136-146.
- How sure: the behaviour is documented in both places; `unlocking`'s body and the actual lock count per frame were not re-read (one per render-update run per the doc). Medium.
- Direction of a fix: send only the locked range (the lock's pointer/size) or the per-view ring's record count; or let the GPU read these members from upload memory in place.

### 6. Flip-time heap ranges copied inside the FEED lock
- What the code does: `let start = MARKS.job_end(i, base).unwrap_or(base);` / `let end = base + (state as u32) as usize;` / `heapfeed::written(start, end - start, Event::Flip);` (heap_events.rs:251-254) for heaps 1-3, on the update thread at `frameheap_flip`.
- Why it costs: `written` copies the bytes into upload memory inside the lock (`take(from, data, to - from);`, heapfeed.rs:406). Where the write-back job left no mark, the whole frame's bottom-up use of the heap goes up in one locked memcpy, and every other announcer waits; about 1 ms per 10 MB.
- Lines re-read: heap_events.rs:201-300; heapfeed.rs:385-409, 637-711.
- How sure: certain that the copy is under the lock; the sizes, and how much the write-back job covers first, are not shown. Medium.
- Direction of a fix: reserve staging under the lock, copy after releasing it, then publish; make sure the job's marks cover the heaps.

### 7. Retired transient pages sent twice
- What the code does: at the graphics enqueue every taken page that is neither freed nor kept goes up whole: `if memory != 0 && memory != held.kept && !freed.contains(&memory) {` / `heapfeed::written(memory, page, Event::TransientRetired);` (heap_events.rs:442-443). At release, `release_page` sends `memory..top`, with `top = end` when the page has no mark (`0 => end,`, 473) and `heapfeed::written(memory, top - memory, Event::TransientRelease);` (481). The doc says so: "Each that is neither freed nor kept goes up, whole, or below its mark ... Its release later sends it again." (425-428).
- Why it costs: the same bytes cross twice, whole pages where the CPU wrote part, each a memcpy under FEED on the kicking thread.
- Lines re-read: heap_events.rs:403-483.
- How sure: certain for the double send of a retired page with no mark; the page size (`g_transient_page_size`) and pages per enqueue are not shown. Medium.
- Direction of a fix: record per page what was already sent at the enqueue (the mark slot exists) and send at release only the part past it.

### 8. Async compute off with the added recording threads
- What the code does: `patch("async compute's switch", s.async_compute.rva, s.async_compute.old, &with_last(&s.async_compute, &[0]))?;` (apps/larp/src/subrender.rs:828), on the default path (`asked` at 632-635; log "async compute off" at 692). The patched instruction is `mov byte [g_rdev_async_compute_enabled_q], 1` (crates/larp-game/src/subrender.rs:184-185).
- Why it costs: the compute the title would overlap with rasterisation on its async queue is recorded into the graphics stream and runs serially there.
- Lines re-read: subrender.rs:630-696, 700-831.
- How sure: the switch is certainly forced off by default. The GPU time lost is not in the code: it depends on how much compute the title puts on the async queue and how well it overlapped on the host. `LARP_SUBRENDER_WORKERS=5` keeps async compute and gives a direct A/B.
- Direction of a fix: measure 5 vs 8 recording threads; give added threads only the graphics context, or extend the 12 track slots so both can coexist.

### 9. TRACK: global RwLock + SipHash per added-slot record access, never pruned
- What the code does: `static TRACK: std::sync::RwLock<Option<std::collections::HashMap<usize, &'static [std::sync::atomic::AtomicU64; 6]>>> = std::sync::RwLock::new(None);` (subrender.rs:110); `track_cell` does `if let Some(cells) = TRACK.read().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|map| map.get(&entry)) {` and on a miss `let mut map = TRACK.write().unwrap_or_else(|e| e.into_inner());` and `Box::leak(Box::new([const { std::sync::atomic::AtomicU64::new(0) }; 6]))` (114-122); the comment: "A record's cells are never taken away" (108). `track_made` takes the read lock after every record allocation (125-131), through `call_after` (824). Six title instructions are replaced by stubs that `jmp [rip]` into asm routines (800-810).
- Why it costs: each access from slots 5-7 is two atomic RMWs on the lock word shared by the three added threads, a SipHash, and a save/restore of flags, GPRs and xmm0-5; a miss takes the write lock and stalls the others; a map rehash happens under it.
- Lines re-read: subrender.rs:106-131, 630-696, 792-826.
- How sure: the shape is certain. Not shown: first-use accesses per frame on the added threads, and whether `tex_alloc_state_track` reuses record addresses (which decides whether the map stops growing). At a few thousand accesses × 60-150 ns it is 0.2-0.5 ms of recording-thread time a frame: medium. It becomes high only if record addresses are not reused (unbounded growth); a count of `TRACK`'s length over a session would settle it.
- Direction of a fix: keep the added slots' cells in the record (grow the allocation as `grown` does other objects) or in a lock-free table with a cheap hash; prune on the record's free.

### 10. Graphics pipelines released after warm-up by default
- What the code does: `keep_graphics_pipelines` begins `let Some(value) = env else {` / `return setting == Some("on");` (apps/larp/src/run.rs:352-353), so with neither `LARP_KEEP_GRAPHICS_PIPELINES` nor `keep_graphics_pipelines=on` it is false; in make.rs, `let keep_resident = compute || keep_quad || keep_graphics_pipelines() || keep_drawn || world;` (crates/larp-gpu/src/pipeline/make.rs:194), with the comment "A draw asking for it since makes it now; one asking later finds it released." (174-175).
- Why it costs: a draw whose pipeline was released waits while it is made again (run.rs:66-67: "The title's watchdog is fed while a draw or dispatch waits for its pipeline").
- Lines re-read: run.rs:47-70, 346-366; make.rs:160-236, 426-561.
- Smaller than reported: `keep_drawn` is on by default (`parse_keep_drawn_pipelines` returns true unless `LARP_KEEP_DRAWN_PIPELINES` is 0/off, make.rs:426-440), so pipelines drawn in earlier runs are kept; the hitches fall on graphics pipelines first drawn this session. But `refresh_drawn_commit_guard` latches `DRAWN_COMMIT_LOW` once Windows commit headroom falls below 4 GiB (make.rs:446-463), and from then on neither drawn pipelines nor quad variants are kept (541-543, 537-539): late in a session with memory pressure, more first draws pay a re-create. That fits "choppier after playtime" but is not shown to happen.
- Direction of a fix: re-create released pipelines on the workers ahead of need (when the title creates its pipeline object, or by area), or keep them resident when commit allows.

### 11. Material setters' global mutex and convoy
- What the code does: `Setting::new` does `let mut materials = SETTERS.materials.lock().unwrap_or_else(PoisonError::into_inner);`, `materials.push(material);`, `SETTING.fetch_add(1, Ordering::SeqCst);` (heap_events.rs:889-893); `Drop` locks again, `position`/`swap_remove`, `fetch_sub`, and `SETTERS.done.notify_all();` (899-906). A bind does `fence(Ordering::SeqCst);` then `if SETTING.load(Ordering::Relaxed) != 0 {` / `setters_done(material);` (1108-1110), and `setters_done` locks the mutex and waits on the condvar while its material is listed (912-921).
- Why it costs: two lock round trips and a wake per setter; while any setter is in flight anywhere, every draw takes the global mutex; a bind of a material with a setter in flight sleeps until that setter's announcement (with its FEED section) is done; `notify_all` wakes waiters of other materials too.
- Lines re-read: heap_events.rs:870-992, 1073-1113.
- How sure: certain for the shape; setter rate and overlap are not shown (`SEEN[BIND_WHILE_SETTING]`/`SEEN[BIND_WAITED]` are printed at debug level every `FLIPS_PER_LINE` flips, 218-220, 303-318). Medium.
- Direction of a fix: per-material in-flight counts in a sharded table, wake only when a count drops to zero with a waiter.

### 12. GLOBAL_TABLE_LOCK
- What the code does: `static GLOBAL_TABLE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());` (apps/larp/src/hooks.rs:1325); on a block whose written byte is clear, `GLOBAL_TABLE_LOCK.try_lock()`, then on `WouldBlock` a blocking `lock()` (1360-1373), held across `let result = original(context, block);` (1377), which rewrites the whole table.
- Why it costs: one lock for all 62 blocks and both bind functions, so a thread whose first bind is of another block waits for a whole rewrite.
- Lines re-read: hooks.rs:1318-1415.
- How sure: certain; bounded to ≤62 rewrites a frame; their duration and the overlap are not shown (the debug line at 1366-1370 counts waits). Medium.
- Direction of a fix: one lock (or once-state) per block.

### 13. Synchronous level read-back for CPU readers
- What the code does: `level_image` returns `Some(Got::Card(hosted, plan))` when `None if l.sent` (crates/larp-gpu/src/mips.rs:2365), then `host.read_now(...)` (2377-2379); `read_now` records a copy, `graphics.ExecuteCommandLists`, `graphics.Signal(fence, sent)?`, `fence.SetEventOnCompletion(sent, event)?`, `wait_card(event, "a mip level read back");` (crates/larp-gpu/src/host.rs:9557-9563), one at a time under `static OWN: Mutex<Option<Own>>` (9520-9522). Callers: `loaded_view` (apps/larp/src/mips.rs:2193), `ramp_address` (2241).
- Why it costs: each wait is behind all graphics work queued so far, up to a frame, on a title thread; a multi-level texture does it per level.
- Lines re-read: apps/larp/src/mips.rs:2163-2253; crates/larp-gpu/src/mips.rs:2313-2389; host.rs:9498-9568.
- How sure: certain when the level's upload memory is already gone; how often these readers ask during play is not shown. Medium (hitch).
- Direction of a fix: read all levels in one list and one wait; keep the detiled plain images of textures known to have CPU readers; or make the read asynchronous.

### 14. `mwaitx` spin
- What the code does: `Op::Mwaitx => std::hint::spin_loop(),` (console_insn.rs:585) and `apply` returns true, so `handler` returns at 379-380 and never reaches `[0x0f, 0x01, 0xfb] => std::thread::yield_now(),` (crash.rs:159).
- Why it costs: a console wait loop becomes two exceptions per iteration that never sleep or yield: a core taken from render, pipeline-worker and audio threads.
- Lines re-read: console_insn.rs:584-585; crash.rs:142-160, 364-386.
- How sure: certain for the path; whether the title waits with monitorx/mwaitx in play is not shown; Intel hosts only. Medium.
- Direction of a fix: patch the site to a stub that yields/sleeps for mwaitx's timeout (or uses `umwait`/`tpause`), monitorx to a no-op.

### 15. Replayed setters off the recording threads
- What the code does: off a recording thread, `begin` returns `ADDED_COUNT.load(Ordering::Relaxed) as u32` (crates/larp-loader/src/replay.rs:106) and the thunk runs the function once per added slot, then once as called (doc at replay.rs:11-18); dirty-bit setters instead `fetch_or` into 3 rows × 3 added slots (151-158); `REPLAYED.fetch_add(1, Ordering::Relaxed);` per replayed call (122).
- Why it costs: with 8 threads (3 added) each such call does its work four times.
- Lines re-read: replay.rs:1-60, 84-160; apps/larp/src/subrender.rs:731-742.
- How sure: certain per call; the count of such calls per frame is not in the code, and on the title's own "every slot" path the original call already writes all five build slots, so the real multiplier of setter time is between ~1.6× and 4×. Cannot tell whether this is tens of µs or more; kept medium pending the `REPLAYED` count.
- Direction of a fix: for setters that store a value per slot, copy the build's last slot into the added ones after one call.

### 16. Colour ramp per-sample MIPS lock
- What the code does: `if !layer::is_loaded(handle) {` (apps/larp/src/mips.rs:2231) before `if let Some(image) = RAMP_IMAGES.read().unwrap_or_else(|e| e.into_inner()).get(&handle) {` (2238); `is_loaded` is `with_mips(|m| record(m, handle).is_ok_and(|r| r.loaded.is_some()))` (crates/larp-gpu/src/mips.rs:2064-2066) on `static MIPS: Mutex<Option<Mips>> = Mutex::new(None);` (510).
- Why it costs: one global-mutex round trip per sample, shared with the stream tick and every layer mip operation, plus a virtual call for the address and a RwLock read.
- Lines re-read: apps/larp/src/mips.rs:2204-2253; crates/larp-gpu/src/mips.rs:2060-2066.
- How sure: certain per sample; samples per frame not shown ("every sample", 2213). Cannot tell the frame cost; medium if sampling is per particle.
- Direction of a fix: look in `RAMP_IMAGES` first (an entry proves it was loaded; release removes it), fall back to `is_loaded` on a miss.

### 17. Committed readback buffer per readback item
- What the code does: `let block = match buffers::item_block(resource, level, slice, pitch, want) {` (apps/larp/src/copyback.rs:424) → `let block = Block::make(bytes.max(u64::from(size))).ok_or("no read-back buffer")?;` (crates/larp-gpu/src/copyback/buffers.rs:584) → `host.device.CreateCommittedResource(` ... `buffer.Map(0, None, Some(&mut data))` ... `std::ptr::write_bytes(data.cast::<u8>(), 0, size as usize);` (142-163); freed through `crate::host::retire(block.buffer);` (180).
- Why it costs: driver allocation, map and memset on the title thread per item; if items are made per frame this is per-frame churn.
- Lines re-read: copyback.rs:355-442; buffers.rs:120-181, 538-623; apps/larp/src/hooks.rs:1040-1053 (only for `card_written` textures).
- How sure: certain per item; whether the title makes such items per frame is not shown. Medium only if per frame.
- Direction of a fix: recycle retired blocks per size after their fence passes.

### 18. `-Od` shadow-cascade replacement on Blackwell 616-620
- What the code does: build.rs builds `needs_nvidia_od.then(|| (out.join("nvidia-od"), uses_layout.then_some(1_000_000), "-Od"))` for `191ecaed66eea3b1.compute` (apps/larp/build.rs:194-203); `if is_blackwell && driver_version.is_some_and(|v| (61600..62100).contains(&v)) { return if has_od { NvidiaShadowPolicy::UseOd } ...` (crates/larp-gpu/src/shader_replace.rs:929-934).
- Why it costs: an unoptimised compute pass each frame.
- Lines re-read: build.rs:184-213; shader_replace.rs:892-988.
- How sure: certain on Blackwell with drivers 616.00-620.99; the user's driver version and the pass's GPU time are not known. The info log line "shader replacement using -Od variant" (970-974) shows whether it applies.
- Direction of a fix: an optimised-but-smaller variant the 616-620 compiler accepts; limit `-Od` to failing drivers.

### 19. First-chance reports from the vectored handler
- What the code does: `if FATAL.contains(&unsafe { (*(*info).ExceptionRecord).ExceptionCode }) { unsafe { report("first-chance exception", info, false) };` (crash.rs:388-390), for `EXCEPTION_ACCESS_VIOLATION`, `EXCEPTION_BREAKPOINT` and others (133-140), with no once-flag or rate limit.
- Why it costs: a full report (unwind, module lookups, many stderr writes) on the faulting thread before the title's own handler, for exceptions the title may handle and continue from.
- Lines re-read: crash.rs:114-140, 364-397.
- How sure: certain per occurrence; occurrences in play not shown (the log would show "first-chance exception" lines). Medium as a hitch per occurrence.
- Direction of a fix: report only from the unhandled filter, or once per address into one buffered write.

### 20. Synchronous stderr logging and the piped launchers
- What the code does: the only writer is `.with_writer(std::io::stderr),` on `tracing_subscriber::fmt::layer()` (crates/larp-core/src/logging.rs:73-75), no non-blocking writer; the repository's play launchers run `& (Join-Path $env:LARP_ROOT 'bin\larp.exe') run $env:LARP_GAME_EXE --console series-s --execute 2>&1 | Tee-Object -LiteralPath $log` (docs/launchers/3-Play-SeriesS-KBM.bat:60, as quoted by config-001).
- Why it costs: in release only info lines are written (`DEFAULT` is `"info"`, logging.rs:57-61): about one frame line a second, microseconds each. But a pipe write blocks when the pipe is full; a paused console (QuickEdit selection) stops `Tee-Object`, and the next `tracing::info!` on the present thread blocks until it resumes.
- Lines re-read: logging.rs:44-78.
- How sure: the writer is certain; whether the package's launcher pipes stderr the same way cannot be told (the brief's launcher sets a different variable set than `docs/launchers`). Medium as an event stall if it does.
- Direction of a fix: a non-blocking writer (drop under backpressure) or a log file written by larp itself; start larp.exe directly.

### 21. A full fence after every material bind
- What the code does: `let result = original(material, ctx, descriptor);` / `fence(Ordering::SeqCst);` / `if SETTING.load(Ordering::Relaxed) != 0 {` (apps/larp/src/heap_events.rs:1107-1109), on every draw while the heap is fed (the early-out `if !heapfeed::on() || descriptor == 0` at 1076 does not apply in play).
- Why it costs: on x86-64 a `SeqCst` fence is an `mfence`, which drains the store buffer right after the title's own stamp stores. At ~7,500 binds a frame and roughly 10-50 ns each, the total is ~0.08-0.4 ms of CPU a frame across the recording threads; per thread it is tens of µs. The load of `SETTING` also reads a line that setters write (rank 11).
- Lines re-read: heap_events.rs:1060-1113, 877-879.
- How sure: the fence is certain; its cost per execution is a hardware estimate, not measured. The slices rated it low (larp-app-001-F13: "well under 0.1-0.3 ms"; larp-game-001-F4: "~0.15-0.4 ms a frame"); by the rubric that total is medium at its low end.
- Direction of a fix: with rank 11's per-material counters a bind needs only an acquire load of its own material's counter; or make setters publish with a scheme that lets the bind use a plain load and fence only when a setter could be in flight.

## Only with a switch or in diagnostics builds
| title | where | which switch or build | cost when on | ids |
|---|---|---|---|---|
| `LARP_PRELOAD_THREADS=high` lifts the RAM cap on pipeline workers and removes the menu-hold boost | crates/larp-gpu/src/pipeline/make.rs:1946-1966, 1993-2017; docs/launchers/3-Play-*.bat:49, 4-Play-*.bat:46, 5-Play-*.bat:47 | `LARP_PRELOAD_THREADS=high` (set by the repository's `docs/launchers`, not among the package launcher's variables) | `Some("high") => Some((logical * 3 / 4).clamp(2, 24))` replaces `cpu_target.min(memory_cap(ram_gib))`: on 16 threads / 16 GB, 12 workers instead of 4 at ~0.4-0.6 GB each (make.rs:1986) ≈ +4 GB, paging during compiles and in-play pipeline creation | config-001-F1 |
| TLS write watch: hardware data breakpoints on three per-thread words | crates/larp-loader/src/tls_watch.rs:205-222, 259-318; crates/larp-loader/src/crash.rs:128-129 | `diagnostics` feature (`#[cfg(feature = "diagnostics")] crate::tls_watch::install();`) | a #DB exception round trip (several µs) per title write to those words, plus `GetThreadContext` when the context lacks debug registers | larp-loader-002-F11 |
| Speech diagnostics: never-pruned map behind a global mutex, strings per line | apps/larp/src/hooks.rs:2743-2810; apps/larp/src/run.rs:278-279 | `diagnostics` feature | a mutex + map insert per prepare, allocations per line played, growth per distinct owner | larp-app-002-F7 |
| Counting global allocator and the `diag` profile (overflow checks, debug assertions, debug-level logging) | apps/larp/src/main.rs:57-59; Cargo.toml:77-81; crates/larp-core/src/logging.rs:49-61 | `diagnostics` feature / `--profile diag` | two atomic RMWs on one shared 64-byte line per allocation and free on every thread; checked arithmetic; diagnostics timings overstate release CPU cost | larp-app-003-F11, config-001-F6 |
| CardRow card-time zones allocate a Tracy source location per zone | crates/larp-tracy/src/lib.rs:502-511 | `tracy` feature, profiler connected | ~10³ small allocations a frame on the landed-lists thread | larp-tracy-001-F1 |
| `Zone::named` allocates the name per call | crates/larp-tracy/src/lib.rs:138-149 | `tracy` feature, profiler connected | one allocation per render phase zone | larp-tracy-001-F2 |
| Each zone checks `connected()` twice and zeroes a 255-byte text buffer | crates/larp-tracy/src/lib.rs:121-132, 173-179, 267-275 | `tracy` feature | a few ns per zone | larp-tracy-001-F3 |
| `wait_for_profiler` polls every 10 ms at start-up | crates/larp-tracy/src/lib.rs:55-62 | `tracy` feature and `LARP_TRACY_WAIT` | start-up wait chosen by the user | larp-tracy-001-F4 |

## Rejected or downgraded
| slice finding id | what it claimed | why it is wrong or smaller, with the lines that show it |
|---|---|---|
| larp-game-003-F1 | high: the TRACK map grows without bound and that fits the late-session slowdown | Downgraded to medium (rank 9). The per-access cost is confirmed (apps/larp/src/subrender.rs:114-122) but its frame total is tens to hundreds of µs; the growth needs record addresses that are not reused, and the comment "the title clears a record it allocates, and so are they then" (106-109) together with `track_made` (125-131) shows the design expects reuse. Not shown either way. |
| config-001-F1 | medium: every play launcher sets `LARP_PRELOAD_THREADS=high`, removing the memory cap | Moved to switch-only. True of `docs/launchers/*.bat`, but the shipped program's launcher, as described, sets no `LARP_PRELOAD_THREADS`; without it `worker_count` takes `default_workers_for`/`hold_workers_for` (make.rs:1961-1964). The measured 16 workers fit the default at ≤64 GB. |
| larp-loader-002-F11 | medium: TLS write watch traps on every write | Diagnostics only: installed under `#[cfg(feature = "diagnostics")]` (crates/larp-loader/src/crash.rs:128-129). Listed in the switch section. |
| larp-app-004-F1 | medium: the ~94,000 warmed pipelines are released and remade at a later first draw | Confirmed but smaller: `keep_drawn` is on unless `LARP_KEEP_DRAWN_PIPELINES` is 0/off (make.rs:426-440, 541-543), so graphics pipelines drawn in earlier runs stay resident; quad variants also stay (188). The re-creates fall on pipelines first drawn this session, and on all of them once commit headroom fell below 4 GiB (446-463). |
| larp-app-003-F1 | high: CPU sampler view images leak without bound | Kept high under the growth rule, but rarer than per frame: `fill` returns while the view's address is set (apps/larp/src/mips.rs:2105-2107), so images are added only when a teardown cleared a view and it is filled again (2085-2087); sizes not shown. |
| larp-loader-002-F1, larp-game-003-F3 | medium/low: setters run four times off the recording threads | Kept medium but cannot tell: the per-frame count of such calls is not in the code, and on the title's "every slot" path the original call already writes all five build slots, so the multiplier on setter time is ~1.6-4× rather than a flat 4× [INFERENCE from replay.rs:3-9, 11-18]. |
| larp-app-001-F13, larp-game-001-F4 | low: a SeqCst fence per material bind | Re-rated up to medium (rank 21) by the rubric: ~7,500 `mfence` a frame × 10-50 ns is 0.08-0.4 ms of CPU a frame across recording threads (heap_events.rs:1107-1109). |
| larp-app-001-F1 | high, "about one per draw" | Kept high; the per-draw count of drawpacket builds is the reader's assumption, not shown in this code (crates/larp-game/src/hooks.rs:921-925 says only that each build writes the record "on every path"). |
| larp-loader-001-F1, larp-loader-001-F2 | high | Kept high, conditional on an Intel host (the brief does not name the CPU); on an AMD Zen host none of console_insn.rs runs. |
| config-001-F2, larp-core-001-F1 | medium (pipe stall) / low (stderr writer) | Merged as rank 20; the writer is confirmed (logging.rs:72-76) but whether the package's launcher pipes stderr through PowerShell cannot be told from the repository. |

## Low findings
- View finish probes the instance map once per entry, even with the heap not fed (allocates a list copy when one is missing) | apps/larp/src/heap_events.rs:1341-1419, 1429 | larp-app-001-F7
- Global mutex + BTreeMap update at each keep-enqueue | apps/larp/src/heap_events.rs:406, 608-625 | larp-app-001-F10
- A Vec allocation and an O(freed × taken) `contains` per enqueue | apps/larp/src/heap_events.rs:432-446 | larp-app-001-F11
- Per-flip Vecs, a sort in `cards_own` and one more FEED acquisition | apps/larp/src/heap_events.rs:257-299; crates/larp-gpu/src/heapfeed.rs:729-740 | larp-app-001-F12
- Readback-buffer requests take the KEPT RwLock, bump shared counters, clone a COM pointer | apps/larp/src/copyback.rs:136-141, 312-317, 327-354 | larp-app-001-F14
- Start-up reads whole D3D12Core.dll file(s) and scans them byte by byte | apps/larp/src/agility.rs:39-75 | larp-app-001-F15
- Range allocator hook: `RANGE_LOGGED.swap` on every call, and the whole slot ensure under the title's recursive lock | apps/larp/src/hooks.rs:529-532, 561-580; crates/larp-game/src/hooks.rs:355-368 | larp-app-002-F2, larp-game-001-F3
- A Vec per streamed resource map placed or released | apps/larp/src/hooks.rs:716-727, 736-740, 766-779 | larp-app-002-F3
- A Vec per decoded video frame's plane write-back | apps/larp/src/hooks.rs:2669-2680 | larp-app-002-F4
- Render-phase creation waits for every queued host pipeline (load time) | apps/larp/src/hooks.rs:1223-1229 | larp-app-002-F5
- UI pool size only ever grows across HUD resizes (e.g. 188 MiB vs 124 MiB kept) | apps/larp/src/hud_virtual.rs:82-83; apps/larp/src/hooks.rs:230-243 | larp-app-002-F6
- A ramp texture with no plain image is retried through `level_image` on every sample | apps/larp/src/mips.rs:2241-2244 | larp-app-003-F3
- Every loaded-texture release write-locks RAMP_IMAGES and ROWS_MEMORY | apps/larp/src/mips.rs:1829-1833 | larp-app-003-F6
- CPU_READ set locked per mip handle release, though it holds one handle | apps/larp/src/mips.rs:515-518, 561-563, 586-587, 609 | larp-app-003-F7
- In-place level commits: one layer read (MIPS lock, zeroed buffer) per slice per level | apps/larp/src/mips.rs:847-869 | larp-app-003-F8
- `readback_once` repeats lookups each call until the image exists; texel loop in column order | apps/larp/src/mips.rs:1510-1543, 1616-1623 | larp-app-003-F9
- Texture address resolved twice per placed view write | apps/larp/src/mips.rs:1198-1199, 1215-1219 | larp-app-003-F10
- Start-up reads the whole title image, copies and BLAKE3-hashes it, then reads the cached copy back to compare (~344 MB peak, three single-threaded passes) | apps/larp/src/run.rs:36-37, 65; crates/larp-loader/src/prepare.rs:44-46, 109-113; crates/larp-loader/src/windows.rs:185-193 | larp-app-004-F2, larp-loader-002-F7, larp-loader-003-F1
- Every `larp run` opens an NvAPI DRS session and loads the driver profile database on the main thread | apps/larp/src/nvprofile.rs:224-240, 392-399 | larp-app-004-F3
- Each title LoadLibrary takes a process-wide re-entrant lock and clones the host policy's strings | apps/larp/src/run.rs:552-565 | larp-app-004-F4
- `larp shader` survey single-threaded, files read whole (CLI only) | apps/larp/src/shader.rs:47-53, 80-97 | larp-app-004-F5
- `shader-dump`: a thread pool per file and a dxc.exe per container (CLI only) | apps/larp/src/shaderdump.rs:115-120, 152-176 | larp-app-004-F6
- `call_after` sites take the global SITES mutex twice per call (`track_made` per record allocation, `built`) | crates/larp-loader/src/after.rs:41-51; apps/larp/src/subrender.rs:125-131, 766, 824 | larp-app-005-F3, larp-loader-001-F10
- Shadow-map view per use on added threads: RwLock + SipHash + 32-byte copy | apps/larp/src/subrender.rs:149-166, 227-301 | larp-app-005-F5
- pushfq/popfq and a call→`jmp [rip]` on every patched site, the build's five threads included | apps/larp/src/subrender.rs:267-275, 285-293, 335-342, 386-393, 800-820 | larp-app-005-F6
- `larp translate`: per file, new threads each load the validator and create a D3D12 host (CLI only) | apps/larp/src/translate.rs:201-241 | larp-app-005-F7
- `larp translate`: a failing pixel program is translated up to three times (CLI only) | apps/larp/src/translate.rs:371-400, 415 | larp-app-005-F8
- `zip-logs`: logs held ~3×, bit-serial CRC, unbuffered writes (CLI only) | apps/larp/src/ziplogs.rs:97-107, 137-142, 206-284 | larp-app-005-F9
- Constant-buffer uploads padded from 16 to 256 bytes in the transient pool | crates/larp-game/src/hooks.rs:1309-1326; apps/larp/src/hooks.rs:22-47 | larp-game-001-F2
- Every handed-over UI movie (≤256 KB) copied and parsed; "not the icon movie" not remembered | crates/larp-game/src/prompts/hook.rs:290-306, 311-368, 376-393; crates/larp-game/src/prompts.rs:451-472 | larp-game-002-F1
- GDI fonts opened per redraw attempt; refused icon movies past 8 redrawn on every hand-over | crates/larp-game/src/prompts/hook.rs:332-333, 361-364; crates/larp-game/src/prompts/font.rs:48-53, 79-130 | larp-game-002-F2
- UI answer string read byte by byte into a zeroed 512-byte buffer, UTF-8 validated twice | crates/larp-game/src/prompts/hook.rs:246-281, 455-460 | larp-game-002-F3
- Phase objects' viewports copied for every added thread after each rewrite (~16.5 KB) | crates/larp-game/src/subrender.rs:283-296; apps/larp/src/subrender.rs:471-497 | larp-game-003-F4
- SGD5 unpacker zero-fills and regrows its output (CLI only) | crates/larp-game/src/sgd5.rs:49-57 | larp-game-003-F5
- Shared atomics (`LOGGED.fetch_or`, `EMULATED`, `ZEROED`, `QUERIES`) written on every emulated instruction (Intel hosts) | crates/larp-loader/src/console_insn.rs:518-524, 673, 709 | larp-loader-001-F8
- Each emulated exception decodes the bytes again (Intel hosts) | crates/larp-loader/src/console_insn.rs:157-233, 499-511 | larp-loader-001-F9
- Every title debug-output line takes a global mutex and allocates | crates/larp-loader/src/crash.rs:94-103 | larp-loader-001-F11
- The emulating handler is last in the vectored chain, after five others | crates/larp-loader/src/crash.rs:124-126 | larp-loader-001-F12
- One VirtualAlloc region (64 KiB reserved) per `call_after` stub | crates/larp-loader/src/after.rs:130 | larp-loader-001-F13
- Detoured setters on a recording thread: two extra indirect jumps and a TLS pointer chase | crates/larp-loader/src/replay.rs:193-200, 390-396 | larp-loader-002-F2
- Dirty-bit setters do 9 locked RMWs on words the recording threads clear | crates/larp-loader/src/replay.rs:151-158 | larp-loader-002-F3
- Process-wide `REPLAYED` counter bumped per replayed call in release | crates/larp-loader/src/replay.rs:119-123 | larp-loader-002-F4
- Every title TLS-array load becomes a call/ret into a thunk (53,246 sites) | crates/larp-loader/src/tls.rs:104-117, 129-139 | larp-loader-002-F5
- TLS patching makes the image's code pages private copies | crates/larp-loader/src/tls.rs:59-83 | larp-loader-002-F6
- Data-move search scans every code byte single-threaded at start-up | crates/larp-loader/src/relocate.rs:221-237, 244-294 | larp-loader-002-F8
- Every thread start/end takes a global mutex, allocates, and copies the TLS block for Rust threads | crates/larp-loader/src/threads.rs:240-279, 304-318, 329-373 | larp-loader-002-F9
- Stack dump at a stall suspends every thread and copies up to 512 KB of each stack | crates/larp-loader/src/stacks.rs:100-123, 164-195 | larp-loader-002-F10
- Exit path spins with `yield_now` up to 5 s | crates/larp-loader/src/threads.rs:122-129 | larp-loader-002-F12
- Late title DLLs read, prepared, written and mapped on the calling thread under the loader lock | crates/larp-loader/src/windows.rs:142-160 | larp-loader-003-F2
- Two VirtualProtect calls per IAT slot | crates/larp-loader/src/windows.rs:379-397 | larp-loader-003-F3
- Import resolution: linear DLL scan and a CString per lookup | crates/larp-loader/src/windows.rs:168-183, 206-211 | larp-loader-003-F4
- One leaked ImportSite per unresolved import | crates/larp-loader/src/windows.rs:259-275 | larp-loader-003-F5
- No compile-time tracing level cap: disabled debug!/trace! sites stay in release (a global-level check each) | crates/larp-core/src/logging.rs:49-53; Cargo.toml:29; crates/*/Cargo.toml `tracing.workspace = true` | larp-core-001-F2, config-002-F2
- Localised strings built into fresh Strings per call | crates/larp-core/src/i18n.rs:152-175 | larp-core-001-F3
- Repository-policy checks canonicalise paths and probe every ancestor (~7 at start-up) | crates/larp-core/src/policy.rs:39-61, 65-102 | larp-core-001-F4
- Title PE headers parsed twice at start-up | crates/larp-pe/src/image.rs:127-202; apps/larp/src/hud_virtual.rs:134 | larp-pe-001-F1
- `ImageInfo` owns a String per import/export and is deep-cloned at map | crates/larp-pe/src/image.rs:13-36, 243-255; crates/larp-loader/src/windows.rs:80 | larp-pe-001-F2
- Shader cache miss writes the output to disk and the caller reads it straight back | crates/larp-pipeline/src/cache.rs:50-98 | larp-pipeline-001-F1
- Cache lookups: concat + full BLAKE3 + hex String + stat before the open | crates/larp-pipeline/src/cache.rs:15-26, 44-58 | larp-pipeline-001-F2
- On-disk shader cache has no eviction; stale `.tmp-*` files stay | crates/larp-pipeline/src/cache.rs:29-47, 72-97 | larp-pipeline-001-F3
- Global flight-registry mutex taken twice per miss | crates/larp-pipeline/src/cache.rs:61-62, 102-145 | larp-pipeline-001-F4
- Release builds target baseline x86-64 (no target-cpu) | .cargo/config.toml:1-5 | config-001-F3
- Release profile: thin LTO, default codegen units, no PGO | Cargo.toml:68-72 | config-001-F4
- ~75,000 small pipeline-cache files scanned by Defender unless excluded | docs/launchers/2b-Optional-Defender-Exclusion-RunAsAdmin.bat:24-28 | config-001-F5
- D3D12MA built without NDEBUG: its asserts run in release | crates/larp-gpu/Cargo.toml:36-40; crates/larp-gpu/build.rs:22-29; crates/larp-gpu/d3d12ma/D3D12MemAlloc.cpp:90-93 | config-002-F1
- NIS sharpening loads a 38×38 tile with one SampleLevel per texel (~0.1 ms GPU at 4K) | crates/larp-gpu/src/nis/NIS_Scaler.h:827-953 | config-002-F3
- The early-pipeline list for this build is read by no code (grep for `early_pipelines` finds only the file itself) | crates/larp-game/src/early_pipelines/b99f876b74d4a77f.txt:1-11 | config-002-F4
- Measurement tool pools PresentMon rows of every process and swap chain | tools/measure/analyze.py:272-338 | tools-001-F1
- "CPUStartTime (ms, v2 default)" branch does not match PresentMon's real CSVs | tools/measure/analyze.py:295-304 | tools-001-F2
- Report frame metrics come from the summary, never checked against the CSV | tools/measure/analyze.py:399-432 | tools-001-F3
- Host, binary hash and timestamp taken at analysis time, not capture time | tools/measure/analyze.py:242-257, 586-596, 611, 617 | tools-001-F4
- Report has only whole-run aggregates; stutter thresholds start at 250 ms | tools/measure/analyze.py:406-431; tools/measure/report.schema.json:244-326 | tools-001-F5
- frame_report averages a zone only over windows where it was among the heaviest | tools/frame-report/frame_report.py:103-108 | tools-001-F6
- descriptor_locks.rs holds the stripe far shorter than the product does | tools/descriptor_locks.rs:64-81 | tools-001-F7
- bench.ps1 records PASS from the exit code alone, one run each, no recording-path benchmark | tools/bench.ps1:120-139 | tools-001-F8
- An unreadable CSV crashes the analyzer before it writes a report | tools/measure/analyze.py:810-818 | tools-001-F9

## Shortcuts in this area
- crates/larp-loader/src/detour.rs:19 | "shortcut: there is no instruction decoder here. The caller names the displaced bytes (whole instructions, five bytes or more, from the disassembly of the one build the hook is for), and they are compared with the image before anything is written, so another build is refused and not broken. A moved instruction needs one thing changed, a RIP-relative displacement, and the caller says where those lie. Relative branches and calls cannot be displaced, nor can instructions another branch of the function jumps to." | narrows behaviour only
- crates/larp-loader/src/tls.rs:101 | "shortcut: a byte match, not a decode. In the title all 53,246 hits are instruction starts and none is missed (checked against a full disassembly); decode .text if a title shows one." | narrows behaviour only

## Measured-cost comments in this area
- apps/larp/build.rs:136-139: "How many dxc runs go at once. Large sources need no serial pass: dxc peaks near 260 MB on the largest (3 MiB) source and near 110 MB on `191ecaed66eea3b1`, so the default four workers stay near 1 GB. (#249 is the driver's compiler at runtime, not dxc.)"
- apps/larp/src/advisor.rs:3: "Checks (read-only, sub-millisecond, no admin required):" (stated, not shown measured)
- apps/larp/src/heap_events.rs:1071-1072: "Once per draw: a load per named handle when there is nothing to copy, the fence, and a load of the count." (stated)
- apps/larp/src/heap_events.rs:1336-1337: "Costs a hash probe per entry; the list is untouched when every object is held." (stated)
- apps/larp/src/heap_events.rs:420-421: "(one run: in 174 of 299 map frames, the title's bytes right at the bind and at the submission)" (a correctness measurement)
- apps/larp/src/hooks.rs:366-369: "at the render sizes and quality options this host is given they do not (the pool's placer wanted 811 and 1293 MiB of its 710; the heap had no range for a target of the output's size)." (memory)
- apps/larp/src/run.rs:72-75: "The program is mapped from the copy `load` wrote: the file's bytes and their patched copy are not read again, and were held for the whole run (two blocks of 114.7 MB each for the title, in physical memory: one run's memory map)."
- apps/larp/src/run.rs:974-981: the title watchdog note, "In VIctory-NVIDIA every run on an RTX 5060 Laptop that ended at `+0x23cf683` had stood 30 s with its frames stopped first." (a timing observation)
- apps/larp/src/nvprofile.rs:4-6: "The driver keeps the compiled code of every pipeline in a heap of 512 MiB by default. Setting `0x001ABC0F` to 1024 or 2048 MiB prevents `0x887A0005` (`-2005270523`) Device Lost crashes" (driver fact)
- crates/larp-gpu/src/pipeline/make.rs:172-174 (outside the area, cited by larp-app-004): "102,687 in 43 to 47 s of the menu's hold (two runs: 17 GB of blobs read)"
- crates/larp-game/src/prompts/hook.rs:25-27: "The largest movie copied: the icon movie is 28 KB (Series 1.0.2.1), and a larger one costs a copy and a parse on the loading thread for nothing."
- crates/larp-game/src/prompts.rs:872: "Classes that each named every sprite would take minutes here." (test bound of 2 s, prompts.rs:881-889)
- crates/larp-game/src/prompts/hook.rs:229-230: "With the store's own tag in the text instead, the title's screen stayed black (Series 1.0.2.1, measured)." (behaviour)
- crates/larp-loader/src/console_insn.rs:13-14: "The handler runs very often: the title zeroes memory with a `clzero` loop all through a frame, one exception per 64-byte line."
- crates/larp-loader/src/console_insn.rs:17-19: "a `VirtualQuery` walks the pages of the region it answers for and takes milliseconds in the title's large heaps."
- crates/larp-loader/src/crash.rs:237-238: "An exception costs about a microsecond and the title writes back whole buffers this way while it loads"
- docs/launchers/README.md:14: "The first start writes about 75,000 small files there; Defender used about 4.5% of all processor time during a measured first compilation, so the gain is a few percent at most."
- docs/launchers/2b-Optional-Defender-Exclusion-RunAsAdmin.bat:24-28: "The first start writes about 75,000 small files (2.5 GB) to: ... Measured on a 6-core PC it used about 4.5%% of all processor time during that first compilation, so expect a few percent at most."
- tools/pr-groups/README.md:31-33: "Each run fetches every open PR, about 15 GraphQL points, against the workflow token's 1,000 an hour." (CI cost)
- tools/audio-tests/README.md:40-42: "all 17 tests passed normally and under ThreadSanitizer" (test outcome, not a cost)

## Themes and unknowns
- One process-wide lock per title event, on the recording path. The heap feed's `FEED` mutex (ranks 1, 6, 7, 11), `SETTERS` (11), `GLOBAL_TABLE_LOCK` (12), `TRACK`/`SHADOW_VIEWS` RwLocks (9), `MIPS` (16), the loader's `SITES` (low), and shared `COUNTS`/`REPLAYED`/`EMULATED` atomics all sit on paths every recording or job thread takes, often per draw. Each is cheap alone; together they serialise the title's 8 recording threads. The common fix is per-thread batching and per-object (sharded) state.
- Bytes sent more than once or in whole: whole retired transient pages twice (7), whole ring members per lock (5), whole flip ranges (6), draw records one by one (1). Together they are likely a large share of the measured 12,000 copies / 32 MB a frame on the copy queue, which the graphics queue waits behind. heapfeed's per-event counters (`COUNTS`, heapfeed.rs:290-299, on the frame line) would split that traffic by event and settle ranks 1, 5, 6, 7 directly.
- Work that traps: on an Intel host every console-only instruction is a kernel exception (ranks 2, 3, 14); none of the sites is rewritten except `clwb`. The single most important unknown in this area is the host CPU vendor of the measured machine. On Intel, the `console instructions` debug line (`emulated`, `memory_queries`, `zeroed_mib`) from a play log would give the per-frame exception and VirtualQuery rates.
- Growth over a session, as the user reports "falls further after some playtime": the code shows confirmed unbounded growth only in the CPU sampler view images (4, per reload) and possibly TRACK (9, if record addresses are not reused). Two mechanisms can make play choppier late without growth: the drawn-pipeline retention that switches off for the rest of the session once Windows commit headroom falls below 4 GiB (10), and the region cache's VirtualQuery refreshes if heaps fragment (3, inference). A session-long log of the `pipelines: Windows commit headroom fell below 4 GiB` warning, of `TRACK`'s length and of the private working set would settle which applies.
- Choices that trade GPU overlap or optimisation for stability: async compute off with 8 recording threads (8), the `-Od` shadow pass on Blackwell 616-620 (18). Both are switchable for an A/B (`LARP_SUBRENDER_WORKERS=5`; `LARP_NVIDIA_SHADOW_REPLACE`), and the code cannot tell their GPU cost.
- Cannot be settled from the code: drawpacket builds per frame (1); setters per frame and their overlap with binds (11, the `SEEN` counters); setter calls off recording threads (15, `REPLAYED`); colour-ramp samples per frame (16); whether readback items are made per frame (17); first-chance exceptions in play (19); the package launcher's stderr handling (20); and whether the `docs/launchers` variables (`LARP_PRELOAD_THREADS=high`, `LARP_DISPLAY_MODE=borderless`) were in the measured run.
- Tooling: the measurement scripts report whole-run aggregates with stutter thresholds from 250 ms (tools-001-F5) and may pool other processes' presents (F1), so a late-session fall to ~50-60 ms frames would show only as a modest p95/p99 change; capture per-window metrics to see it.
