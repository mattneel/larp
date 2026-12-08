# Area: gpu-submission
## Reports read
| slice id | lines of the report | findings in it |
|---|---|---|
| larp-gpu-015 | 1-116 | 8 (F1-F8) |
| larp-gpu-016 | 1-83 | 5 (F1-F5) |
| larp-gpu-018 | 1-128 | 9 (F1-F9) |
| larp-gpu-019 | 1-145 | 10 (F1-F10) |
| larp-gpu-020 | 1-173 | 13 (F1-F13) |
| larp-gpu-021 | 1-276 | 23 (F1-F23) |
| larp-gpu-022 | 1-272 | 22 (F1-F22) |
| larp-gpu-023 | 1-104 | 7 (F1-F7) |
| larp-gpu-024 | 1-117 | 8 (F1-F8) |
| larp-gpu-025 | 1-154 | 11 (F1-F11) |
| larp-gpu-026 | 1-164 | 12 (F1-F12) |
| larp-gpu-040 | 1-116 | 8 (F1-F8) |

All 136 slice findings are placed below: in the ranked table, the switch-only table, the rejected/downgraded table or the low list (most low ones are merged).

## Ranked findings that apply to the shipped program
"late" (submissions sent ahead, landed by the `larp-relay` thread) is the shipped path: `late()` is `!timing_on()` and `LARP_GPU_TIMING` is unset (host.rs:3999-4001, 5077). All `LARP_OPT_*` optimisations default on (perf_flags.rs:1-3, 19-24). Costs marked "est." are my arithmetic on the stated scale; figures marked "one run" are the code's own measured comments, which come from runs at other frame rates.

| rank | title | where (path:lines) | runs | estimated cost at the scale above, with the arithmetic | kind | verdict | slice finding ids |
|---|---|---|---|---|---|---|---|
| 1 | Title buffer copies replayed on the CPU at submission: a `ReadProcessMemory` per copy, a write-watch open, and a flush (often a fan-out to the wide pool) of the refreshes gathered so far | crates/larp-gpu/src/host.rs:12609-12623, 13424-13460, 13770-13838, 13851-13921, 14139-14159; shadow.rs:926-989 | per `Step::Copy` not planned on the card, on the title's submitting thread, under the submission lock | comment 12613-12615 (one run): 14,042 copies a frame, "moves 19 ms" with the refreshes' reads; est. 14,000 × ~1-1.5 µs kernel call ≈ 14-20 ms a frame, plus per flush with ≥4 refreshes ~10-30 µs of boxing + condvar wake + wait | frame time on the CPU | confirmed | 022-F1, 023-F1, 022-F2, 023-F5 |
| 2 | Shader writes put back into title memory with one kernel write per changed run, all under the guards' lock title writes wait for | crates/larp-gpu/src/host.rs:14190-14235; shadow.rs:661-694 | per landed flight with flagged pieces, on the landing (relay) thread | comment 14213-14215: 430-800 pieces a frame (comment 4532: 1,446 pieces in another run); each piece is ≥1 run and "a run every few bytes" for floats (shadow.rs:676-677); est. ≥1,000 × ~1-3 µs ≈ 1-3 ms a frame or more, holding the guards' lock | frame time on the CPU / stall | confirmed, and larger than the report says (runs, not pieces) | 023-F3 |
| 3 | Settles: the submitting thread (and fence/value/suspend waiters) wait for every flight, or the flights writing what is read, to land, while holding the global submission lock | crates/larp-gpu/src/host.rs:7083-7105, 7203-7229, 10853-10860, 10891-10920, 11040-11060, 11069-11096; fence.rs:114-126 | per submission whose preparation reads flight-written memory (WHY_READ, WHY_STALE, WHY_RUN), per unsure value wait, per title null-event fence wait | each settle waits for the queued GPU work plus copy-back (up to ~1 frame, ~31 ms) and blocks every other submitter; comments (one run each) 1.0-2.0 settles a frame at fills, 1.0 at copies, 0.8-1.2 at refreshes — figures from before `fill_late`/`copy_late`/`refresh_late`, which are on now | stall or hitch | confirmed (mechanism); current rate cannot tell | 020-F1, 021-F16, 022-F4, 015-F1 |
| 4 | Copies in card memory hashed every submission and changed 64 KiB pieces fetched whole to PC memory and merged on the CPU | crates/larp-gpu/src/host.rs:4421-4510, 4512-4541, 9232-9271 | per submission declaring shader writes to card-memory copies (compare + fetch in the flight's own list) | comment 4532-4536 (one run, 210-232 ms frames): 1,446 pieces = 89 MB a frame merged; at that per-frame volume and 31 ms frames est. ~2.9 GB/s over PCIe, plus a CPU merge of 89 MB on the landing thread (est. ~5-10 ms) and a GPU re-read of every declared byte | GPU time / frame time on the CPU | confirmed | 019-F1, 021-F4 |
| 5 | `release_held` runs held submissions (and any settle inside them) on whichever title thread calls it, holding the global `RELEASING` lock and the queue's `held` lock | crates/larp-gpu/src/queue.rs:120-135, 385-528, 536-568, 287-365 | per title ExecuteCommandLists/Wait, CPU fence Signal (always blocking), present (always blocking), landing helper, watcher | while a pass prepares a submission (ms, per ranks 1-3) or settles, a title Signal/present blocks on `RELEASING` and a title ExecuteCommandLists on that queue blocks on `held`; ≥1 ms each time it collides | stall or hitch | confirmed; collision rate cannot tell (`RELEASE_WAITED`) | 040-F1, 040-F2 |
| 6 | A `CopyMemoryToMemoryX` done on the CPU makes its whole submission settle every flight, clears the refresh memo and asks the kernel twice per copy | crates/larp-gpu/src/list.rs:1855-1872; host.rs:13331-13336, 6471-6474, 6928, 10908-10919; texture.rs:429-490 | per such copy recorded (not on the card), then per submission of its list | one full settle (up to a frame of GPU work, rank 3) per submission that holds one, plus 2 × `QueryWorkingSetEx` (~1-3 µs each) and a Box | stall or hitch | confirmed, larger than reported (the settle); frequency cannot tell | 026-F4 |
| 7 | All title compute queues run on one host queue created as a second DIRECT queue | crates/larp-gpu/src/queues.rs:75-88; host.rs:3140 | every compute submission (~2,000 dispatches a frame) | loses async-compute overlap with graphics and serialises four title compute queues behind each other's value waits; size cannot be told from code | GPU time | confirmed; cost cannot tell | 040-F4 |
| 8 | Every layer send to the graphics queue waits for the newest compute flight, even when the touch test says nothing is shared | crates/larp-gpu/src/host.rs:10445-10458, 10207-10231, 9174-9186 | per submission with layer sends (texture/mip/object uploads, card sync, readback objects, tile unmaps) | one GPU queue-to-queue wait per such send; with `sends_signal` the compute queue then waits back; magnitude bounded by rank 7 (the queues are both DIRECT) | GPU time | confirmed; cost cannot tell | 021-F1 |
| 9 | An uncontended mutex per recording call on the list's own state: draw state per setter/draw, `named` per texture use, `deferred` per refresh/fill/keep | crates/larp-gpu/src/list.rs:170-179; host.rs:12068-12116, 12605-12607 | per state set, draw, dispatch, table fill, texture use (recording threads) | est. 40-60k `with_state` + ~10-30k texture uses + tens of thousands of `deferred` locks a frame × ~15-25 ns (lock+unlock) plus hashing ≈ 1-3 ms a frame summed over the recording threads | frame time on the CPU | confirmed | 026-F2, 022-F10, 022-F17 |
| 10 | Pipeline names kept in a `Mutex<BTreeSet<String>>` per list, updated at every pipeline change, freed at every reset | crates/larp-gpu/src/host.rs:12597-12603, 12032; draw.rs:3367-3371 | per PSO change in a list (≤ ~9,500 a frame) | est. lock + O(log n) string compares ≈ 0.1-0.15 µs × several thousand, plus one String per distinct name per list ≈ 0.3-1 ms a frame summed over the recording threads | frame time on the CPU | confirmed | 019-F4, 022-F9 |
| 11 | Card-constant copies: per bind, a transition of the 1 MiB constants buffer, a null-resource UAV barrier, a copy (root views: up to 64 KiB whatever the stored size), a transition back | crates/larp-gpu/src/host.rs:12647-12699; draw.rs:1592-1651, 1973-2000 | per constant view not on 256 bytes whose bytes flights write or the GPU owns | each bind a GPU drain of prior UAV work in the list; root views use 64 KiB of the 1 MiB buffer, so the 17th falls back to a CPU fill that may settle | GPU time | confirmed; count cannot tell (`CARD_CONSTANTS`) | 022-F5 |
| 12 | Depth textures copied to and from their colour twins, and a full-screen SV_Depth pass, around title barriers into/out of UNORDERED_ACCESS | crates/larp-gpu/src/host.rs:12245-12326, 3764-3965, 3566-3569 | per such title barrier ("a handful a frame", 3567-3569) | est. 4K D32 ≈ 33 MB; in+out ≈ 66 MB of copies + a full-screen depth pass + barriers ≈ 70-150 µs per round trip; 3-5 a frame ≈ 0.2-0.7 ms GPU | GPU time | confirmed | 019-F3, 022-F12 |
| 13 | Copy-queue batches sorted per submission: `copy_runs_core` sorts when the batch is not provably ordered, then `emit` sorts each run again with a key closure re-evaluated per comparison | crates/larp-gpu/src/host.rs:629-867, 8357-8431; host/copy_stream.rs:13-38, 61-74 | per `copy_send_refs` (every submission with copies) | est. 12,000 copies a frame ≈ 120,000 comparisons ≈ 240,000 key evaluations × 1-3 ns ≈ 0.25-0.7 ms a frame on the submitting thread, plus allocations | frame time on the CPU | confirmed; share of batches missing the `linear` path cannot tell | 018-F3, 025-F1, 025-F2 |
| 14 | Submission planning re-walks every step of every list several times (new `Item` Vec, late_blocked twice, stale/declared/Touch passes), scans the whole plan per list for waits, and looks the plan up per step even when it is empty | crates/larp-gpu/src/host.rs:6392-6676, 6860-6968, 11040, 11055, 11069-11096, 13433-13436, 13470-13473, 13506-13537 | per submission (≈ 9 a frame), per list, per step | est. ≥28k steps a frame (comments 12614, 13418) × ~6-8 passes ≈ 200k step visits plus ~28k empty-map lookups ≈ 0.2-0.6 ms a frame under the submission lock | frame time on the CPU | confirmed | 020-F2, 022-F8, 022-F16 |
| 15 | Every recorded title buffer copy clears the list's refresh memo and bumps the refresh epoch | crates/larp-gpu/src/host.rs:12616-12623, 13331-13336 | per title copy recorded (recording thread) | every later draw in the list re-asks and re-queues refreshes of the same ranges (the "14,000 a frame" refresh steps, 13418), each then flushed at submission (rank 1); size cannot tell | frame time on the CPU | confirmed; multiplier cannot tell | 022-F3 |
| 16 | Title lists cut into separate host lists at every memory-value wait and waited value write | crates/larp-gpu/src/list.rs:470-522, 583-645, 683-761; queue.rs:337-355 | per WaitValue recorded after work (one compute list had 13 waits, queue.rs:274-276) | per cut: a list close, a pooled list open, a state replay and re-binds; plus a separate held part per wait; est. tens of cuts a frame × ~10-20 µs ≈ 0.2-1 ms CPU and extra queue boundaries | frame time on the CPU / GPU time | confirmed; count cannot tell | 026-F1 |
| 17 | A committed DEFAULT-heap buffer made per same-buffer title copy and per misaligned footprint copy source | crates/larp-gpu/src/list.rs:1226-1241, 1501-1519; host.rs:17824-17869; made.rs:4-13, 21-32 | per such copy (recording thread) | each a graphics-kernel allocation, a residency call and the global `made` mutex; made.rs:9-10 (two runs): "230 allocations a second, 580 paging operations, each queue told to wait eight times a frame"; est. 50-200 µs each | frame time on the CPU / GPU time | confirmed; count cannot tell | 024-F1, 026-F3 |
| 18 | A new upload buffer (placed in a heap of ours, mapped; committed if the heap fails) per buffer-footprint→texture copy | crates/larp-gpu/src/host.rs:12929-12938, 14314-14384 | per footprint copy from memory the GPU does not own | comment 2236-2238 (one run): 42,607 upload buffers in five minutes ≈ 140/s ≈ 4-5 a frame; est. 20-50 µs each ≈ 0.1-0.25 ms a frame, bursty with streaming | frame time on the CPU / stall | confirmed, but smaller: placed, not committed, unless the heap fails | 022-F11, 023-F4 |
| 19 | `retire` takes `SUBMIT_WINDOW` and `RETIRED`, boxes the object and bumps shared counters for every descriptor slot whose resource changes | crates/larp-gpu/src/host.rs:1520-1560; descriptor/host.rs:1394-1405, 1476-1512 | per slot replace / dynamic range given back (recording threads), while submissions are in flight (always, in play) | est. ~0.2-1 µs per call uncontended; a few thousand a frame ≈ 0.1-0.5 ms summed, contended with the submitter | frame time on the CPU | confirmed; count cannot tell (`RETIREMENTS[1]`) | 018-F2 |
| 20 | The card clock is always on: per list sent, a mutex, an extra `Signal`, a watcher-thread wake; per cross-queue wait another wake | crates/larp-gpu/src/host.rs:7965-8003, 8919-8937, 10223-10229, 2004-2091 | per send to a host queue (≥9 submissions + up to ~6 layer lists each) | est. 30-60 sends a frame × 2-5 µs (Signal + notify) ≈ 0.06-0.3 ms a frame on the submitting thread, for a log statistic | frame time on the CPU | confirmed | 018-F5, 020-F4, 021-F10 |
| 21 | Reflex pre-tick driver sleep on by default on the update thread | crates/larp-gpu/src/reflex.rs:143, 363-406; larp-hle/src/settings.rs:327-331 | per game tick | the driver's sleep; the layer's own doc (367-371) says turning it off lets copy-queue work overlap graphics; size cannot tell from code | frame time on the CPU (pacing) | confirmed (on by default); cost cannot tell | 040-F5 |
| 22 | The memory-value watcher polls every 100 µs; the frame's gated graphics submission is released only at a poll (or forced at the present) | crates/larp-gpu/src/queue.rs:183-252, 527 | while a queue stands at an unmet value (every frame, the CPU gate word, 189-200) | up to 100 µs + timer slack per gate (est. 0.1-1 ms) of GPU idle if the GPU waits for that release, plus up to 10,000 wakes/s taking `WAITING`/`held` | GPU time / stall | confirmed; whether the GPU idles then cannot tell | 040-F3 |
| 23 | `card_before` hashes every object every live compute flight names into a fresh set, under the line lock, before its early-out | crates/larp-gpu/src/host.rs:9110-9151, 9174-9186 | per submission | est. 9 × (flights × hundreds of keys) ≈ 10-50k inserts ≈ 50-300 µs a frame, holding the lock the lander needs | frame time on the CPU | confirmed; set size cannot tell | 021-F3 |
| 24 | A WHY_READ settle re-runs `blocked_by` over every step of the submission under the `LINE` lock after each landing | crates/larp-gpu/src/host.rs:7203-7219, 10914, 11044, 6938-6968 | per landing during a settle | est. a few evaluations × thousands of steps ≈ tens of µs per settle, each delaying the next landing the settle waits for | stall or hitch | confirmed, but smaller: only inside settles | 020-F3 |
| 25 | A prelude list with a null-resource UAV barrier for each list that has card fills | crates/larp-gpu/src/host.rs:12339-12387, 11107 | per list per submission with card fills | one more host list in the ECL (allocator lease, close) and a GPU drain at its start per affected list | GPU time / frame time on the CPU | confirmed; count cannot tell (`FILL_LATE[5]`) | 022-F7 |
| 26 | Each split (OVER-program) indirect dispatch records a clamp dispatch, a global COMPUTE→EXECUTE_INDIRECT barrier and two pipeline/root switches | crates/larp-gpu/src/indirect.rs:462-470, 608-613; barriers.rs:936-941; draw.rs:6954-7011 | per indirect dispatch of the 11 OVER programs | est. 10-20 a frame × several µs of compute drain ≈ 50-200 µs GPU | GPU time | confirmed; count cannot tell | 025-F3 |
| 27 | Each submission's queue waits on the copy queue for the copies sent just before it | crates/larp-gpu/src/host.rs:8486-8506, 8520-8542 | per submission that sent copies | costs only when the queue has caught up with the CPU: then up to the transfer of that submission's share of 32 MB (est. ~1-2 ms a frame in all at PCIe rates) | GPU time | confirmed; cost cannot tell (`COPY_WAITS[1]`) | 021-F17 |
| 28 | Pooled host lists (up to 1,024 idle) each keep a 1 MiB committed constants buffer, two 64 KiB-placed 256-byte budgets and a grown indirect scratch | crates/larp-gpu/src/host.rs:12647-12665, 12036-12040, 13013-13079, 13145-13177; list.rs:293-305 | held for the session after first use per list | upper bound with 887 lists alive (comment 4924): 887 MiB + 887 × 128 KiB ≈ 1 GB; real share of lists that touched card constants cannot tell | memory | confirmed; size cannot tell | 022-F6, 024-F3, 026-F9 |
| 29 | The runtime's background shader recompilation is left running | crates/larp-gpu/src/host.rs:3111-3116 | for minutes after pipelines are made/loaded (94,000 at start) | comment (one run): 1,000-1,200 ms a frame while those threads ran vs 830-950 ms after, i.e. ~15-25 % of frame time for minutes | load time / frame time on the CPU | confirmed (no `SetBackgroundProcessingMode` in the crates) | 019-F5 |
| 30 | Once a minute the memory line walks the whole working set (`PrivateWorkingSetSize`) on the presenting thread | crates/larp-gpu/src/host.rs:2259-2320, 14975; shadow.rs:1673-1705 | once a minute, inside `Host::present` | comment 2262-2266: "several ms at 30 GB and more"; one late present a minute, growing with the working set | stall or hitch | confirmed | 018-F1 |
| 31 | The sweep (let idle copies go, trim uploads, save lists) runs inline on the title's submit thread under the submission lock | crates/larp-gpu/src/host.rs:10824-10844, 1202-1229 | body every 5 s in play (flights always in the air), once a second otherwise | a periodic hitch of the cost of `shadow::let_go_idle`/`trim_uploads` (outside this area) | stall or hitch | confirmed; size cannot tell | 021-F18 |
| 32 | A loaded mip level read back for the title's CPU readers waits for the whole graphics queue | crates/larp-gpu/src/host.rs:9506-9583; mips.rs:2313-2389; apps/larp/src/mips.rs:39-50 | per CPU texel reader asking a level only on the card (CPU sampler view fills, wind read-backs) | each up to ~a frame of queued GPU work (~31 ms) on the asking title thread | stall or hitch | confirmed, but rarer: occasional readers, not per frame | 021-F11 |
| 33 | A failed bulk copy of partly unmapped title memory falls back to `VirtualQuery` per region (≥64 KiB host destinations) or 64 KiB/4 KiB kernel reads | crates/larp-gpu/src/host.rs:13904-13999 | per copy/refresh/fill whose source has unmapped pages | comment 13847-13849: ~2 ms per `VirtualQuery` in the title's big pools; a 1 MiB sparse copy can be 16 + 256 syscalls | stall or hitch | cannot tell: failure rate is counted only in diagnostics (`C::Fallbacks`) | 023-F2 |
| 34 | A frame-origin poll whose time-out is shorter than the time to the next tick sleeps its whole time-out even when a tick was missed | crates/larp-gpu/src/frame.rs:131-156 | per origin poll (every frame) | equals the title's `timeout_ms` per frame (0 if it polls with 0) | frame time on the CPU | cannot tell: the title's poll time-out is not in the code | 015-F2 |

## Details

### 1. Title buffer copies replayed on the CPU at submission: a kernel read, a write-watch open and a refresh flush per copy
- What the code does: every `Step::Copy` the plan does not take to the card runs `batch.title_written();` (host.rs:13450), then `copy_mapped(dst as *mut u8, src as *const u8, len, true);` (13453). `copy_mapped` opens the guarded blocks (`crate::watch::writing(dst as usize, len)`, 13891) and calls `let whole = read_to(src, dst, len, !title_dst);` (13898); with a title destination `in_place` is false, so `read_to` skips `crate::safecopy::read` and goes to `|| unsafe { ReadProcessMemory(GetCurrentProcess(), src.cast(), dst.cast(), len, &mut done) },` (14156). `title_written` is `self.flush();` (13766-13768): with `if self.refreshes.len() >= WIDE_FROM {` (13792) it boxes one closure per refresh, makes an `Arc` of counters and calls `crate::shadow::wide_run(jobs);` (13820), which boxes each job again, `notify_all`s the 2-6 workers and waits on a condvar (shadow.rs:939-983).
- Why it costs: one syscall per copy, serial, on the title's submitting thread, inside the submission lock (`self.submitted`, 10891) that every other submitter needs. The code's own count: "a call into the kernel for some 480 bytes, 14,042 times a frame in one run (6.8 MB; "moves 19 ms" with the refreshes' own reads)" (12613-12615). Splitting the refresh batch at every copy also turns one wide refresh into many small fan-outs.
- Re-read: host.rs:12609-12623 (defer_copy and its comment), 13396-13460 (the step loop), 13764-13838 (flush), 13841-13921 (copy_mapped), 14131-14159 (read_to), shadow.rs:924-989 (wide). They show the behaviour exactly as reported; `run_deferred` is called per list from `Host::submit` (11097), the path of every title submission.
- How sure: the per-copy kernel call is certain; the 14,042/frame and 19 ms are one run's figures. How many flushes reach `WIDE_FROM` is not in the code (`WIDE_REFRESH[0]` counts them).
- Fix direction: copy title→title in user mode where both ranges are known mapped (a fault-tolerant memcpy as `crate::safecopy` does for host destinations), or plan the copy on the card (`copy_late`) and let the copy-back bring it; flush only refreshes whose ranges meet the copy's destination, and run small flushes inline.

### 2. Shader writes put back into title memory with one kernel write per changed run, under the guards' lock
- What the code does: `store_runs` wraps all runs of a merged stretch in one `crate::watch::our_write(start + first, last + n - first, || {` and inside it calls `crate::host::write_mapped((start + a) as *mut u8, bytes[a..a + n].as_ptr(), n);` per run (shadow.rs:683-687). `write_mapped` does `unsafe { NtWriteVirtualMemory(GetCurrentProcess(), at as _, from.cast(), n, &mut done) >= 0 }` (host.rs:14219), and on failure retries every 64 KiB, then every 4 KiB (14226-14234).
- Why it costs: the code says so itself: "What it costs: one kernel write (`crate::host::write_mapped`) per run, all of them inside the one hold of the guards' lock, which a title write to a guarded block anywhere waits for. A stretch of values the card changed in some bytes and not others (floats whose high byte stays) is a run every few bytes" (shadow.rs:673-677). The slice report counted pieces (430-800 a frame, 14213-14215); the syscall count is per run, so at least that and possibly several times more. While it runs, title threads writing guarded memory wait.
- Re-read: host.rs:14188-14235, shadow.rs:639-694; callers grep: shadow.rs:685 and copyback/readbacks.rs:588.
- How sure: mechanism certain; runs per frame not in code (`STORED`, diagnostics only). Per-call cost of `NtWriteVirtualMemory` on one's own process is not measured in the code [INFERENCE: ~1-3 µs].
- Fix direction: write in user mode inside `our_write` (the blocks are opened there) with a fault-tolerant copy, falling back to the kernel only for a faulting page; join runs separated by a few unchanged bytes when no title write can land between (or write whole stretches the title cannot be writing).

### 3. Settles block the submitting thread (and fence/value waiters) under the submission lock
- What the code does: `Host::submit` takes `let mut submitted = self.submitted.lock().unwrap_or_else(|e| e.into_inner());` (10891), then if `late_blocked(runs)` finds a step reading what a flight writes it calls `relay_wait(why, |line| blocked_by(&line.written, &line.by_copy, runs, false).is_none());` (10914) or `self.settle(&mut submitted, why);` (10918); again after the asking (11044, 11057) and per list with a `Planned::Wait` (11083-11089). `settle` is `relay_wait(why, |line| line.is_empty() && !line.settling);` (10859), i.e. every flight landed; `relay_wait` loops `line = LINE_LANDED.wait(line).unwrap_or_else(|e| e.into_inner());` (7218). Outside submissions, `settle_now` takes the same lock and settles (7097-7099): from `late_met` for an unsure value wait (7083) and from a title `SetEventOnCompletion(value, NULL)` (fence.rs:122-124 → `settle_for_fence`, 7103-7104), which waits for all flights, not the one signal.
- Why it costs: the title's submitting thread idles for the GPU's queued work plus the copy-back (up to a frame), the GPU then idles while the next submission is prepared, and any other thread that submits waits on the lock.
- Re-read: host.rs:7029-7111, 7199-7229, 10846-10860, 10889-10920, 11035-11096; fence.rs:96-126. All as reported.
- How sure: the blocking is certain. The frequency figures in comments (6195-6201: "2.0 and 1.0 settles for title memory read a frame began at such a fill"; 6258-6259: "1.0 settle a frame began at such a copy"; 6299-6300: "0.8 settle a frame ... another: 1.2") describe runs before the card-order switches (`fill_late`, `copy_late`, `refresh_late`, all `late()`, so on now) took most of those steps away; how many settles remain per frame is in the frame line (`LATE_STATS`, `LATE_WAITED`), not in the code. How often the title makes a blocking null-event fence wait is not in the code either.
- Fix direction: wait only for the flights that write what is read (the WHY_READ form) everywhere, including the null-event fence wait (wait for the flight carrying that fence's signal, or just the condvar); release the submission lock while waiting where ordering allows; take the remaining blocked step kinds to the card.

### 4. Copies in card memory compared and fetched in 64 KiB pieces each submission
- What the code does: `CARD_COMPARE_WIDE` hashes each declared 64 KiB piece with 64 threads, `for (uint at = lo + t * 16u; at < hi; at += 1024u) {` (4473), and flags a piece whose hash changed; the fetch in the same list copies each flagged piece whole into PC memory (4512-4538), and the landing merges it on the CPU. Before the lists, the pieces just sent up are hashed again, a first declaration hashes the whole buffer: `vec![shadow.card_run(0, usize::MAX)]` (9253-9254), one `list.Dispatch(run.pieces, 1, 1);` per run (9263).
- Why it costs: one changed byte costs a 64 KiB transfer and a 64 KiB CPU merge; every declared byte is re-read by the GPU every submission. The code's figure: "1,446 pieces (89 MB) a frame merged" (4532-4533), in a run at 210-232 ms frames. The console has unified memory and does none of it.
- Re-read: host.rs:4421-4541, 9232-9271, 9110-9168; the merge then goes through rank 2's kernel writes.
- How sure: mechanism certain; the per-frame volume at the user's 31 ms frames is not in the code.
- Fix direction: smaller pieces (4 KiB sub-hashes or a dirty bitmap written by the compare), 16-byte loads/stores (019-F2), and narrower declared ranges.

### 5. `release_held` runs held submissions on the calling title thread under `RELEASING` and the queue's `held` lock
- What the code does: a pass holds `RELEASING` (comment 128-134: "It is held for the whole pass, waits for the card included"), then per queue `let mut held = lock(held);` (398) and, while both are held, `Some(Held::Value(wait)) => match value_met(wait) {` (407; `late_met` may `settle_now`) and `host.execute_late(lists, order, crate::queues::for_kind(kind), after);` (474), i.e. a whole host submission. Fence signals and presents take the lock blocking: `let mut guard = if opt && !all && !matches!(by, Releaser::Fence | Releaser::Present) {` ... `} else {` / `releasing(by)` (545-553). A title ExecuteCommandLists takes `lock(&queue(this).held)` (291, 351).
- Why it costs: the title thread that signals a CPU fence or presents does another queue's submission preparation (ranks 1-3) itself, and any title thread that collides waits for a whole submission or settle.
- Re-read: queue.rs:120-175, 280-365, 381-568; `opt_release_held` defaults on (perf_flags.rs:51-58), so queue/helper/watcher passes use `try_lock`, but Fence and Present always block.
- How sure: certain mechanism; how often threads collide is counted per releaser (`RELEASE_WAITED`, 159-175) but not in code.
- Fix direction: take the parts off `held` under the lock, drop both locks, then submit; for `Releaser::Fence` set the fence and poke the landing helper instead of draining inline.

### 6. A `CopyMemoryToMemoryX` done on the CPU settles every flight of its submission
- What the code does: `copy_memory` defers `list.defer(move || {` (list.rs:1863) whose closure asks `if crate::texture::committed(src as *const u8, len)` and `&& crate::texture::committed(dst as *const u8, len)` (1864-1865) before a `std::ptr::copy`. `HostList::defer` pushes `deferred.copies.push(Step::Run(Box::new(work)));` and clears the refresh memo (host.rs:13333-13335). That is the only place a `Step::Run` is made (grep), and `blocked_by_steps` returns `Step::Run(_) => return Some((WHY_RUN, None)),` (6928), so `Host::submit` takes the `else` branch `self.settle(&mut submitted, why);` (10918): all flights landed before the submission is prepared. `plan_card_order` says the same: "A step that may write title memory anywhere settles the submission whatever is planned" (6471-6472). `committed` asks `K32QueryWorkingSetEx` per call (texture.rs:453-490).
- Why it costs: one full drain (rank 3) per submission containing such a copy, plus two kernel queries and a Box per copy, and the memo clear of rank 15.
- Re-read: list.rs:1853-1872; host.rs:13322-13341, 6855-6968, 10900-10920; texture.rs:427-490.
- How sure: certain mechanism (the slice report missed the settle); how often the title issues `CopyMemoryToMemoryX` outside GPU-owned memory is not in the code (`LATE_STATS[WHY_RUN]`).
- Fix direction: record it as a plain `Step::Copy` (so `copy_late` can plan it and `blocked_by` only checks its ranges); check committed-ness once per region.

### 7. Title compute queues on one second DIRECT host queue
- What the code does: `pub(crate) const COMPUTE_TYPE: D3D12_COMMAND_LIST_TYPE = D3D12_COMMAND_LIST_TYPE_DIRECT;` (queues.rs:82), used to create the host compute queue (host.rs:3140); `if kind == 2 && !one() { COMPUTE } else { GRAPHICS }` (queues.rs:87) puts all title compute queues on it.
- Why it costs: on the host, graphics/compute overlap comes from COMPUTE-type queues; two DIRECT queues share the graphics engine [INFERENCE about driver scheduling]. The title's independent compute queues are also serialised in submission order on one queue, so one queue's value wait holds the others back.
- Re-read: queues.rs:67-106; grep for `COMPUTE_TYPE` (allocators.rs:30, host.rs:3140).
- How sure: the queue type is certain; the GPU time lost needs a GPU trace (queue occupancy) to size.
- Fix direction: a `D3D12_COMMAND_LIST_TYPE_COMPUTE` queue with compute host lists/preludes, graphics-state transitions moved to the graphics queue; consider one host compute queue per title compute queue.

### 8. Every layer send to the graphics queue waits for the newest compute flight
- What the code does: `graphics_send` collects the live compute flights and calls `if self.order(crate::queues::GRAPHICS, latest, why) && !named {` (10454): the wait is issued whether or not the touch test found a shared object (it only picks `WHY_SEND` vs `WHY_UNTOLD`); `order` puts `if let Err(e) = unsafe { self.queues[queue].Wait(&self.fences[crate::queues::other(queue)], value) } {` on the queue (10215). `card_before` does the same (9183).
- Why it costs: removes overlap between the two host queues at each send, and `sends_signal` (10465-10473) then puts later compute submissions behind the graphics sends.
- Re-read: host.rs:10207-10231, 10411-10473, 9169-9186.
- How sure: certain mechanism; with both queues DIRECT (rank 7) the overlap lost is probably small, so the report's "high" is not supported by the arithmetic.
- Fix direction: wait only when the send's destinations are named by a compute flight in the air (the touch test already exists), or route such uploads via the copy queue with a fence the consumers wait on.

### 9. An uncontended mutex per recording call on the list's own state
- What the code does: every state setter, draw and dispatch goes through `with_state`, which runs `f(list, &mut state.lock().unwrap_or_else(|e| e.into_inner()));` (list.rs:176); every texture use runs `let mut named = self.named.lock().unwrap_or_else(|e| e.into_inner());` and a hash entry (host.rs:12085-12086), writes also `self.deferred().wrote.entry(resource as usize).or_insert_with(|| copy.clone());` (12074); refresh/fill/keep helpers lock `self.deferred.lock().unwrap_or_else(|e| e.into_inner())` (12605-12607).
- Why it costs: a list is recorded by one thread at a time (list.rs:484-485 says so), so the locks protect nothing during recording, but each is two atomic RMWs, plus a hash per texture use. At ~7,500 draws, ~2,000 dispatches and ~15,000 table fills, the calls are in the tens of thousands a frame.
- Re-read: list.rs:168-179, host.rs:12067-12116, 12605-12607; draw.rs:7539-7610 (texture uses; repeats skipped only via `Steady::Texture`, not for placed views, aliases or depth textures, 7557-7564).
- How sure: certain mechanism; call counts per frame are estimates from the stated scale.
- Fix direction: give the recording thread unsynchronised ownership of `draw::State`, `named` and `Deferred` while recording, handing them to the host list at close.

### 10. Pipeline names in a `Mutex<BTreeSet<String>>`, updated per pipeline change
- What the code does: at every PSO change in a list (`if self.host_pipeline != p.pso.as_raw() as usize {` ... `list.used_pipeline(&p.name);`, draw.rs:3367-3371) the list runs `let mut pipelines = self.pipelines.lock().unwrap_or_else(|e| e.into_inner());`, `if !pipelines.contains(name) {` and `pipelines.insert(name.to_owned());` (host.rs:12599-12601), cleared at every reset (12032).
- Why it costs: a lock, an ordered string search and, per distinct pipeline per list, a String allocation and later free, in release builds, for names read only in slow-submission / device-removed reports.
- Re-read: host.rs:12597-12603, 12032; draw.rs:3354-3375 (no `cfg` around the call).
- How sure: certain; PSO changes per frame not counted (≤ draws + dispatches).
- Fix direction: keep pipeline pointers (or `Arc`s) in a small set and resolve names only when a report is printed.

### 11. Card-constant copies with a global UAV barrier per bind
- What the code does: per call, `self.list.ResourceBarrier(&[transition(buffer, constants, D3D12_RESOURCE_STATE_COPY_DEST)]);` if the buffer was readable, `Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,` with no resource, `self.list.CopyBufferRegion(buffer, at, &shadow.buffer, offset, len);`, and a transition back (host.rs:12681-12690). Root views pass `let len = shadow.left(address).min(1 << 16);` (draw.rs:1980), not the stored `size`.
- Why it costs: a null UAV barrier waits for every earlier UAV write of the list before the next draw/dispatch; the transitions add more. The 1 MiB buffer (`const SIZE: u64 = 1 << 20;`, 12653) holds 16 root views of 64 KiB before `card_constants_at` returns `None` and the bind falls back to a CPU fill (which may then settle, rank 3).
- Re-read: host.rs:12625-12699; draw.rs:1592-1660 (aligned views are bound in place, `CARD_CONSTANTS[which]` at 1615; only misaligned ones are copied), 1966-2001.
- How sure: mechanism certain; how many binds a frame take this path is only in the `CARD_CONSTANTS` counters, so "high" is not established.
- Fix direction: batch a list's card-constant copies into its prelude (one barrier pair), and size root-view copies by the engine's stored size.

### 12. Depth twin copies and the plane pass around title UAV barriers on depth textures
- What the code does: `twin_in`/`twin_out` call `record_twin_copy(&self.list, depth, twin, sub, colour);` (host.rs:12275); out of UAV, for a depth plane, also `record_plane_pass(&self.list, &depth.texture, &plane.texture);` (12321) with the whole texture taken to depth-write and back (12318-12323), and the list's state replaced at the next draw (`pass_state`, 12325). A twin with a stencil plane is copied whole (12255-12266).
- Why it costs: copies of the whole depth texture (or its subresources) both ways plus a full-screen depth write and several barriers; the console writes the depth texture directly.
- Re-read: host.rs:12239-12334, 3559-3578 (the shortcut says "a handful a frame"); callers barriers.rs:1057, 1070.
- How sure: mechanism certain; count per frame only from the comment; texture sizes are the title's.
- Fix direction: copy only the subresources the barrier names; skip the copy-out when the twin was not written; use a typed UAV alias of a typeless depth resource where the translated shaders allow.

### 13. Copy-queue batches sorted per submission
- What the code does: `copy_send_refs` calls `let mut runs = copy_stream::prepare(copies.len(), info, || copy_runs(copies));` (host.rs:8367); `linear` accepts only globally ascending destination pointers (copy_stream.rs:20), otherwise `copy_runs_core` builds an item vector and either returns one run of all copies (`if n >= 16 && ordered_copies(items) {` / `return vec![(0..n).collect()];`, host.rs:711-712) or sorts `items.sort_unstable_by_key(|&(to, at, _, _)| (to, at));` (716) and plans clusters; then `emit` sorts each run again: `run.sort_unstable_by_key(|&i| {` / `let c = info(i);` / `(c.0, c.1, c.2)` (copy_stream.rs:68-70), with the key closure evaluated for both sides of each comparison.
- Why it costs: ~12,000 copies a frame sorted at least once on the submitting thread under the submission lock, with allocation of run vectors.
- Re-read: host.rs:629-723, 8339-8431; copy_stream.rs:1-110.
- How sure: certain mechanism; how often `linear` fails is not in the code.
- Fix direction: emit per destination in ascending order at the producers so `linear` holds; build `(key, index)` once (or `sort_by_cached_key`); let `ordered_copies`' proof skip the second sort.

### 14. Per-submission planning re-walks every step several times
- What the code does: `plan_card_order` builds `let mut items: Vec<Item> = Vec::new();` over every step of every list (6434-6458), then iterates it several more times (6464-6474 and the main loop); `late_blocked` clones the line's ranges and walks all steps (6860-6968), a second time after the asking (11040); `stale_under_flights` (11055), declared writes and `Touch::of` walk them again. Per list, when any wait is planned: `let waits: Vec<(usize, usize)> = PLANNED.with(|p| {` then `p.borrow().values().filter_map(|v| match v {` (11076-11077) scans the whole plan. Per step at run time: `PLANNED.with(|p| match p.borrow().get(&(step as *const Step as usize)) {` (13433, 13470; 13506 likewise) with no `is_empty` short cut (unlike `planned()`, 6355-6359).
- Why it costs: tens of thousands of steps a frame visited 6-8 times plus a hash lookup each, on the submitting thread under the submission lock; the profile comment at 6461-6463 found one such search at 1.9 % of that thread.
- Re-read: host.rs:6344-6473, 6855-6968, 11035-11097, 13396-13540.
- How sure: certain mechanism; step counts from comments (12614, 13418).
- Fix direction: classify each step once at record time into a per-list summary; build a list→waits table in `plan_card_order`; skip lookups when the plan is empty; reuse one Items buffer.

### 15. Every recorded title copy clears the list's refresh memo
- What the code does: `defer_copy` pushes the step then `deferred.refreshed.clear();` and `self.refresh_epoch.fetch_add(1, Ordering::Relaxed);` (host.rs:12621-12622); `defer` does the same (13334-13335).
- Why it costs: every later draw of the list re-asks and re-queues refreshes of ranges it already asked for, which feed the per-copy flushes of rank 1; clearing a large hashbrown set also writes its whole control array.
- Re-read: host.rs:12609-12623, 13329-13336.
- How sure: certain mechanism; how often copies interleave with draws in a list is not in the code.
- Fix direction: invalidate only memo entries whose range meets the copy's destination.

### 16. Title lists cut at each memory-value wait
- What the code does: at a wait after recorded work, `cut_with` takes a fresh host list (`let Some(fresh) = make_fresh() else {`, list.rs:494), `current.close();` (504), keeps the old part with its waits (509-512) and replays the state on the new one (`.replay(host);`, 518); at submission each part with waits is a separate `Held::Value` + `Held::Run` (queue.rs:350-355).
- Why it costs: per cut a list close/open, a state replay, re-binds of pipeline/roots/heaps at the next draw, another host list and a CPU poll of the value before the next part runs; the console waits in-stream.
- Re-read: list.rs:465-533; queue.rs:281-365 (comment 274-276: "a compute list of 433 commands with 13 waits").
- How sure: certain mechanism; cuts per frame not counted in the code.
- Fix direction: translate waits another queue's fence can satisfy into host queue `Wait`s between ECL groups; avoid re-binding heaps/roots on the new part.

### 17. A committed buffer per same-buffer copy and per misaligned footprint source
- What the code does: `if std::sync::Arc::ptr_eq(&from, &to) {` ... `let Some(through) = host.uav_buffer(crate::hostmem::Pool::Bind, len) else {` (list.rs:1226-1229), and likewise at 1504; `uav_buffer` always calls `self.device.CreateCommittedResource(` (host.rs:17849), `crate::residency::set_resource(...)` (17861) and `crate::made::at("card buffer", size);` (17825), which locks a global `Mutex<HashMap>` (made.rs:26-32).
- Why it costs: made.rs:4-10: on Microsoft's runtime each committed buffer is a graphics-kernel allocation mapped and unmapped with paging work, and the driver then makes queues wait on a fence ("230 allocations a second, 580 paging operations, each queue told to wait eight times a frame").
- Re-read: list.rs:1219-1248; host.rs:17819-17869; made.rs:1-32.
- How sure: certain per call; number of such copies a frame not in code (`made::log` line).
- Fix direction: take the intermediate from the list's scratch or a pooled UAV buffer (`crate::heaps::buffer`); copy directly when the ranges do not overlap.

### 18. A new upload buffer per footprint copy
- What the code does: `HostList::upload` is `let (buffer, data) = host.upload_buffer(Pool::Upload, size)?;` with the shortcut "one buffer per copy; pool them once uploads are frequent." (host.rs:12932-12934); `upload_buffer` first tries `if let Some(buffer) = crate::heaps::buffer(` (14319) — a placed resource in a heap of ours plus `Map` — and only then `CreateCommittedResource` (14357).
- Why it costs: a resource creation, private data and a map per texture upload, freed at the list's reset; bursts with streaming. Smaller than the slice reports say: the common path is placed, not a kernel allocation.
- Re-read: host.rs:12929-12938, 14311-14385; comment 2236-2238 ("42,607 upload buffers, 77.9 GB, in five minutes of one run").
- How sure: mechanism certain; per-frame count only from that comment (which counts all `upload_buffer` callers).
- Fix direction: sub-allocate from the list's scratch chunks with a large-chunk class for big footprints.

### 19. `retire` takes two global locks and boxes per replaced descriptor resource
- What the code does: unless the card is idle, `let mut win = SUBMIT_WINDOW.lock().unwrap_or_else(|e| e.into_inner());` (host.rs:1531), SeqCst loads, then `let mut retired = RETIRED.lock().unwrap_or_else(|e| e.into_inner());` and `retired.push((started, Retired(Box::new(object))));` (1546-1551) with `RETIRED_QUEUED.fetch_add(1, Ordering::SeqCst);` (1552). Called from `HostHeap::keep`/`keep_shown` whenever a slot's resource changes and from `release` for every old resource of a dynamic range given back (descriptor/host.rs:1394-1405, 1476-1512).
- Why it costs: on the recording threads, two global mutexes shared with the submitter (`SUBMIT_WINDOW` is taken by every submission start) and an allocation per call.
- Re-read: host.rs:1520-1610; descriptor/host.rs:1390-1512 (`keep_shown` already skips same-resource writes, 1502).
- How sure: certain per call; resource-changing writes per frame are counted only in `RETIREMENTS[1]`.
- Fix direction: retire into a per-thread batch stamped with `STARTED`, handed over once per list or submission.

### 20. The card clock is always on
- What the code does: `card_clock()` makes two fences and four threads on first use with no switch (host.rs:7965-8003); `card_sent` per list sent locks `clock.state`, runs `let _ = unsafe { self.queues[queue].Signal(&clock.fences[queue], state.sent[queue]) };` and `clock.sent[queue].notify_one();` (8924-8936); `order` pushes a wait and notifies another thread (10223-10229).
- Why it costs: one more queue `Signal`, a mutex and a thread wake per send, on the submitting thread, for the frame line's idle figures.
- Re-read: host.rs:7965-8003, 8915-8937, 10207-10231; callers listed by 021-F10 (8204, 8282, 8670, 8827, 8907, 9278, 9316, 9560, 9716, 10151, 10757, 10789, 11317, 11398).
- How sure: certain; sends a frame estimated. The three slice reports rated it low; at 30-60 sends × a few µs it is in the medium band.
- Fix direction: gate behind a statistics switch, or derive idle time from the host fences already signalled.

### 21. Reflex pre-tick sleep on by default
- What the code does: `static WANTED: AtomicU8 = AtomicU8::new(Mode::On as u8);` (reflex.rs:143); `tick_begin` (called from apps/larp/src/hooks.rs:1261 per game tick) does `unsafe { (api.sleep)(api.device as *mut c_void) != 0 }` (397) when `sleep_enabled()`, which is on unless `LARP_REFLEX_SLEEP` says off (363-383); the settings default (`None`) maps to `Mode::On` (larp-hle settings.rs:327-331).
- Why it costs: the driver holds the update thread before each tick; its own doc (367-371) says turning it off allows "one queued frame ahead so copy-queue work can overlap with graphics work instead of waiting behind the pre-tick sleep". The markers it times from (tick, origin, present) do not bracket the layer's late host submissions.
- Re-read: reflex.rs:117-175, 349-423; settings.rs:322-331; docs/environment-variables.md:83 (says the same trade-off).
- How sure: on by default, certain; the sleep length is the driver's ("Reflex: N sleeps" log line).
- Fix direction: measure with `LARP_REFLEX_SLEEP=0`; if it costs, default it off, or mark the host submissions for the driver.

### 22. The memory-value watcher polls every 100 µs
- What the code does: `const VALUE_WATCH: std::time::Duration = std::time::Duration::from_micros(100);` (queue.rs:184); while a queue stands at an unmet value, the watcher does `std::thread::sleep(VALUE_WATCH);` (211), try-locks `WAITING` and each queue's `held`, reads the wait's memory and calls `release_held(false, Releaser::Watcher)` (213-229).
- Why it costs: the title's CPU gate word is stored "with no call of ours behind the store" (189-193), so the frame's gated graphics work is released only at the next poll (100 µs plus timer slack) or forced at the present; meanwhile up to 10,000 wake-ups a second.
- Re-read: queue.rs:177-252, 385-528 (`stands_at_value(at_value)` at 527).
- How sure: mechanism certain; whether the GPU is idle at that moment (so the delay is GPU time) needs a trace.
- Fix direction: watch the gate with `WaitOnAddress` or a write-watch on its page, or spin briefly then sleep on an event.

### 23. `card_before` builds a set of every object of every live compute flight
- What the code does: inside `self.flights(crate::queues::COMPUTE, 0, |flights, waited| {` (which holds the line lock), `let mut named: Option<FastSet<usize>> = Some(FastSet::default());` then `t.held.iter().chain(t.reads.keys()).chain(t.writes.keys()).chain(t.steps.keys()).chain(t.card.iter()).copied(),` into it (host.rs:9120-9127), before `if declared.is_empty() && dirty.is_empty() && copies.is_empty() {` / `return None;` (9149-9150); the set is then used for a few lookups (9178-9181) and the wait is issued either way (9183).
- Why it costs: hashing all of each flight's touched objects every submission while holding the lock the landing thread needs, often for nothing.
- Re-read: host.rs:9110-9186, 10411-10436.
- How sure: certain mechanism; touch-map sizes not in code.
- Fix direction: move the early-out first and test the few dirty copies against each flight's maps directly.

### 24. A WHY_READ settle re-scans the submission's steps under `LINE` at each landing
- What the code does: `relay_wait` evaluates `done(&line)` with the line guard held, once and after every `LINE_LANDED` wake (host.rs:7204-7219); with `|line| blocked_by(&line.written, &line.by_copy, runs, false).is_none()` (10914, 11044) that walks every step of every list, locking each list's `deferred` (6938-6958).
- Why it costs: the landing thread needs `LINE` to land the next flight, which is what the settle waits for; each evaluation delays it by a full scan.
- Re-read: host.rs:7199-7229, 6855-6968, 10908-10919.
- How sure: certain mechanism; only inside settles (rank 3), so smaller than the report implies.
- Fix direction: reduce the submission to the set of in-air ranges it reads before waiting and test that set.

### 25. A prelude list with a global UAV barrier per list with card fills
- What the code does: `prelude` opens a side list (`self.open_side(LEASE_PRELUDE, list).and_then(|()| {`, host.rs:12353), records `Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,` (12361), the fills' copies and a transition per chunk, closes it, and the submission puts it ahead of the list (11107-11109).
- Why it costs: one more host list per affected list in the ECL (allocator lease, reset, close) and a GPU wait for all earlier UAV work at its start.
- Re-read: host.rs:12336-12387, 11097-11109.
- How sure: certain; how many lists a frame have card fills is in `FILL_LATE[5]` only.
- Fix direction: one prelude per submission ahead of the first list that needs it, with one barrier.

### 26. Split dispatches: a clamp dispatch, a global barrier and two pipeline switches each
- What the code does: dispatches of programs in `OVER` (`if OVER.binary_search(&hash).is_ok() { return None; }`, indirect.rs:609-610) go through `crate::indirect::bound_split(list, (&args.buffer, offset))` (draw.rs:6988), which records the clamp (indirect.rs:462-470) and the `Wait::ClampAfter` global barrier `sync: [SYNC_COMPUTE_SHADING, SYNC_EXECUTE_INDIRECT],` (barriers.rs:939); afterwards `self.host_pipeline = 0;` and `self.host_roots[1] = 0;` (draw.rs:7009-7010) force the title's pipeline and roots to be set again.
- Why it costs: a global compute drain plus a tiny dispatch and state re-binds per split dispatch.
- Re-read: indirect.rs:454-470, 600-613; barriers.rs:924-948; draw.rs:6954-7015.
- How sure: certain mechanism; split dispatches per frame not counted in the code.
- Fix direction: batch a list's clamps into one dispatch at an already-ordered point, or a buffer barrier on the scratch range.

### 27. Each submission's queue waits on the copy queue right behind the copies
- What the code does: `behind_copies` signals the copy fence and, if not reached, `if let Err(e) = unsafe { self.queues[queue].Wait(&self.copy_fence, value) } {` (host.rs:8501), called from the submit path right after the submission's copies were queued.
- Why it costs: if the consuming queue reaches the wait before the DMA engine is done, it idles; with work sent ahead (up to 256 lists, 5229) that happens only when the GPU has caught up with the CPU.
- Re-read: host.rs:8465-8542.
- How sure: mechanism certain; whether queues reach these waits idle is counted in `COPY_WAITS[1]` and the card zones, not in code.
- Fix direction: send uploads earlier (at unmap/write time or one submission ahead).

### 28. Pooled host lists keep their device buffers for the session
- What the code does: `card_constants_at` makes `host.uav_buffer(Pool::Bind, SIZE)` with `const SIZE: u64 = 1 << 20;` on first use (host.rs:12653-12662); `clear()` only resets its cursor `(c.1, c.2) = (0, false);` (12039); `budget` makes `host()?.shared_buffer(Pool::Bind, 256)?` (13019) and `make_card_budget` `host()?.uav_buffer(Pool::Bind, 256)?` (13076), both committed (≥64 KiB each); `indirect_scratch` doubles and never shrinks (13153-13157). Lists are pooled up to `const IDLE_MOST: (usize, u64) = (1024, 256 << 20);` (list.rs:305).
- Why it costs: device memory held per list whether or not the list uses it again; with 887 lists alive in one run (comment 4924) the upper bound is about 1 GB.
- Re-read: host.rs:12019-12049, 12647-12665, 13007-13079, 13139-13177; list.rs:285-324.
- How sure: certain mechanism; how many lists ever touched card constants or the clamp is not in code.
- Fix direction: lease these from shared pools on first use and give them back in `clear()`, as scratch chunks are; cap idle lists near recent peak use.

### 29. Driver background shader recompilation left running
- What the code does: the device is created and the comment says "The runtime's background work (the driver compiling shaders again on the "D3D Background Thread"s, for minutes after pipelines were made or loaded) is left as it is: while those threads ran, the same shot took 1,000-1,200 ms a frame, and 830-950 ms from the moment they stopped (one run)" (host.rs:3111-3115); grep finds no `SetBackgroundProcessingMode` in the crates.
- Why it costs: those threads compete for CPU with the title and the layer for minutes after loading 94,000 pipelines.
- Re-read: host.rs:3099-3128; grep `SetBackgroundProcessingMode|BACKGROUND_PROCESSING` (no match).
- How sure: certain that it is not controlled; the 15-25 % figure is one run at ~1 s frames.
- Fix direction: `ID3D12Device6::SetBackgroundProcessingMode` (hold background work during play, allow it on loading screens), measured both ways.

### 30. Once a minute, a working-set walk on the presenting thread
- What the code does: `Host::present` → `p.meter.frame(p.hwnd)` (16987, 17118) → `frame_at`'s once-a-second report → `crate::shadow::memory_line();` (14975), which once a minute logs `crate::host::private_resident() >> 20` (shadow.rs:1698); `private_resident` asks `PROCESS_MEMORY_COUNTERS_EX2` and returns `c.private_working_set` (host.rs:2310-2312).
- Why it costs: the code's own comment on the same counter: "a walk of every page of the working set (the system counts `PrivateWorkingSetSize` so), several ms at 30 GB and more, a late present then an early one" (2263-2266); it grows with the working set over a session.
- Re-read: host.rs:2259-2320, 14960-14978; shadow.rs:1673-1705.
- How sure: certain; size depends on the working set.
- Fix direction: use `private_bytes()` there, or compute the figure on a background thread.

### 31. The sweep runs inline on the submit thread under the submission lock
- What the code does: `Host::sweep` (called from `submit`, 10922, under `submitted`) runs `sweep()` when `should_sweep_before_submit(behind, now, SWEPT...)` (10840-10841), i.e. `!behind || now > last_swept + SWEEP_SETTLE_MS` (1205); `sweep` rate-limits its body to once a second and calls `crate::shadow::let_go_idle();`, `crate::shadow::trim_uploads(finished, now);`, `crate::heapfeed::trim_uploads(finished, now);` (1224-1228).
- Why it costs: a periodic stall of the frame's submitting thread, with other submitters waiting on the lock, of whatever those functions cost (outside this area).
- Re-read: host.rs:1202-1229, 10824-10844.
- How sure: certain placement; size cannot tell from this area.
- Fix direction: run it on a background thread against `finished()`, taking the submission lock only for the hand-off.

### 32. A mip level read back for a title CPU reader waits for the whole graphics queue
- What the code does: `read_now` records the copy on the graphics queue behind everything sent so far, signals its own fence and blocks: `wait_card(event, "a mip level read back");` (host.rs:9563), under a global mutex (9520-9522); then `.to_vec()` (9579) and the caller re-packs with `tight` (mips.rs:2387).
- Why it costs: the asking title thread waits for up to a frame or more of queued GPU work.
- Re-read: host.rs:9495-9583; mips.rs:2304-2389; apps/larp/src/mips.rs:39-50 (callers: the CPU sampler view fills, kept for the process's life, and the wind's read-backs).
- How sure: certain; occasional, not per frame (the readers keep their images).
- Fix direction: keep a CPU copy of levels the title reads back, or read on the copy queue behind only the texture's last upload.

### 33. Fallback reads of partly unmapped title memory
- What the code does: after a failed bulk read, `if !title_dst && len >= 64 << 10 {` / `read_sparse(src, dst, len);` / `} else {` / `read_pieces(src, dst, len, !title_dst);` (host.rs:13914-13917); `read_sparse` asks `let size = unsafe { VirtualQuery(at.cast(), &mut info, size_of_val(&info)) };` per region (13939); `read_pieces` retries per 64 KiB, then per 4 KiB (13982-13999).
- Why it costs: comment 13847-13849: "Asking `VirtualQuery` first cost about 2 ms per copy in the title's big pools"; a sparse source refreshed every submission would pay that each time; the answer is never cached (13923-13924).
- Re-read: host.rs:13904-13999.
- How sure: cannot tell: how often copies fail is counted only in diagnostics (`C::Fallbacks`).
- Fix direction: track the title's tile/page mappings and skip known holes.

### 34. A frame-origin poll sleeps its whole time-out after a missed tick
- What the code does: the "already happened" shortcut is `if limit >= wait && tick > last(kind).load(Ordering::Relaxed) + 1 {` (frame.rs:144); a shorter `limit` then takes `let hr = if wait > limit {` / `std::thread::sleep(limit);` / `TIMEOUT` (149-151) even though the tick was missed (frames of ~31 ms against a 16.7 ms clock miss one every frame).
- Why it costs: the title's frame thread sleeps `timeout_ms` per poll; the doc says the title "polls the origin with "token on time-out" (starting its next frame at once)" (frame.rs:5-6).
- Re-read: frame.rs:1-33, 97-189.
- How sure: cannot tell: the title's poll time-out is not in the code (zero cost if it polls with 0).
- Fix direction: apply the missed-tick shortcut regardless of `limit`.

## Only with a switch or in diagnostics builds
| title | where | which switch or build | cost when on | ids |
|---|---|---|---|---|
| Per-draw clock read and shared-counter add on the recording threads | crates/larp-gpu/src/framewaits.rs:96-102; list.rs:2377-2382 | `LARP_CARD_TIMES` (gate `cardzones::times()`, a OnceLock) | est. 7,000-8,000 draws × (QPC + contended RMW) ≈ 0.3-1.4 ms a frame across recording threads | 016-F1 |
| Global `FENCES` mutex nested in each fence's waiter lock, linear retain over up to 4,096 pending signals | crates/larp-gpu/src/framewaits.rs:173-205; fence.rs:138-142 | `LARP_CARD_TIMES` | est. ~10^5 compares a frame (~0.1 ms) inside `fence.waiters` | 016-F2 |
| Linear scan of 256 slots per title `Sleep` | crates/larp-gpu/src/framewaits.rs:225-236 | `LARP_CARD_TIMES` | tens to hundreds of ns per `Sleep(0)` spin pass | 016-F3 |
| Global mutex and string compares per bind of a cast-view command | crates/larp-gpu/src/formatviews.rs:128-136 | `diagnostics` feature | serialises recording threads on such binds | 015-F8 |
| Small Vecs and a boxed `Arc` per FSR upscaler dispatch | crates/larp-gpu/src/fsr.rs:417-431, 475 | FSR selected as upscaler (shipped uses DLSS) | < 1 µs a frame | 016-F4 |
| FSR mask textures transitioned to compute-read and back around each dispatch | crates/larp-gpu/src/fsr.rs:417-424, 468-470 | FSR selected as upscaler | four texture barriers a frame, a few µs GPU | 016-F5 |
| Synchronous submissions: every submission waits for the card (INFINITE) under the locks; `card_back` waits for the whole graphics queue per submission with flagged pieces | crates/larp-gpu/src/host.rs:11387-11441, 11553, 10138-10160; queue.rs:320-331, 475-492, 799-807 | `LARP_GPU_TIMING` (`late()` = `!timing_on()`, host.rs:3999-4001, 5077); also a present read back at once, start-up builds, capture | no CPU/GPU overlap: frame = CPU + GPU time | 021-F5, 022-F18, 040-F8 |
| A UTF-16 Vec and a String per draw/dispatch for markers | crates/larp-gpu/src/host.rs:12431-12452 | `LARP_D3D12_DRED` (and diagnostics builds per noted command) | ~10k allocations and markers a frame | 022-F19 |
| Four full-size copy textures for the colour without the interface, kept for the session | crates/larp-gpu/src/hudless.rs:82-88, 235-246 | frame generation on (`wanted()` needs `dlssfg::generated_each() != 0`, hudless.rs:58; draw.rs:6499) | 4 × 33-66 MB = 133-265 MB of card memory, never freed after FG is turned off | 025-F6 |
| A full-frame `CopyResource` and two barriers per frame | crates/larp-gpu/src/hudless.rs:175-181 | frame generation on | 33-66 MB read+write (~70 µs) a frame | 025-F7 |
| `host_resource` lookup under a per-resource mutex per single-target depth-less draw | crates/larp-gpu/src/hudless.rs:123-128 | frame generation on | ≤ tens of µs a frame | 025-F8 |
| Global `SEEN` mutex per non-composite draw into a presented texture, even after the log cap | crates/larp-gpu/src/hudless.rs:131-150 | frame generation on | negligible | 025-F9 |
| One NVAPI CPU-visible heap per buffer | crates/larp-gpu/src/host.rs:17770-17798 | NVAPI CVV option (settings `NvapiCvv`, default off: larp-hle settings.rs:343) | a heap and residency call per window buffer, BAR aperture waste | 024-F4 |

## Rejected or downgraded
| slice finding id | what it claimed | why it is wrong or smaller, with the lines that show it |
|---|---|---|
| 020-F6 | "Sweep settle drains every flight every 5 s" (medium, periodic hitch) | wrong: `Host::sweep` runs `sweep()` with no settle when flights stay in the air past `SWEEP_SETTLE_MS` ("run sweep without draining the GPU pipeline", host.rs:10834-10842; `should_sweep_before_submit` 1204-1206). The comment at 6128-6133 is stale. The inline sweep itself is rank 31 (021-F18). |
| 015-F3 | `Held` map never pruned outside the asked range, grows with streamed chunks (medium) | smaller: entries are keyed by final-range start and a reused start is overwritten with the new generation (`if entry.0 != f.generation { *entry = (f.generation, Vec::new()); }`, finals.rs:764-766), so the map is bounded by the distinct final starts within the copy's span; the full `retain` walk per refresh (753-756) stays — low |
| 021-F1 | every layer send makes graphics wait for compute (high) | smaller: confirmed (host.rs:10454), but the two host queues are both DIRECT (queues.rs:82), so the cross-queue overlap it removes is limited; size cannot be shown from code — medium (rank 8) |
| 022-F5 | card-constant copy per bind with a global UAV barrier (high) | smaller: only misaligned views are copied (aligned ones are bound in place, draw.rs:1614-1616); count per frame only in `CARD_CONSTANTS` — medium (rank 11) |
| 021-F6 | relay fallback fetch blocks the lander on the graphics queue (medium) | rarer: taken only when in-flight slots overflow or a plan lacks a ticket; the measured run had "none fetched the old way, none overflowing the slots" (host.rs:4532-4533) — low |
| 026-F5 | a legacy barrier naming a buffer becomes a null UAV barrier that serialises all work (medium) | smaller: confirmed (list.rs:1103-1106), but it replaces a barrier the title placed at that point anyway; a buffer UAV barrier and a null one are both a wait for prior shader work on the queue in practice [INFERENCE about drivers]; the CPU part is a small Vec — low |
| 025-F6 | four hudless textures held for the session (medium) | does not apply to the shipped program: frame generation is off, and `wanted()` is false then (hudless.rs:58; draw.rs:6499) — moved to the switch table |

## Low findings
- `finals::refresh` allocates Vecs and clones Arcs per call, relocks `Held` per part | crates/larp-gpu/src/finals.rs:740-792 | 015-F4
- `Held` map walked whole by `retain` on every refresh (bounded; see Rejected) | crates/larp-gpu/src/finals.rs:751-766 | 015-F3
- Per-class `[min, max)` bounds let probes inside a busy heap fall through to the `FINALS` RwLock | crates/larp-gpu/src/finals.rs:326-370, 516-540 | 015-F5
- `fence::set` calls `SetEvent` and `framewaits::reached` under the fence's lock and always `notify_all`s | crates/larp-gpu/src/fence.rs:138-154 | 015-F6
- Fills held for the close copied one at a time through `copy_mapped` | crates/larp-gpu/src/fillclose.rs:93-115 | 015-F7
- `bury` re-partitions the retired lists at each landing and drops `RETIRED` objects on the landing thread | crates/larp-gpu/src/host.rs:1648-1706 | 018-F4
- Submitters spin then `yield_now` while an idle retire drops an object | crates/larp-gpu/src/host.rs:413-438 | 018-F6
- `SubmitWindow::drain_ready` repartitions pending lists at each submission start | crates/larp-gpu/src/host.rs:285-306 | 018-F7
- `host_ram_ok` calls `GlobalMemoryStatusEx` per card-copy decision | crates/larp-gpu/src/host.rs:1092-1100 | 018-F8
- `trail` formats a String and takes a global lock per pipeline creation (start-up) | crates/larp-gpu/src/host.rs:1796-1803 | 018-F9
- Compare/fetch shaders move one dword per load/store and reduce serially in thread 0 | crates/larp-gpu/src/host.rs:4459-4492, 4618-4656 | 019-F2
- Every Run/Host/HostRead step is a boxed closure | crates/larp-gpu/src/host.rs:4753-4758 | 019-F6
- Global `SPARE` scratch-chunk mutex, linear search and `Vec::remove` | crates/larp-gpu/src/host.rs:4200-4271 | 019-F7
- Up to 128 MiB of spare scratch chunks kept, never trimmed | crates/larp-gpu/src/host.rs:4139-4216 | 019-F8
- Card-copy landing builds SipHash sets, ticket HashMaps and per-piece flag Vecs, and scans `brought` per fetched piece | crates/larp-gpu/src/host.rs:5216-5218, 9619-9646, 9838-9890 | 019-F9, 021-F7, 021-F14
- Range merges deduplicate with linear `find`/`Vec::contains` (quadratic) per flight/submission | crates/larp-gpu/src/host.rs:5253-5382, 7631-7635, 9958-9972, 11326-11340 | 019-F10, 020-F11, 021-F8, 022-F13
- Readback-object bytes sent as an extra graphics-queue ECL opened with a null UAV barrier | crates/larp-gpu/src/host.rs:8169-8218, 8252-8282 | 020-F5, 021-F21
- In-air range vectors cloned under `LINE` 2-3 times per submission; owners deduplicated linearly | crates/larp-gpu/src/host.rs:6402-6418, 6862-6868 | 020-F7
- Every constant view takes the global `IN_AIR` RwLock (twice when it meets) | crates/larp-gpu/src/host.rs:6143-6171 | 020-F8
- Quadratic rescans in `plan_card_order` for copies/refreshes meeting in-air writes | crates/larp-gpu/src/host.rs:6496-6646 | 020-F9
- `Touch` built per submission with maps of Vecs, boxed, then met against every in-air flight of the other queue | crates/larp-gpu/src/host.rs:5554-5774 | 020-F10
- Line range sets re-sorted/rebuilt from all flights at each landing under `LINE` | crates/larp-gpu/src/host.rs:6815-6843, 7316-7321, 7725-7734, 10042-10065 | 020-F12, 021-F9
- Finished small lists in the pool keep their held host copies until reused | crates/larp-gpu/src/host.rs:8010-8018 | 020-F13
- `flights()` allocates Vecs under the line lock per send decision | crates/larp-gpu/src/host.rs:10416-10436 | 021-F2
- Relay fallback fetch blocks the lander on the graphics queue (rare; see Rejected) | crates/larp-gpu/src/host.rs:9700-9720 | 021-F6
- `texture_drain`/`object_send` dedupe with a fresh BTreeSet per submission | crates/larp-gpu/src/host.rs:8608-8618, 8857-8867 | 021-F12
- Each class of layer upload is its own list and ExecuteCommandLists | crates/larp-gpu/src/host.rs:8256-9309 | 021-F13
- Fetch read-back buffers only grow, kept for the session | crates/larp-gpu/src/host.rs:9671-9674, 10130-10134 | 021-F15
- `execute_late` back-pressure at 256 lists in the air (where a GPU-bound frame waits) | crates/larp-gpu/src/host.rs:10728-10738 | 021-F19
- `card_before` clones declared ranges and holds `QUEUE_ORDER`/`CARD_WORK` across recording and ECL | crates/larp-gpu/src/host.rs:9114-9447 | 021-F20
- `mips_send` linear texture search per op and one barrier call per op | crates/larp-gpu/src/host.rs:8713-8773 | 021-F22
- Card-copy work compiles two FXC shaders at first use and maps ~66 MiB of read-back memory for the session | crates/larp-gpu/src/host.rs:8942-9098 | 021-F23
- RTV/DSV descriptors created anew at every target set and every clear | crates/larp-gpu/src/host.rs:11760-11813; list.rs:1792-1797, 1845-1850 | 022-F14, 026-F12
- A fresh buffer per scratch request over 4 MiB, not pooled | crates/larp-gpu/src/host.rs:12975-12983 | 022-F15
- Frame-wide counters bumped from every wide worker and step | crates/larp-gpu/src/host.rs:13591-13592, 13742-13743, 13759-13760, 13826 | 022-F20
- Small allocations and clones per submission and per list | crates/larp-gpu/src/host.rs:11067-11068, 11202, 11264, 11323-11325, 12842-12844, 12897-12899 | 022-F21
- Linear pointer scans in per-list vectors | crates/larp-gpu/src/host.rs:12176-12205, 12364-12370, 12742-12748, 12884-12892, 13196-13201 | 022-F22
- The caption thread polls every 100 ms for the session | crates/larp-gpu/src/host.rs:15010-15028 | 023-F6
- Per-present meter work; every 5 s `made::log` drains a global map and `format!`s eagerly although its line is debug-filtered | crates/larp-gpu/src/host.rs:14660-14994; made.rs:35-61 | 023-F7
- The present copies/draws the picture into the back buffer in a submission of its own | crates/larp-gpu/src/host.rs:17016-17094 | 024-F2
- DXGI `Present` may block inside the title's present hook (no latency waitable) | crates/larp-gpu/src/host.rs:16905-17117 | 024-F5
- Small Vec allocations per present | crates/larp-gpu/src/host.rs:16867-16881, 16969, 17022-17027, 17084-17086 | 024-F6
- `QueryVideoMemoryInfo` twice a frame (cached per frame) | crates/larp-gpu/src/host.rs:17423-17458 | 024-F7
- `owned_title_buffer` casts to `ID3D12Device10` per call | crates/larp-gpu/src/host.rs:17880 | 024-F8
- Clamp shader's diagnostics atomics run in release; per-list boxed read-back closure | crates/larp-gpu/src/indirect.rs:249-277; host.rs:13015-13060 | 025-F4
- `bounded` binary-searches two string tables per group-based indirect dispatch | crates/larp-gpu/src/indirect.rs:608-613 | 025-F5
- Each committed resource gets a boxed COM tag, `SetPrivateDataInterface` and (textures) `GetResourceAllocationInfo` | crates/larp-gpu/src/hostmem.rs:181-192, 227-242 | 025-F10
- Panel reads take D3D12MA's budget lock four times a second | crates/larp-gpu/src/hostmem.rs:331-343, 400-403 | 025-F11
- Legacy barrier naming a buffer becomes a null UAV barrier; a Vec per call (see Rejected) | crates/larp-gpu/src/list.rs:1090-1129 | 026-F5
- About ten range lookups (several RwLocks) per title buffer copy before choosing a path | crates/larp-gpu/src/list.rs:1169-1192 | 026-F6
- Global `WAITED` `Mutex<HashSet>` per waited value write and per wait, never cleared (bounded by the title's fence slots) | crates/larp-gpu/src/list.rs:531-554, 2668-2675 | 026-F7
- `allocate_upload` heap-allocates and zero-fills each block, copied again at submission | crates/larp-gpu/src/list.rs:2071-2091 | 026-F8
- A dropped `ExecuteIndirect` takes a global mutex and scans a Vec per call | crates/larp-gpu/src/list.rs:2433-2446 | 026-F10
- Two tiny texture read-backs a frame each take a read-back buffer and a deferred CPU copy | crates/larp-gpu/src/list.rs:1355-1387, 1598-1625 | 026-F11
- Each `release_held` pass re-asks `late_met` for the same standing wait under `LINE` | crates/larp-gpu/src/queue.rs:389-415, 645-656 | 040-F6
- `held.remove(0)` per released item and a `WAITING` clone per pass | crates/larp-gpu/src/queue.rs:391, 416 | 040-F7

## Shortcuts in this area
- crates/larp-gpu/src/dxgi.rs:143 | "shortcut: memory sizes are the title's split (GPU-optimal, standard), not measured; revisit once memory is emulated." | narrows behaviour only
- crates/larp-gpu/src/frame.rs:9 | "shortcut: event offsets are ignored (every event is at the tick); tie the clock to presentation if a title paces by them." | narrows behaviour only
- crates/larp-gpu/src/host.rs:3567 | "shortcut: a view must last until its list has run; with a pass for each command that writes a twin of a depth plane (a handful a frame) the ring is far from coming round." | narrows behaviour only
- crates/larp-gpu/src/host.rs:3891 | "shortcut: the depth plane's twin is not given the plane (that is a pass the other way: the plane read by a shader, the twin as its target). The twin then lacks what draws and clears wrote to the plane since shaders last wrote the twin. In the title nothing writes that plane but the twin's pass (its 192 draws against it only test), so the twin lacks nothing. Counted." | narrows behaviour only
- crates/larp-gpu/src/host.rs:4448 | "shortcut: the final mixing is not one-to-one, so a change in one thread's steps changes its hash before that mixing, not certainly after it." | narrows behaviour only
- crates/larp-gpu/src/host.rs:5167 | "shortcut: ticket 0xffff_ffff reads as [`INFLIGHT_NONE`]; a flagged piece that draws it copies nothing and its landing goes the old way, once every 2^32." | narrows behaviour only
- crates/larp-gpu/src/host.rs:9802-9804 | "shortcut: all or nothing per landing, and a plan whose pieces overflow the slots lands the old way for all its pieces, not only the ones left out." | costs time
- crates/larp-gpu/src/host.rs:12932 | "shortcut: one buffer per copy; pool them once uploads are frequent." | costs time
- crates/larp-gpu/src/indirect.rs:32-35 | "shortcut: the bounds (below 2^23 vertices an instance, 2^26 vertex instances, 65,535 groups per dimension and 2^20 per dispatch, one-dimensional mesh dispatches, the budget) cut legitimate work beyond them; raise them if the title needs more." | narrows behaviour only
- crates/larp-gpu/src/list.rs:495-496 | "shortcut: without a new host list the wait stands before the part it was recorded in." | narrows behaviour only
- crates/larp-gpu/src/list.rs:680-682 | "shortcut: a list the submission names a second time runs again only if it has no wait and its host lists are in the entry being filled; otherwise the second naming is dropped (logged once)." | narrows behaviour only
- crates/larp-gpu/src/list.rs:1955-1958 | "shortcut: timestamps, binary occlusion and pipeline statistics are not run on the host GPU; their results are plausible values, not measured ones (time spans come out as the submission's length). The title resolves none of them." | narrows behaviour only
- crates/larp-gpu/src/list.rs:2343-2344 | "shortcut: dispatches whose group count is in GPU memory (indirect) are dropped; make them ExecuteIndirect when the title uses them." | narrows behaviour only
- crates/larp-gpu/src/list.rs:2391-2392 | "shortcut: signatures that change root arguments are dropped (logged once per signature)." | narrows behaviour only
- crates/larp-gpu/src/list.rs:2480-2482 | "shortcut: the comparison codes are taken to be the comparison functions' (1 never .. 8 always, value against reference); one not known counts as met, and so does memory that is not mapped." | narrows behaviour only
- crates/larp-gpu/src/queue.rs:1164 | "shortcut: every plane whole over the whole window, whatever part and placement its parameters give; the sources expected in the common state." | narrows behaviour only
- crates/larp-gpu/src/queue.rs:1185 | "shortcut: what a queue still holds at a present runs now, whatever its fence or memory value: a wait is not kept across frames." | narrows behaviour only

## Measured-cost comments in this area
- crates/larp-gpu/src/frame.rs:139-143 — blocking wait sleeping on to the next tick "cost 17 ms of every 730 ms frame (one run: "2.0 frame waits sleeping 16.8 ms")".
- crates/larp-gpu/src/host.rs:1038-1040 — host-object use clock "was 4% of the recording threads' samples".
- crates/larp-gpu/src/host.rs:1124-1127 — a run died `E_OUTOFMEMORY` with 1,682 MB commit free but 147 MB RAM resident.
- crates/larp-gpu/src/host.rs:1776-1778 — three device losses each within 5 ms of a pipeline creation.
- crates/larp-gpu/src/host.rs:2236-2238 — "42,607 upload buffers, 77.9 GB, in five minutes of one run".
- crates/larp-gpu/src/host.rs:2251-2252 — "631 lists were alive in one run, each with a prelude it may never use".
- crates/larp-gpu/src/host.rs:2255-2256 — "a host list cost 0.68 MB of private memory in one run: 431 MB for the 632 the title makes at its start".
- crates/larp-gpu/src/host.rs:2262-2266 — `private_resident` "several ms at 30 GB and more, a late present then an early one each time the panel was made (every 250 ms)".
- crates/larp-gpu/src/host.rs:2408-2411 — vkd3d-proton device-removed report timing (failure path only).
- crates/larp-gpu/src/host.rs:3111-3116 — background shader compilation: 1,000-1,200 ms a frame vs 830-950 ms after (one run).
- crates/larp-gpu/src/host.rs:4140-4153 — "some 57 upload buffers of 4 MiB made, zeroed and freed per frame of gameplay" before scratch chunks were shared.
- crates/larp-gpu/src/host.rs:4518-4521 — RTX 3070 Laptop: 140.9 ms a frame waiting for fetches; 81.7 ms a frame in "title memory read" settles.
- crates/larp-gpu/src/host.rs:4532-4536 — RTX 5090: 1,446 pieces (89 MB) a frame merged; relay fetch waits 78.8 → 0 ms; settles 77 → 44 ms a frame; frame 255-310 → 210-232 ms.
- crates/larp-gpu/src/host.rs:4920-4921, 4925-4926 — heap allocation 6% of the recording threads' samples; container growth not measured.
- crates/larp-gpu/src/host.rs:4985-4987 — a 446 ms frame = 134 ms preparing + 194 ms waiting + 78 ms copying back on the one submitting thread.
- crates/larp-gpu/src/host.rs:5033-5035 — card worked ~242 ms; one thread prepared, waited and copied back ~220 ms.
- crates/larp-gpu/src/host.rs:5053-5055 — settling there five times a frame of twelve: 172 ms of 200 ms waiting left.
- crates/larp-gpu/src/host.rs:5221-5225 — LATE_MOST 128 stopped the submitter twice a frame for 92-103 ms; 32 settled three times a frame; 64 1.3-1.7 times.
- crates/larp-gpu/src/host.rs:5832-5835 — 18-34 bottom-of-pipe writes in the air each frame.
- crates/larp-gpu/src/host.rs:6130-6132 — sweep settles: 0.2 a frame, 15 ms a frame of waiting (one run, 3.6 fps).
- crates/larp-gpu/src/host.rs:6195-6201 — 2.0 and 1.0 settles a frame at fills (before `fill_late`).
- crates/larp-gpu/src/host.rs:6258-6259 — 1.0 settle a frame at title copies (0.34 MB read on average).
- crates/larp-gpu/src/host.rs:6280-6281 — every such refresh was of a 4 MiB window over 8-64-byte writes.
- crates/larp-gpu/src/host.rs:6299-6300 — 0.8 and 1.2 settles a frame at refreshes.
- crates/larp-gpu/src/host.rs:6461-6463 — a search of all steps cost 1.9% of the submitting thread.
- crates/larp-gpu/src/host.rs:7713-7716 — comparing every declared view whole "was gigabytes a frame (0.3-0.5 s)".
- crates/larp-gpu/src/host.rs:9242-9243 — a twin "cost the card the copy's size again, 399 MB in one run".
- crates/larp-gpu/src/host.rs:10977-10979 — "preparing" 250 ms for 135 (settle time counted twice).
- crates/larp-gpu/src/host.rs:11462-11464 — the gameplay frame's two 50 ms single-list submissions printed nothing.
- crates/larp-gpu/src/host.rs:11517-11520 — the world's passes declare the same big ranges dozens of times.
- crates/larp-gpu/src/host.rs:12613-12615 — title copies through the kernel: ~480 bytes, 14,042 times a frame, 6.8 MB, "moves 19 ms".
- crates/larp-gpu/src/host.rs:12630-12633 — fills waiting for flights: "52-80 ms a frame in the world".
- crates/larp-gpu/src/host.rs:13352-13354 — big buffers (a 174 MB one) read by most lists of a submission.
- crates/larp-gpu/src/host.rs:13416-13419 — 14,000 refresh/declare steps a frame; a clock read each was part of 2.3% of the submitting thread.
- crates/larp-gpu/src/host.rs:13571-13574 — flushing all at every written range made thousands of write-watch askings a frame.
- crates/larp-gpu/src/host.rs:13601-13605 — sixty copies brought up to date serially: "copies", 45-50 ms a frame.
- crates/larp-gpu/src/host.rs:13629-13632 — searching 4,100 copies per refresh was tens of millions of comparisons a frame.
- crates/larp-gpu/src/host.rs:13846-13849 — `VirtualQuery` first cost ~2 ms per copy; copies ran at 100-200 MB/s.
- crates/larp-gpu/src/host.rs:13878-13883 — `VirtualQuery` was a seventh of the submitting thread (71 of 500 looks).
- crates/larp-gpu/src/host.rs:13964-13967 — copies reached ten guard pages at the bottom of thread stacks.
- crates/larp-gpu/src/host.rs:14193-14198 — under Wine own-process writes are wineserver requests, thousands a second.
- crates/larp-gpu/src/host.rs:14210-14215 — `WriteProcessMemory` put-back cost 1.2-1.9 s a frame for 430-800 pieces, 2 ms each.
- crates/larp-gpu/src/host.rs:15055-15057 — test scenario (~31.5 ms, 8,000 draws), not a product measurement.
- crates/larp-gpu/src/host.rs:17436-17441 — card budget fell from 11,242 MB to ~10,300 MB with the first world frame (seven runs).
- crates/larp-gpu/src/host.rs:18042-18044 — observation of a fault (79 mesh draws stopped at the 45th); not a cost.
- crates/larp-gpu/src/made.rs:9-10 — "230 allocations a second, 580 paging operations, each queue told to wait eight times a frame".
- crates/larp-gpu/src/hostmem.rs:41-44 — a piece costs two atomic adds; read by the panel four times a second (no measurement).
- crates/larp-gpu/src/indirect.rs:73-78 — a CAS per record cost a round per record; atomics in CPU-mapped memory cross the bus (no figure).
- crates/larp-gpu/src/indirect.rs:132-135 — 90 records of 2^24 vertices in one list (observation).
- crates/larp-gpu/src/list.rs:288-292 — "104 host lists made 21.2 ms" a frame.
- crates/larp-gpu/src/list.rs:299-304 — at 128 idle: 45 host lists made a frame, 250 allocations a second, card running packets 8% of the time.
- crates/larp-gpu/src/list.rs:1359-1361 — two tiny float targets read back every frame (80 and 16 bytes).
- crates/larp-gpu/src/list.rs:2486-2494 — `VirtualQuery` on a 1.1 GB block ~8 ms; 1.0-2.2 s of every cutscene frame.
- crates/larp-gpu/src/queue.rs:198-200 — with the gate store after the last look, no frame followed (five runs).
- crates/larp-gpu/src/queue.rs:264-271 — holding a submission whole: ~2.5 s before the present every frame (four runs: 2.4-2.9 s).
- crates/larp-gpu/src/queue.rs:274-276 — one frame: a compute list of 433 commands with 13 waits.
- crates/larp-gpu/src/queue.rs:326-330 — 3,143 of 15,942 tables refused in one frame.

## Themes and unknowns
- Title-memory coherence on the CPU is the dominant cost of this area. The submitting thread replays title copies through the kernel (rank 1), refreshes host copies, waits for flights whose writes it must read (ranks 3, 6, 24), and the landing thread puts shader writes back with a kernel write per run (rank 2) after fetching 64 KiB pieces (rank 4). The code's own comments trace frames of 200-450 ms down by moving pieces of this to the card; what is left still runs per copy / per run with syscalls.
- One lock serialises everything: `Host::submitted` is held from plan to send, across settles and inline sweeps (ranks 1, 3, 14, 31), and `RELEASING` + `held` are held across whole submissions on whatever title thread signals a fence or presents (rank 5). Any GPU wait inside them becomes a stall for every title thread that submits.
- Global or per-call synchronisation on the recording threads where a list is single-threaded: per-call mutexes (rank 9), pipeline-name sets (rank 10), `retire` (rank 19), `IN_AIR`, `WAITED`, `made::at`, `SPARE`.
- Emulation work with no console counterpart: depth twins (rank 12), card-constant copies with null UAV barriers (rank 11), prelude barriers (rank 25), clamp barriers (rank 26), list cuts at waits (rank 16), the card clock (rank 20), the compare/fetch (rank 4).
- Per-operation resource creation: committed buffers per copy (rank 17), placed upload buffers per footprint (rank 18), >4 MiB scratch, per-list committed budgets (rank 28) — the made.rs comment ties committed creation to driver paging fences on every queue.
- Growth over a session (the user's "falls further after playtime"): in this area only the working-set walk (rank 30) and memory held by pooled lists (rank 28) grow with time, and both are bounded or periodic; no unbounded per-frame growth was found in these files. The cause of the later slowdown and audio crackle is more likely in settles/stalls whose frequency depends on what the title does (ranks 3, 5, 6) or outside this area (`shadow::let_go_idle`, `trim_uploads`, write-watch).
- Severity changes from my checks: 023-F3 raised (the syscall count is per changed run, not per piece, and it holds the guards' lock); 026-F4 raised (a `Step::Run` settles the whole submission, host.rs:6928/10918); 018-F5/020-F4/021-F10 and 022-F16 raised to medium by the arithmetic; 020-F6 rejected; 021-F1 and 022-F5 lowered.
- Cannot be settled from code, and what would settle it (all already counted by the frame-rate line or diagnostics): settles per frame by reason (`LATE_STATS`, `LATE_WAITED`, `RELEASE_WAITED`), `WHY_RUN` settles (rank 6), wide flushes (`WIDE_REFRESH`), put-back runs (`STORED`, diagnostics), card-constant copies (`CARD_CONSTANTS`), prelude lists (`FILL_LATE[5]`), copy-queue waits that stall (`COPY_WAITS[1]`), copy fallbacks (`C::Fallbacks`, diagnostics), retire slow-path calls (`RETIREMENTS[1]`), objects made per frame (`made::log`, debug level). The GPU-side items (ranks 7, 8, 11, 12, 22, 25, 26, 27) need a GPU timeline capture (queue occupancy and barrier bubbles). The title's frame-origin poll time-out (rank 34) and how often it makes blocking null-event fence waits (rank 3) need a trace of the title's calls. The Reflex sleep (rank 21) needs an A/B with `LARP_REFLEX_SLEEP=0`.
