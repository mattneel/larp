# Area: gpu-memory-copies-textures
## Reports read
| slice id | lines of the report | findings in it |
|---|---|---|
| larp-gpu-002 | 147 | 11 (F1-F11) |
| larp-gpu-004 | 118 | 8 (F1-F8) |
| larp-gpu-005 | 223 | 17 (F1-F17) |
| larp-gpu-027 | 129 | 9 (F1-F9) |
| larp-gpu-028 | 210 | 17 (F1-F17) |
| larp-gpu-030 | 144 | 10 (F1-F10) |
| larp-gpu-031 | 111 | 8 (F1-F8) |
| larp-gpu-041 | 122 | 9 (F1-F9) |
| larp-gpu-042 | 156 | 12 (F1-F12) |
| larp-gpu-043 | 132 | 10 (F1-F10) |
| larp-gpu-048 | 181 | 13 (F1-F13) |
| larp-gpu-049 | 161 | 12 (F1-F12) |
| larp-gpu-052 | 177 | 14 (F1-F14) |
| larp-gpu-053 | 187 | 15 (F1-F15) |
| larp-gpu-055 | 273 | 21 (F1-F21) |
| larp-gpu-056 | 126 | 9 (F1-F9) |

Total: 205 slice findings. Merging and re-rating them gives 42 ranked entries (8 high, 34 medium, counting rank 42 as medium), 20 switch-only or diagnostics-only rows, 12 rejected or downgraded rows and 92 low lines (plus one line that lists the diagnostics-only lows).

## Ranked findings that apply to the shipped program
Unless a row says otherwise, figures quoted from code comments come from a single earlier run. The code does not show the current per-frame counts, and in release builds most of the counters that would show them are compiled out.

| rank | title | where (path:lines) | runs | estimated cost at the scale above, with the arithmetic | kind | verdict | slice finding ids |
|---|---|---|---|---|---|---|---|
| 1 | Every shader-written range of a host-memory copy is snapshotted before the submission and compared byte by byte after it | crates/larp-gpu/src/shadow.rs:1006-1018, 1081-1142, 2313-2405 | per submission (snapshots), per landing (compare) | Comment 826-830: "7,024 declared ranges a frame, 375 MB of them compared … 51 ms a frame of snapshots and 35 ms of comparing, one thread". Spread over the 2-6 kept threads plus the caller (899), that is still ≈ 86 ms / 3-7 ≈ 12-29 ms of memory-bound CPU a frame. The submitting thread returns from `wide` only when every job is done (981-983). | frame time on the CPU / stall or hitch | confirmed (volume is that run's figure, taken after the big buffers moved to the card) | 048-F3 |
| 2 | Guarded view memory: each re-written 64 KiB block costs a title-thread fault plus two protection changes, and the one `GUARDS` mutex is held across those system calls | crates/larp-gpu/src/watch.rs:792-878, 952-985, 1814-1853 | per refresh group of view memory; per title write fault | Comments 1229-1231: "about 7,000 a frame to 2,000-2,900" protection changes; 797-799: "most of the 68 ms a frame of 'guards'". At 2,000-2,900 changes × ~5-10 µs that is ≈ 10-29 ms of CPU a frame. Title threads that fault wait on `GUARDS` (1829). `hot()` is off on Windows (585-586). | frame time on the CPU / stall or hitch | confirmed (counts are from earlier runs) | 055-F1, 055-F2 |
| 3 | Refreshes copy whole 64 KiB pages for any title write into them | crates/larp-gpu/src/shadow.rs:3046-3084; watch.rs:404-413 | per submission, per gathered copy | Shortcut 4788-4798: "120 MB copied per frame … 2,600 write-watch askings". 120 MB at 10-20 GB/s ≈ 6-12 ms of CPU a frame. | frame time on the CPU | confirmed | 049-F1 |
| 4 | Every list with a store-by-address shader refreshes, and declares GPU-written, every numbered copy named in the last 8 frames, whole | crates/larp-gpu/src/memory.rs:769-806 | per list (and again after each new hand-out) | Comment 51-52: "about 50 windows" a frame. 50 × 4 MiB ≈ 200 MB declared written per such list. That feeds rank 1's snapshot and compare (once per copy and flight) and asks refreshes of 200 MB per list. The previous design was ">4 GB a list" (759-763). | frame time on the CPU | confirmed; how many lists a frame hold such a shader is not shown | 027-F2 |
| 5 | Shader write-backs go into title memory with one kernel write per changed byte-run, inside the `GUARDS` lock and the copy's snapshot lock | crates/larp-gpu/src/shadow.rs:651-659, 679-694, 2510-2557, 3251-3353; watch.rs:1336-1356; host.rs:14190-14235; copyback/readbacks.rs:583-590 | per differing 64 KiB piece at landing (relay thread); per landed readback range | Comment watch.rs:1162-1163: "927 pieces a frame". At ≥1 run per piece × ~1-2 µs per `NtWriteVirtualMemory`, that is ≥1-2 ms a frame with `GUARDS` held. Float data gives "a run every few bytes" (shadow.rs:676-677), i.e. up to thousands per piece. | stall or hitch (title faults and the submit thread's `merge_under_writes` wait) / CPU | confirmed; run counts not shown (`STORED` is diagnostics-only) | 048-F1, 048-F8, 049-F4, 055-F3, 005-F3 |
| 6 | Texture uploads still queued at a submission are read and detiled on the submitting thread, which also waits for the one the texture thread is reading | crates/larp-gpu/src/texevents.rs:3645-3667, 855-860, 899-911, 964-984 | per submission with queued uploads (~9 a frame) | Read plus detile runs at a few GB/s: ≈ 0.2-0.5 ms per MB. A 22 MB BC7 chain (028-F5's figure) is ~5-10 ms on the thread the frame waits on. Past `BOUND` (256 MiB) everything is left to the drain (903). | stall or hitch | confirmed; bytes left per drain not shown (counters are diagnostics-only) | 052-F2, 053-F1 |
| 7 | Resources and host textures made for placed views are never released | crates/larp-gpu/src/resource.rs:3199-3206, 3394-3423, 2208-2211 | first use of each new (address, description); held for the run | VRAM grows by one committed host texture per distinct (address, 14-word description) seen. Nothing removes entries (grep: only the insert at 3418). | growth over a session / memory | confirmed; growth rate not shown (`placed_textures()` on the memory line) | 043-F1 |
| 8 | Numbered copies of memory-by-address are kept until all 1,023 numbers are out; orphan release is off unless `LARP_MEMORY_ORPHANS=1` | crates/larp-gpu/src/memory.rs:95-107, 156-163, 440-458, 485-511, 690-697 | grows over the session; checked once a frame | Up to 1,023 copies, "4 MiB windows mostly: 4 GiB at most" (32-34). A section can be 256 MiB. Each `Arc<Shadow>` also blocks `let_go_idle` (shadow.rs:1622 needs `strong_count == 1`). | growth over a session / memory | confirmed | 027-F1 |
| 9 | Merges under in-flight shader writes settle the flights (a CPU/GPU wait) for copies that are not write-watched, or past 512 changed runs | crates/larp-gpu/src/shadow.rs:2693-2761; host.rs:7004-7005, 11055-11059 | per submission behind flights | One settle blocks the submit thread until the in-flight submissions land and are copied back (ms). Comment 2700-2705: "settled 4-5 times a frame" before the journal fallback. | stall or hitch | confirmed mechanism; current frequency not shown (`MERGE_SETTLES`) | 049-F2, 049-F3 |
| 10 | Host-copy creation on a texture's first use: `CreateCommittedResource3` (plus twins) under the texture's lock, sometimes under the global `TEXTURES` lock | crates/larp-gpu/src/resource.rs:1673-1752, 1761-1767, 2455-2471 | first use of each title texture not placed through texheap or the pool | texheap.rs:5-8: "0.31 ms each on the title's render thread". 2 new textures in a frame ≈ 0.6 ms; a streaming burst is a hitch. | stall or hitch | confirmed, but placed textures (most streaming) use texheap (2381-2391) | 042-F2, 043-F2, 042-F3 |
| 11 | `writing` takes two locks and two hash operations for each of ~7,000 declarations a frame, with no per-list dedupe | crates/larp-gpu/src/shadow.rs:2313-2343; host.rs:13569-13582 | per declared range, submit thread | 7,000 × (2 uncontended mutexes + 2 hash ops + 1-2 relaxed RMWs ≈ 50-100 ns) ≈ 0.35-0.7 ms a frame | frame time on the CPU | confirmed (count from comment 2335 / 542-549) | 048-F5 |
| 12 | `wide` pool: two boxes per job, one shared mutexed queue with `retain` per job, `notify_all`, and the caller runs other calls' jobs first | crates/larp-gpu/src/shadow.rs:884-989 | per submission and per landing | Hundreds of ~1 MiB jobs a frame (563 in the comment's run) each go through one mutex shared by up to 7 threads. Add a condvar wake per call: tens to hundreds of µs a frame, plus however much of the relay's compare the submitter runs first (ms). | frame time on the CPU / stall | confirmed | 048-F2, 048-F7 |
| 13 | A new declared range walks every pending range of the copy, with Vec allocations | crates/larp-gpu/src/shadow.rs:2354-2376 | first declaration of a range per copy | O(N) per new range, O(N²) per submission. N (ranges in flight per copy) is not shown; at N ≈ 1,000 that is ~10⁶ comparisons ≈ 1 ms. | frame time on the CPU | confirmed, but only on first declaration (2338-2343 return early) | 048-F6 |
| 14 | Copy, fill and lock classifiers fall back to global `RwLock` reads plus BTreeMap walks for any address inside a heap's or the taken buffers' span | crates/larp-gpu/src/bufobj.rs:546-582, 634-707; regions.rs:339-407; list.rs:1169-1190; copyback/readbacks.rs:345-350; wcheap.rs:651-836 | per buffer copy (~12,000 a frame), per fill, per draw's constants, per title lock and unlock | A copy does up to 7 classifier calls (list.rs:1173-1188), each a lock pair if in-span. 12,000 × 6 × ~30-60 ns ≈ 2-4 ms of CPU a frame, spread over recording threads, if most fall in-span. | frame time on the CPU | confirmed mechanism; share of in-span queries not shown | 002-F1, 041-F2, 005-F7, 056-F1 |
| 15 | Buffer lookups take the global `BUFFERS` read lock and walk the table, 3-4 times per placed buffer view; any table change bumps `OPENED` and flushes every thread's kept answers and memos | crates/larp-gpu/src/shadow.rs:3404-3418, 4506-4547, 3769-3785 | per buffer-view descriptor write, per draw-memo miss; per buffer create/release and readback close | Tens of thousands of lock pairs and walks a frame × 50-200 ns ≈ 1-5 ms of CPU across threads (the reporter's arithmetic; views per fill not shown) | frame time on the CPU | confirmed | 049-F5, 049-F6 |
| 16 | One global "a write lock opened" counter clears every list's buffer-object view cache | crates/larp-gpu/src/bufobj.rs:888-910; draw.rs:1423-1430 | per lock open (write); read per bind (~15,000 a frame) | Each lock opening anywhere sends every list's next bind back through rank 15's lookups for its object views; rate of lock opens not shown | frame time on the CPU | confirmed; rate not shown | 002-F2 |
| 17 | Each host-copy lookup locks the texture's mutex and clones (then drops) one or two Arcs | crates/larp-gpu/src/resource.rs:1673-1679, 1751, 2217-2245 | per texture view staged/read, barrier entry, set-targets, copy | 30,000-60,000 lookups × ~20-40 ns (up to 6 RMWs on shared lines) ≈ 1-2 ms of CPU a frame across threads | frame time on the CPU | confirmed; count inferred from 15,000 fills and 7,500 draws | 042-F1, 043-F6 |
| 18 | Placed-view resolution takes up to four global mutexes (`TARGETS_AT`, `ADDRESSED`, `PLACED_TEXTURES`) per use; the per-thread cache is off by default | crates/larp-gpu/src/resource.rs:1510-1523, 1569-1596, 3046-3055, 3302-3313, 3394-3398; texevents.rs:126-129; descriptor/host.rs:3678-3711; draw.rs:7557-7563 | per placed view write and per use (placed views are "asked at every use") | thousands of uses × 2-4 lock pairs × ~50 ns ≈ 0.1-0.5 ms a frame, more under contention; the BTreeMap behind `texture_at` grows (rank 7) | frame time on the CPU | confirmed | 042-F4, 043-F3, 043-F4, 052-F10 |
| 19 | `memory::ready` takes one global mutex per memory-by-address draw and scans all copies; failed page lookups are not cached and repeat a `K32QueryWorkingSetEx` per draw | crates/larp-gpu/src/memory.rs:674-812, 300-324, 545-550 | per draw/dispatch of such a shader | After a long session `copies.len()` = 1,023, so up to 2,046 `first_use` lock+inserts per list, run before the idle test (783 vs 787). Plus a syscall per missed page per draw, all under `MEMORY` | frame time on the CPU / stall | confirmed; draw count not shown | 027-F3, 027-F4 |
| 20 | Release build does diagnostics-only reservation counting in `take_exact` (global read lock + O(n) scans per border) | crates/larp-gpu/src/shadow.rs:3123-3136; regions.rs:1320-1334, 1425-1440 | per submission, twice per exact range | ~0.2-0.5 µs per range; at 1,000 exact ranges a frame ≈ 0.2-0.5 ms, all on the submit thread. n grows with the reservation table (041-F4). | frame time on the CPU | confirmed (the other call sites 2872-2874, 2988, 3034 are cfg-gated; these two are not) | 041-F1, 049-F10 |
| 21 | Windows outside buffers are 4 MiB however little is asked, and windows a slot shows or that the GPU owns are never let go | crates/larp-gpu/src/shadow.rs:4784-4806, 4840-4843; 1601-1643 | per window made; held for the session | Shortcut 4788-4798: 803 windows held 3.3 GB while "all that was ever asked for in them lay within 1.6 GB", i.e. ≈1.7 GB held needlessly. Unsized asks refresh to the window end. | memory / growth over a session | confirmed (window-at-0 cases now refused, 4769-4774, 4859-4865) | 049-F7, 048-F10 |
| 22 | Each window ask locks the global `LOOSE` mutex and does `fetch_min`/`fetch_max` (CAS loops) on the window's lines | crates/larp-gpu/src/shadow.rs:4846-4892 | per lookup of memory outside buffers | count not shown; serialises recording threads on one mutex | frame time on the CPU | confirmed; ask count not shown | 049-F8 |
| 23 | Write-watch askings: the slow path of `writes` and `ask_once` hold the journal's write lock across `GetWriteWatch` and `GUARDS`; failing runs are split in halves; a Vec is collected per call | crates/larp-gpu/src/watch.rs:274-313, 351-364, 422-533 | per uncovered refresh group; up to 3× per submission; per stale check | Comment 68-69: 30-70 µs per kernel asking. 100 lone ranges a submission is 3-7 ms. Collecting a Vec per call: 2,600-6,600 calls (comments 77-78, 263) × ~80-100 ns ≈ 0.2-0.6 ms. | frame time on the CPU / stall | confirmed; lone-range count not shown | 055-F4, 055-F6, 055-F7, 055-F8 |
| 24 | The clean-block check walks every clean block of the range under `GUARDS` | crates/larp-gpu/src/watch.rs:771-787, 833 | per guard of a view range | Comment 829: "~150,000" blocks a frame × 2-5 ns ≈ 0.3-0.75 ms, under the lock title faults wait on | frame time on the CPU / stall | confirmed | 055-F5 |
| 25 | `SPANS` global mutex taken twice per in-place title read, with linear scans | crates/larp-gpu/src/watch.rs:1443-1466 | per title read through `read_to`; per remap | ~12,000+ reads × 2 lock pairs ≈ 0.5 ms of CPU a frame, plus `notify_all` when waiters exist | frame time on the CPU | confirmed; `notify_all` only when `waiting > 0` (1462) | 055-F9 |
| 26 | `protect_aliases` builds the whole alias Vec of each block (possibly thousands) before testing `MANY_VIEWS`, under `GUARDS` and the views lock | crates/larp-gpu/src/watch.rs:1069-1094; titleviews.rs:52-63 | per block made read-only | Comment 615-619 says pages are shown at "thousands of addresses"; × 2,000-2,900 protections a frame. Share of such blocks not shown. | frame time on the CPU / stall | confirmed; share not shown | 055-F11 |
| 27 | Streaming arena and write-combined heap commit pages per allocation and decommit them per free, inside locks | crates/larp-gpu/src/pager.rs:556-652, 822-958; wcdemand.rs:94-145 | per resource map hand-out/release; per title WC-heap alloc/free | 2 syscalls per cycle (decommit causes a TLB shootdown), and 16 demand-zero faults per recommitted 64 KiB. 32 MB a frame of new chunks ≈ 8,000 faults (031's arithmetic). The title's pager lock or `LIVE` is held throughout. | stall or hitch / CPU | confirmed; alloc/free rates not shown (both modules count them) | 031-F1, 055-F13 |
| 28 | Pager release runs pieces/rt/texevents releases (other modules' locks, a linear scan of queued uploads) under the title's pager lock | crates/larp-gpu/src/pager.rs:671-677, 940-957; texevents.rs:2617-2666 | per chunk released | proportional to releases × pending uploads; holds the title's `g_xmem_pager_lock` across 5+ locks | stall or hitch | confirmed; release rate not shown | 031-F2 |
| 29 | `placed()` serialises every placed-view write on the global `EVENT` mutex and does queue push and channel send under `REGISTRY` | crates/larp-gpu/src/texevents.rs:1297-1429 | per 0x230 placed view write ("thousands a second", 1299) | tens to hundreds of events a frame × a few µs of locked work. The cost is contention on `REGISTRY`, which slot makings and drains share. | stall / CPU | confirmed | 052-F3 |
| 30 | An "AGAIN" rewrite of an unchanged view re-reads, detiles and uploads the whole texture | crates/larp-gpu/src/texevents.rs:1334-1356, 1419-1423 | per view rewrite with the same key and first level | full read + detile + upload + GPU copy per rewrite; the share of AGAIN events is not shown | CPU (texture thread or drain) / GPU time | confirmed; share not shown | 052-F1 |
| 31 | A level-set or first-level change makes a new host texture and re-copies or re-uploads all kept levels | crates/larp-gpu/src/texevents.rs:1337, 1355-1366; mips.rs:1495-1535 | per mip swap-in or drop | a swap-in re-sends ~1/3 more bytes than the new level; a drop copies every kept level. Plus a texture creation and transient double VRAM per change. | GPU time / CPU / memory | confirmed; change rate not shown | 052-F5, 028-F3 |
| 32 | Every layer write into title memory takes `REGISTRY` (twice with the alias) and queues a new full re-upload for each entry it meets, with no dedupe; the drain then reads each one | crates/larp-gpu/src/texevents.rs:2671-2705; watch.rs:1318, 1345 | per CPU copy step into title memory, per `store_runs`, per readback landing | thousands of lock pairs a frame on the submit/relay threads. N writes to one texture before a drain cause N full read+detile+upload passes. | stall / CPU / GPU time | confirmed (`queued` never checked) | 053-F2, 053-F3 |
| 33 | A texture Unmap or a video write-back reads and detiles the whole texture synchronously on the title's thread, once per texture at the address | crates/larp-gpu/src/texevents.rs:3025-3042, 3218-3344, 3425-3462; resource.rs:3551-3554 | per evented Unmap; per video frame | an MB-sized texture costs hundreds of µs to ms on the title thread; repeated video sets are re-sent | stall or hitch | confirmed; Unmap and video rates not shown | 053-F4, 053-F6 |
| 34 | Each write-lock close of a taken buffer, buffer object or readback object uploads the whole buffer, read under `OWNED_SENDS` (which the submission takes) | crates/larp-gpu/src/shadow.rs:3921-4022; wcheap.rs:787-803 | per write-lock close | ≈0.1 ms per MB read under the lock; plus a `vec![0u8; len]` per readback close (4003) | CPU / stall | confirmed; close rate and sizes not shown | 049-F9, 056-F4 |
| 35 | Each submission clones every list's written-texture map to find the few textures with a readback buffer | crates/larp-gpu/src/copyback/buffers.rs:446-471; host.rs:12842-12844, 12073-12074 | per list per submission (~213 a frame) once any readback buffer exists | 213 × (lock + Vec + k Arc inc/dec) ≈ 4,000 RMW pairs at k = 20 ≈ 0.1-0.3 ms on the submit thread | frame time on the CPU | confirmed | 004-F1 |
| 36 | Committed resources from the title's allocator are memset to zero on the creating thread, render targets included | crates/larp-gpu/src/resource.rs:1103-1119; larp-hle/src/modules/xmem.rs:669 | per committed resource creation | a 4K RGBA16F target ≈ 64 MiB at ~6-12 GB/s ≈ 5-10 ms per creation; the pages also stay in the working set | stall or hitch / memory | confirmed; creation rate in play not shown | 042-F6 |
| 37 | Every depth+UAV texture gets colour (and plane) twins plus a through buffer at Critical residency, whether or not anything asks for them | crates/larp-gpu/src/resource.rs:455-589, 1715 | per such texture's first use; held for its life | up to ~3× a shadow map's footprint (e.g. 4096² R32 = 64 MiB per twin), not evictable | memory | confirmed; how many such textures and unasked twins not shown | 042-F5 |
| 38 | A loaded texture's level read sends its own list to the graphics queue and blocks the title thread on the fence, once per level | crates/larp-gpu/src/mips.rs:2376-2389, 2424-2447; host.rs:9506-9563 | first CPU read of a loaded level; `memory_start` once per level | up to a frame of queued GPU work (≈31 ms) per wait; N levels = N waits | stall or hitch | confirmed; count per session not shown | 028-F1, 028-F2 |
| 39 | Streamed and loaded textures are detiled whole, single-threaded, on the storage worker before completion, or on the title's placing thread | crates/larp-gpu/src/mips.rs:1075-1107, 1944-2011 | per I/O request; per loaded texture | a 22 MB BC7 chain at a few GB/s ≈ several ms per texture on that thread | stall or hitch (load/streaming latency) | confirmed; sizes and rates not shown | 028-F4, 028-F5 |
| 40 | Owned-copy heaps never reuse a freed range. Heaps are held up to 2× live + 64 MB, and past that every copy is committed on its own (1-3 ms each) | crates/larp-gpu/src/ownedslab.rs:11-27, 95-101, 121-158 | per owned copy; heaps held for the session | dead VRAM ≤ live + 64 MB (e.g. 380 MB at 300 MB live). If the bound is reached, a reset's ~210 copies × 1-3 ms = 190-370 ms again (module comment 4-9). | memory / stall or hitch | confirmed, but whether play reaches the bound is not shown | 030-F1, 030-F2 |
| 41 | Creating and releasing a resource takes ~10-20 global locks, including a full `retain` of `HOST_WRITTEN_AT` | crates/larp-gpu/src/resource.rs:2564-2586, 2620-2704; texture.rs:322-331 | per title resource create/release | µs each, more under contention with recording threads | CPU / stall | confirmed; rate not shown | 043-F5 |
| 42 | `in_execute_read` falls back to a locked O(n) scan of all reservations for every fill once the snapshot overflows | crates/larp-gpu/src/regions.rs:1238-1262, 1362-1378 | per descriptor-table fill (~15,000 a frame) | if overflowed: 15,000 × 0.2-0.5 µs = 3-7.5 ms a frame; otherwise nothing | frame time on the CPU | cannot tell: whether the title's layout overflows the snapshot (a smaller overlapping reservation, or >8 exec-read ones) is not shown | 041-F3 |

(Ranks 1-8 are high and 9-42 medium. Rank 42 could not be settled and is medium only if the overflow it depends on holds; without the overflow it costs nothing.)

## Details

### 1. Snapshot and CPU compare of shader-written ranges
What the code does: `writing` notes the parts of each declared range that no other pending range covers (shadow.rs:2354-2376). `take_snapshots` copies them before the lists go out: `wide(copy_jobs(snaps));` (1017), with `std::ptr::copy_nonoverlapping(src as *const u8, dst as *mut u8, len)` per group (1092). After landing, `find_all` compares the copy against the snapshot in 64 KiB pieces on the same pool (1118-1142).
Why it costs: this is emulation work the console does not do. Every byte shaders may write is copied once and compared once on the CPU. The code's own measurement (826-830), taken "since the big buffers went to the card", was 375 MB compared a frame, with "51 ms a frame of snapshots and 35 ms of comparing, one thread, bound by one core's memory speed". Spreading that over `available_parallelism()/4` clamped to 2..6 workers (899) plus the caller divides it at best by 3-7. It is bound by memory bandwidth, and the submitting thread waits until every job ends (`while *n > 0 { n = left.1.wait(n)… }`, 981-983).
Re-read: shadow.rs:815-1018, 1081-1142, 2280-2405. Callers: host.rs:13569-13582 (`Step::GpuWrite` → `writing`).
How sure: the mechanism is certain. The volume is one run's figure; `BACK_CLASS`/`RACE` counters exist in release but are printed only in diagnostics. Rank 4 feeds this directly.
Fix direction: send shader-written ranges to the card-side compare (the `Card` path, which needs no snapshot, 2344-2350), or have shaders write a dirty mask (shortcut 2237-2239).

### 2. Guard faults and re-protection of view memory under one mutex
What the code does: after a refresh, a dirty block of view memory is made read-only again (`VirtualProtect((from * BLOCK) as *const _, (to - from) * BLOCK, PAGE_READONLY, &mut old)`, watch.rs:958-963). The title's next write faults into `on_write`, which takes `let mut g = guards();` (1829) and opens the block. Both the guard pass (`guard_view_locked`, 826-878, including `uncommitted_end` → VirtualQuery at 847) and the handler run under the single `GUARDS` mutex. `hot()` would keep re-written blocks unguarded, but it is "20 under Wine unless set, off elsewhere" (566-588).
Why it costs: each cycle is a hardware fault plus exception dispatch on a title thread, and two protection changes. The read-only change needs a TLB shootdown. Comments count "about 7,000 a frame to 2,000-2,900" changes (1229-1231) and "most of the 68 ms a frame of 'guards'" (797-799). Title threads that fault wait for whichever refresh thread holds `GUARDS` mid-syscall.
Re-read: watch.rs:565-603, 760-1003, 1060-1113, 1150-1261, 1805-1873.
How sure: the mechanism is certain. The counts come from older runs (frames of 375-800 ms, some under Wine, per 055's notes). The current share depends on how much of the world's data lives in views.
Fix direction: on Windows too, treat blocks the title re-writes every frame as always dirty (enable `hot` or detect it). Issue the protection changes after releasing `GUARDS`.

### 3. Whole 64 KiB pages copied per title write
What the code does: `copy_stale` copies every page where `if *at == 0 || write > *at {` (shadow.rs:3061), as runs of whole pages: `bytes += self.copy((first * PAGE).max(from), (page * PAGE).min(to));` (3076). The journal folds the kernel's 4 KiB hits into 64 KiB pages (`let page = at / PAGE; … written.insert(page, now);`, watch.rs:407-411).
Why it costs: a 16-byte write moves 64 KiB. The shortcut at shadow.rs:4788-4798 measures 120 MB copied a frame under the current scheme. At 10-20 GB/s that is 6-12 ms of CPU a frame on the refreshing threads.
Re-read: shadow.rs:3040-3099; watch.rs:395-470.
How sure: certain about the granularity. The volume is one run's measurement.
Fix direction: keep 4 KiB granularity (GetWriteWatch already reports it) and copy 4 KiB runs.

### 4. Store-by-address lists declare every named copy written
What the code does: for each list, `for c in m.copies.iter().flatten() {` … `c.shadow.refresh(list, start, len, Ask::sizeless(Who::RtWhole));` … `c.shadow.gpu_writes(list, start, len);` (memory.rs:782-804) for every copy not idle for 8 frames. This happens whether or not the list's shaders touch it. The draw path passes `writes && t.stores_by_address` (draw.rs:3442), so the declare half applies only to shaders that store by address.
Why it costs: about 50 named 4 MiB windows a frame (comment 51-52) means ~200 MB declared written per such list. That volume goes through rank 1's snapshot and compare, and refreshes are asked of the same 200 MB (only stale pages copy, via rank 3).
Re-read: memory.rs:19-63, 669-812; draw.rs:3436-3448.
How sure: confirmed. Severity depends on the number of such lists a frame, which `WHOLE` counters (release atomics, printed in diagnostics) would give.
Fix direction: the module's own shortcut (32-38) names it: a shader-written dirty-page mask. Or declare only copies this list's root views and constants named.

### 5. One kernel write per changed run, under `GUARDS`
What the code does: `merge_piece` keeps runs of bytes the card changed (`for (a, n) in changed_runs(now, was) {`, shadow.rs:652). `changed_runs` breaks a run at every equal byte (1321-1403). `store_runs` then does `crate::watch::our_write(start + first, last + n - first, || { for &(a, n) in runs { crate::host::write_mapped(…) } })` (683-687). `our_write` holds `let mut g = guards();` across `let r = write();` (watch.rs:1347-1352). `write_mapped` issues `NtWriteVirtualMemory` per call (host.rs:14219). `relay_merge` and `card_merge_relay` hold the copy's `before` mutex across this, and the submit thread's `merge_under_writes` takes that same mutex (shadow.rs:2733).
Why it costs: "927 pieces a frame" (watch.rs:1162-1163) × at least one syscall each, with "a run every few bytes" for floats (shadow.rs:676-677). While it runs, every title write to any guarded block and every view refresh waits on `GUARDS`.
Re-read: shadow.rs:639-700, 1281-1414, 2510-2557 (callers), 3251-3353; watch.rs:1336-1356; host.rs:14188-14235.
How sure: the mechanism is certain. Runs per piece are not shown; `STORED` is diagnostics-only (689-692).
Fix direction: coalesce runs (or memcpy where the page is known writable) and drop `GUARDS` before the stores.

### 6. Texture drain reads on the submitting thread
What the code does: `take()` loops: `for late in &unread { read_late(late, true); }` (texevents.rs:3650-3652). `read_late(.., true)` waits `while by_drain && matches!(*state, Bytes::Reading)` (858-859), then reads and detiles itself. Only one `larp-textures` thread exists (974). It leaves anything past `BOUND` to the drain (`q.bytes + f.total <= BOUND`, 903). `ours()` uploads never go to it (rank 32).
Why it costs: whatever the single thread has not finished at a submission is read and detiled on the thread the frame waits on, at a few GB/s.
Re-read: texevents.rs:840-990, 3616-3691.
How sure: confirmed. The bytes per drain (`BYTES_AT_DRAIN`, `DEFERRED`) are counted only through `add()`, which is diagnostics-only.
Fix direction: let a submission go with only the uploads already read (holds keep slots on old textures), and add detile workers.

### 7. Placed-view textures kept for the run
What the code does: `static PLACED_TEXTURES: … BTreeMap<(u64, [u32; 14]), usize>` (resource.rs:3205). The comment: "The resource is kept for the run … and so is its host texture once made" (3203-3204). `texture_at_table` inserts at 3418, and no code removes entries. The host copy is freed only in `Drop for Resource` (2652-2685), which these resources never reach. `placed_textures()` says "(never released)" (2208-2211).
Why it costs: each new (address, description) a placed view uses (not taken by the texture-event registry) adds a resource and, on first use, a committed host texture. VRAM grows with distinct placements over a session. This fits the user's report that frame rate falls further after some playtime. It also makes rank 18's lookups slower.
Re-read: resource.rs:3192-3218, 3300-3423, 2204-2218; descriptor/host.rs:3673-3712.
How sure: certain it never shrinks. The rate is unknown; the memory line's `placed_textures()` over a long session would settle it.
Fix direction: release a placed resource and its host copy when its memory is released or reused, or by LRU against the VRAM budget.

### 8. Numbered copies retained up to 1,023
What the code does: `struct Numbered { shadow: Arc<Shadow>, … }` (memory.rs:95-96). A number is taken back only when all `COPIES` (1023) are out and a copy is 8 frames idle (`number`, 440-458), or by `orphans`, which runs `if orphans_let_go()` (694). That is `std::env::var_os("LARP_MEMORY_ORPHANS").is_some_and(|v| v == "1")` (162), unset in the shipped launcher.
Why it costs: copies of released title buffers stay with their host buffers. The doc says "the copy of a buffer the title released long ago stayed here, with its host buffers" (488-490). The cap is "4 MiB windows mostly: 4 GiB at most" (32-34). Held `Arc`s also block `let_go_idle` (shadow.rs:1622).
Re-read: memory.rs:95-176, 424-511, 669-697.
How sure: confirmed. Bytes held depend on how many distinct copies play names.
Fix direction: enable orphan release by default once #468 is checked, and cap retained bytes as well as count.

### 9. Settles from `merge_under_writes`
What the code does: returns true (settle) when `self.watched.load(Ordering::Relaxed) == NOT_WATCHED` (shadow.rs:2693-2696), when `watch::writes` gives no answer (2706-2708), when `runs.len() > *runs_left` (2746-2749), or when there is no snapshot (2758-2761). The caller: `if behind && stale_under_flights(runs) { … self.settle(&mut submitted, WHY_STALE); … crate::watch::ask_once(ranges); }` (host.rs:11055-11059), with `let mut runs_left = 512;` (host.rs:7004).
Why it costs: a settle makes the submit thread wait for in-flight submissions and their copy-back, which removes the CPU/GPU overlap. That is ms per settle.
Re-read: shadow.rs:2672-2789; host.rs:6970-7006, 11039-11062.
How sure: the mechanism is certain. The frequency is unknown: `MERGE_SETTLES` is a release counter but is printed elsewhere. Before the journal fallback it was "4-5 times a frame" (2700-2705).
Fix direction: compare title bytes for not-watched memory instead of settling, and budget by bytes, not runs.

### 10. Host-copy creation on first use
What the code does: under `let mut made = r.host.made.lock()` (resource.rs:1679), `hosted` runs `host_texture(…)` (1699), which ends in `device.CreateCommittedResource3(` (2459-2470) unless the alias pool places it (2415-2438). It also runs `twin_texture` (1715, more committed resources), `HostTexture::new`, `texevents::object_made` and `descriptor::texture_made`. `host_copy_stated` keeps `let all = textures();` alive across `hosted(resource, true)` (1762-1766).
Why it costs: texheap.rs:5-8 measured 0.31 ms per committed texture on the render thread. That cost lands inside a draw, barrier or view call, and other threads asking for the same texture block on its lock.
Re-read: resource.rs:1661-1767, 2369-2506.
How sure: confirmed. Downgraded from high because placed textures (the streaming case) go through texheap (2381-2391). Only committed, at-address and `texture_at` textures pay this.
Fix direction: make host copies ahead on a worker, or build them outside the lock and publish with a compare-and-set.

### 11. `writing` per declaration
What the code does: `let mut pending = locked(&self.pending, 2);` then `let mut flights = locked(&self.flights, 3); … flights.declare(range, PREPARED.load(…))`, then `if pending.contains(&range) {` (shadow.rs:2321-2343). The caller runs it for every `Step::GpuWrite` (host.rs:13569-13582) with no dedupe. The comment says "Dispatches declare the same ranges thousands of times" (2335).
Why it costs: ~7,000 a frame × two locks and two hash operations ≈ 0.35-0.7 ms on the submit thread.
How sure: confirmed. The count comes from the code's comment.
Fix direction: dedupe (copy, range) per list at recording.

### 12. `wide` pool overhead
What the code does: each job is re-boxed with an `Arc` clone (`let left = left.clone(); Box::new(move || { job(); let mut n = left.0.lock()…`, shadow.rs:945-953). `workers.more.notify_all();` (958). Every take runs `position` + `retain` over all batches (884-889). The caller takes the oldest batch, even another call's (`let foreign = … queue[i].id != id;`, 963).
Why it costs: it adds lock round-trips, allocations and wakes per ~1 MiB job. The submitting thread can also run the relay's compare jobs before its own snapshots.
How sure: confirmed. Its size relative to rank 1 is not shown (`WIDE_POOL[6]` counts foreign jobs).
Fix direction: an atomic index over a slice of work, a caller that takes only its own batch, and waking only as many workers as there are jobs.

### 13. Quadratic pending-range walk
What the code does: `for &(a, e) in pending.iter() {` … `let mut rest = Vec::with_capacity(parts.len() + 1);` (shadow.rs:2355-2362), on the first declaration of a range only (2338-2343 return before it).
How sure: confirmed. N is not shown (`SNAP_STATS[1]` is diagnostics-only).
Fix direction: an interval map keyed by start.

### 14. Classifier `RwLock` fallbacks
What the code does: `ObjectIndex::in_one`: `if !self.may_contain(at, end) { return false; } let table = self.read();` (bufobj.rs:666-669). `may_contain` only tests a per-heap [min,max) span (566-572). `OwnedIndex::owned` falls to `self.read().map.range(..=at)` whenever more than one buffer is taken and the address is inside the taken bounding box (regions.rs:349-355). `touches_taken`/`in_taken` do the same (378-407). `copy_owned` calls `bufobj::destination`, `regions::owned` ×2, `bufobj::in_one` and `touches_taken` ×2 per copy (list.rs:1173-1188). Title lock and unlock add `readbacks::at` plus `bufobj::at`/`holding` (056-F1, 005-F7).
Why it costs: each in-span query is a shared-lock acquire and release on one cache line written by every recording thread. At ~12,000 copies a frame plus fills and locks, that is tens of thousands of lock pairs.
Re-read: bufobj.rs:539-713; regions.rs:335-423; list.rs:1159-1198.
How sure: confirmed mechanism. The share of in-span queries depends on the heap layout, which is not shown.
Fix direction: publish lock-free sorted snapshots (RCU/arc-swap) or page bitmaps for the in-span test.

### 15. `BUFFERS` lookups and global invalidation
What the code does: `let map = buffers();` → `holding_span(&map, address, end)` → `&map[&key]` → `shadow.clone()` (shadow.rs:4516-4546). `buffers_mut()` does `OPENED.fetch_add(1, Ordering::Release);` (3416), which ends every thread's kept answers. `readback_written` always takes `buffers_mut()` (3771), unlike `taken_written`, which tries the read lock first (3741-3749).
Why it costs: a shared lock and walk per view resolution, done twice per buffer view (make and resolve, per 049-F5's callers). Any table change flushes the fast paths.
How sure: confirmed. Counts are not shown.
Fix direction: resolve once per view and pass it down; give `readback_written` the read-first path; scope invalidation by range.

### 16. `bufobj::OPENED` clears view caches
What the code does: `OPENED.fetch_add(1, std::sync::atomic::Ordering::Release);` per write-lock open (bufobj.rs:896). `objects_now` then does `if opened != self.opened { … self.object_read.clear();` before each bind (draw.rs:1423-1428).
How sure: confirmed. The lock-open rate is not shown (diagnostics count "write locks opened").
Fix direction: per-object generation.

### 17. `hosted()` lock and Arc clones per lookup
What the code does: `let mut made = r.host.made.lock()…` (resource.rs:1679) … `made.clone()` (1751), even when the copy exists. `host_resource` drops the clones at once.
How sure: confirmed. The count is inferred from callers listed by 042-F1.
Fix direction: a `OnceLock`/atomic pointer for the made copy, with borrowed returns.

### 18. Placed-view resolution mutexes
What the code does: `takes()` → `object_at` → `TARGETS_AT.lock()` then `ADDRESSED.lock()` (resource.rs:3047-3053). `placed_texture_with` calls `takes(view)` (descriptor/host.rs:3686), then `cast_at` (`TARGETS_AT.lock()`, 1578), then `texture_at` → `PLACED_TEXTURES.lock()` (3395), because the per-thread cache is "default off" (3302-3312). `alias_of` locks `TARGETS_AT` (1520). Placed views "are asked at every use" (draw.rs:7557-7563).
How sure: confirmed. The per-frame use count is not shown.
Fix direction: resolve once per placed view and store the result; enable the thread cache by default (entries are append-only).

### 19. `memory::ready` global mutex and uncached misses
What the code does: `let mut guard = memory();` (memory.rs:683) per draw. `list.first_use(key(each, c.id))` runs before `if c.used.get() + IDLE_FRAMES <= now {` (783 vs 787). `map` caches only "not the title's memory" (`self.refused.insert(page)`, 308). The "no copy holds the page" and no-UAV failures (317-324) repeat `crate::texture::committed` (a working-set syscall) and two `shadow::find` calls per draw. `name` always maps `address + 4 MiB` (549).
How sure: confirmed. The number of such draws is not shown.
Fix direction: a per-frame non-idle list, the idle test before `first_use`, and caching negative answers per frame.

### 20. Diagnostics counting in release `take_exact`
What the code does: `crate::regions::why(a, b, crate::regions::Why::Final);` (shadow.rs:3124) and `crate::regions::why(a, b, crate::regions::Why::BySize);` (3135) have no cfg, unlike 2872-2874, 2988 and 3034. `why` takes `REGIONS.read()` and runs `counters` (two O(n) scans) per border (regions.rs:1425-1440). The only consumer is `regions::log`, reached from diagnostics-only copystat.
How sure: confirmed. The number of exact ranges a frame is not shown.
Fix direction: gate both calls on `diagnostics`.

### 21. 4 MiB windows held
What the code does: `const WINDOW: u64 = 4 << 20;` (shadow.rs:4799). `window_reach` reads to the window end for unsized asks (4840-4843). `let_go_idle` keeps any window with `s.owned`, other `Arc` holders, or a slot referencing its buffer (1621-1624).
Why it costs: by its own measure, "803 windows held 3.3 GB … all that was ever asked for in them lay within 1.6 GB" (4790-4791). That is ~1.7 GB of host memory or VRAM held needlessly, and the slot-pinned share grows as streaming moves on.
How sure: confirmed. The null-page refresh cases quoted in 4766-4768 and 4850-4852 are now refused (4769-4774, 4859-4865).
Fix direction: size windows to the asked span on a shared grid key; let slots hold windows weakly.

### 22. `LOOSE` per ask
What the code does: `let mut map = LOOSE.lock()…` (shadow.rs:4847). The `note` closure does `shadow.asked[0].fetch_min(address, …); shadow.asked[1].fetch_max(end, …);` (4869-4870) on every hit.
How sure: confirmed. The ask count is not shown.
Fix direction: read before the RMW, and a read-mostly map.

### 23. Write-watch asking path
What the code does: `writes` takes `let mut j = journal_write();` (watch.rs:453), then `known_view(&guards(), first)` (471) and the kernel call, all under that lock. `ask_once` does `known_view(&guards(), first)` per lone range and `ask_kernel(j, first, last)` per range under `journal_write()` (278-303). `ask_run` splits failing runs `pieces.split_at(pieces.len() / 2)` recursively (361-363). `asked`/`writes` `collect()` a fresh Vec per call (426, 446-450, 459-462).
How sure: confirmed. Per-call costs come from comments (30-70 µs per asking, 68-69). Counts are from older runs.
Fix direction: do the kernel call outside the journal lock, filter views once, cut runs at reservation borders, and use caller scratch.

### 24. Clean-block scan
What the code does: `for &b in set.range(first..last) { if b > expected { runs.push((expected, b)); } expected = b + 1; }` (watch.rs:777-782), linear in clean blocks, under `GUARDS`. The comment says ~150,000 a frame (829).
Fix direction: an interval set.

### 25. `SPANS`
What the code does: `self.reads.push((self.next, at, end));` under `SPANS`, and on drop `s.reads.iter().position(|r| r.0 == self.0)` plus `notify_all` if anyone waits (watch.rs:1443-1465).
How sure: confirmed. The read count is inferred from 12,000 copies a frame.
Fix direction: sharded or lock-free reader counts.

### 26. `protect_aliases`
What the code does: `let aliases = crate::titleviews::aliases_of_block(block * BLOCK); if aliases.len() >= MANY_VIEWS {` (watch.rs:1075-1076). `aliases_of_block` collects the whole set (titleviews.rs:59-62).
Fix direction: return a count first, or stop at `MANY_VIEWS`.

### 27. Commit/decommit per allocation
What the code does: the pager does `VirtualAlloc(at as *const _, len, MEM_COMMIT, PAGE_READWRITE)` (pager.rs:588) per block hand-out and `VirtualFree(at as *mut _, len, MEM_DECOMMIT)` (619) per give-back, with `Locked::take()` (822/913) and `state()` (846/919) held. wcdemand does `VirtualAlloc(from as *const _, to - from, MEM_COMMIT, …)` under `LIVE` per title allocation (wcdemand.rs:100-105) and `VirtualFree(from as *mut _, to - from, MEM_DECOMMIT)` per free (124-141). It is armed with no switch (apps/larp/src/hooks.rs:410-411).
Why it costs: two syscalls per cycle, a TLB shootdown per decommit, and demand-zero faults when the pages are reused, all while title locks are held.
How sure: confirmed. Rates are counted per frame by both modules' debug lines and are not shown here.
Fix direction: a bounded committed free list with hysteresis, and syscalls outside the locks.

### 28. Pager release under the title's lock
What the code does: `free_map` holds `t` and `g` across `st.unblock(…)` (which calls `pieces::released`/`rt::released`, 676-677) and `crate::texevents::unmapped(at, bytes as usize);` (pager.rs:955). `release` scans `q.uploads` (texevents.rs:2650).
Fix direction: collect the ranges and release after the locks are dropped.

### 29. `placed()` locks
What the code does: `let _one = EVENT.lock()…` (texevents.rs:1302) for the whole call. `with_registry` runs up to three times. Inside the last one: `with_queue(|q| q.uploads.push(…)); … send_late(&late);` (1421-1423), with `send.lock()` on the channel (983).
Fix direction: drop `EVENT`, and push/send after the registry lock.

### 30. AGAIN refills
What the code does: `Some(e) if e.key == key && e.first == first => (AGAIN, Some(e.hosted.clone())),` (texevents.rs:1336), followed unconditionally by `let late = Late::new(hosted, shape, address); with_queue(|q| q.uploads.push(…)); send_late(&late);` (1420-1423). The module premise is that the title keeps a view's memory unchanged until release.
How sure: confirmed that every AGAIN re-reads and re-uploads. The share of AGAIN events is not shown, and whether the bytes did change cannot be told (the hash is diagnostics-only, `check_on`, 3700-3702).
Fix direction: skip the upload on AGAIN for a drained texture, or keep a cheap content generation.

### 31. New texture per level change
What the code does: in texevents, `Some(e) if e.key == key => (LEVELS, None),` → `None => match Hosted::make(&shape, kind) {` (1337, 1358), then a full read and upload. In mips, `ops.push(Op::Copy { from: old.clone(), into: hosted.clone(), subresources });` for every kept level (mips.rs:1495-1525).
Fix direction: GPU-copy the levels already held and upload only new ones; for drops, use a narrower view.

### 32. `ours()` re-uploads
What the code does: `with_registry(|r| { let hit = r.meeting(start, end); … q.uploads.push(Pending { late: Late::new(e.hosted.clone(), e.shape.clone(), a), … })` for every hit, with `e.hosted.queued.fetch_add(1, Relaxed);` never tested (texevents.rs:2675-2701). No `send_late`, so rank 6's drain reads each one.
Fix direction: dedupe by `queued`/address before pushing, and a lock-free "registry covers this span" test first.

### 33. Unmap and video detile on the title's thread
What the code does: `extern "system" fn unmap(…) { … crate::texevents::object_unmapped(this); }` (resource.rs:3551-3554) → `feed(address, found, Fill::Unmap, &UNMAP_COUNTS, 0)` (texevents.rs:3042) → `feed_made`, which reads and detiles once per texture at the address (3218-3344). Video: "No event is skipped as a repeat" (3424).
Fix direction: hand the address to the texture thread; detile once and GPU-copy to the other textures.

### 34. Whole-buffer upload at lock close
What the code does: `let mut sends = OWNED_SENDS.lock()…` (shadow.rs:3924), then in `owned_upload_held` `crate::host::read_title(shadow.start as *const u8, into)` of `shadow.len` bytes (3993/4009). Readbacks use `let mut beside = vec![0u8; len as usize];` (4003). The submit thread's `owned_sends` takes the same lock.
Fix direction: send only the locked range, and read outside the lock with a sequence number for order.

### 35. Copyback scan per submission
What the code does: `for run in runs { for (resource, copy) in run.wrote() {` (copyback/buffers.rs:453-454). `wrote()` is `self.deferred().wrote.iter().map(|(&k, c)| (k, c.clone())).collect()` (host.rs:12842-12844). It is filled on every write use: `self.deferred().wrote.entry(resource as usize).or_insert_with(|| copy.clone());` (host.rs:12073).
Fix direction: reverse the lookup (check each kept texture in the list's map in place).

### 36. Zero-fill of committed resources
What the code does: `unsafe { ptr.as_ptr().write_bytes(0, layout.size()) };` (resource.rs:1113) after the title allocator. The default allocator is a plain `alloc(layout)` (xmem.rs:669). Render, depth and UAV targets' title memory is never read on the CPU.
Fix direction: skip the zeroing for host-written textures, or get pre-zeroed pages.

### 37. Depth twins
What the code does: for `desc.flags & DEPTH_AND_UNORDERED == DEPTH_AND_UNORDERED` (resource.rs:466) it runs `CreateCommittedResource` of an R8/R16/R32 twin (492-501) and `crate::residency::set_resource(&host.device, &texture, crate::residency::Priority::Critical);` (510). It is called unconditionally from `hosted` (1715).
How sure: confirmed. The number and size of such textures and how many twins go unasked (`Twin::asked`, diagnostics) are not shown.
Fix direction: make twins lazily on first UAV use, without Critical priority.

### 38. Blocking level reads
What the code does: `graphics.ExecuteCommandLists(…); graphics.Signal(fence, sent)?; … wait_card(event, "a mip level read back");` (host.rs:9557-9563), reached from `level_image` (mips.rs:2376-2389), once per level in `memory_start` (2424-2447).
Fix direction: keep the detiled CPU bytes for CPU-read textures, or read back asynchronously or on the copy queue.

### 39. Detile on the storage worker and the placing thread
What the code does: `let d = detile(Detile { … })` in `landed` before the status entry is written (mips.rs:1075-1100), and in `hand_out_loaded` "detiled here, on the calling thread" (1948-1956, 2001-2011).
Fix direction: a detile pool, or return the handle and detile asynchronously.

### 40. Owned-copy heaps
What the code does: "a range is never placed twice" (ownedslab.rs:12). `if !may_grow(counts.live.load(Relaxed), counts.kept.load(Relaxed), bytes) { return None; }` (140-142) sends the copy to a committed buffer. `may_grow` allows `kept + HEAP <= 2*(live+size) + SLACK` (95-101).
How sure: confirmed. Downgraded from high because whether play reaches the bound (live copies with long lives) is not shown. A count of the `None` returns would settle it.
Fix direction: reuse freed ranges (clear them on the GPU) or sub-allocate from one buffer.

### 41. Resource create/release locks
What the code does: `Drop for Resource` locks `TEXTURES`, `TARGETS_AT` and `ADDRESSED`, calls `object_changed`, `crate::texture::forget` (which runs `HOST_WRITTEN_AT…retain(|_, d| d.5 != resource)`, texture.rs:326), then `descriptor::forget`, `copyback::buffers::forget` and `shadow::unregister` (resource.rs:2620-2704).
Fix direction: index `HOST_WRITTEN_AT` by resource and skip forgets that cannot apply.

### 42. `in_execute_read` slow path
What the code does: `if let Some(hit) = EXEC_READ_FAST.contains_range(at, end, true) { return hit; } in_execute_read_slow(&REGIONS.read()…, at, end)` (regions.rs:1365-1368). The snapshot is withdrawn if any smaller or equal reservation overlaps an exec-read one, or if there are more than 8 (1248-1256).
How sure: cannot tell whether the title's layout overflows. The reservation table never drops entries (041-F4), which makes overflow more likely over a session.
Fix direction: precompute the partition at publish time.

## Only with a switch or in diagnostics builds
| title | where | which switch or build | cost when on | ids |
|---|---|---|---|---|
| Per-frame hashing sweeps on the submit thread (buffer objects 16 MiB/frame, taken ring members without a budget, texture registry 64 MB/frame plus fed objects at use) | bufobj.rs:1181-1285; wcheap.rs:1466-1523; texevents.rs:3493-3569, 3710-3752 | diagnostics build (host.rs:11223-11224, texevents.rs:3631-3638 cfg) | 16-64 MB copied+BLAKE3 a frame each ≈ 5-30 ms a frame | 002-F5, 056-F5, 053-F13 |
| Stack chains with `GetModuleHandleExW` per frame on ring uses, misses and creations | bufobj/rings.rs:211-234; bufobj.rs:1090-1120; seen.rs:118-136, 254-296; wcheap.rs:858-881 | diagnostics build | tens of µs per call; ring-use hook ≈ several ms a frame (213 lists) | 002-F6, 002-F7, 002-F8, 056-F8 |
| Root-view writer chains | writers.rs:237-288 | diagnostics + `LARP_WRITERS=1` | a few µs × thousands of binds ≈ several ms a frame | 056-F7 |
| Counting allocator's shared cache line | copystat.rs:351-461 | diagnostics build | contended RMW per allocation and free | 005-F8 |
| Per list-call timing and counters; 80 counters on 10 shared lines | copystat.rs:138-143, 1016-1040 | diagnostics build | ≈30k calls × ~140 ns ≈ 4 ms a frame; false sharing 0.1-1.5 ms | 005-F9, 005-F10 |
| Per-submission pipeline-name string for the card-wait table | copystat.rs:290-313 | diagnostics build | 0.1-1 ms a frame | 005-F11 |
| Once-a-second report on the present thread with VirtualQuery; memory-map walk every 6 s | copystat.rs:528-576, 701-711, 1113-1491 | diagnostics build | one-frame hitch a second; ~89 ms blocking of memory calls every ~6 s (comment 524-527) | 005-F12, 005-F13 |
| Global mutex maps per refresh/compare, timing-run notes, fence asks, GetThreadTimes per submission | copystat.rs:163-169, 220-340, 1044-1079, 1506-1550 | diagnostics (F15 also `LARP_GPU_TIMING`) | small; FENCE_ASKS can grow | 005-F14, 005-F15, 005-F16, 005-F17 |
| Verify snapshot of all readback objects per submission | copyback/readbacks.rs:469-486 | diagnostics build | extra full-object copies and hashes every ≤8 frames per object | 005-F6 |
| Host command-list hooks (sharded mutex per call, Dispatch map, barrier `GetDesc`, ExecuteIndirect scan) | passes.rs:150-497 | diagnostics build (host.rs:7916-7917) | ≈1 ms a frame for 25,000+ calls | 031-F5, 031-F6, 031-F7, 031-F8 |
| Reservation counting per title read; `regions::log` holds the lock while formatting | regions.rs:1338-1350, 1512-1563, 1756-1889 | diagnostics build | lock + O(n) scan per read | 041-F9 |
| Texture census under `TEXTURES` | resource.rs:1840-1993 | diagnostics build (copystat.rs:688) | periodic hitch blocking texture create/release | 042-F11 |
| Unbounded diagnostics sets (`OPEN_USES`, `PLACED_RAW`, `Doubts.known`, `SHOWN`) and per-refresh/report allocations | bufobj.rs:1130-1155; resource.rs:3213-3215, 3363-3377; texevents.rs:3786-3790, 3916-3937; wcheap.rs:1057-1170, 1423-1441, 1531-1539; writers.rs:111, 312-316 | diagnostics build | growth over a session; mutex per use | 002-F9, 043-F10, 053-F14, 056-F6, 056-F9 |
| Constant-range check, bvh walker count | constcheck.rs:118-284; bvh.rs:229-243 | diagnostics build | shared-line RMWs per bind; mutex per dispatch | 004-F8, 002-F11 |
| Loop report | loopreport.rs:71-113 | diagnostics + `LARP_LOOP_REPORT=1` | negligible | 027-F9 |
| Card timestamps per pipeline change | cardzones.rs:305-388, 764-840 | `LARP_CARD_TIMES` (any build) | thousands of EndQuery + resolves a frame | 004-F6 |
| Profiler marks re-ask `is_connected` per key change | cardzones.rs:323-341 | `--features tracy` | thousands of uncontended locks a frame | 004-F7 |
| MVFG frame generation: per-level dispatch + global UAV barrier; PQ re-encodes; double neighbourhood loads; 4 atomics per texel | mvfg.hlsl:79-242, 399-469 | frame generation on with the MVFG generator (shipped: frame generation off) | ≈0.1-0.3 ms per generated frame for the barriers (028-F13); GPU ALU/loads for the rest | 028-F13, 028-F14, 028-F15, 028-F16 |
| `mfg::enabled` env read per present; DLSS-G byte rescans | mfg.rs:77-79, 646-751 | frame generation on (and `LARP_MFG_UNLOCKER`, Ada, for F8) | µs per present; multi-MB scans on toggle | 027-F7, 027-F8 |
| Medium perf panel built on the present thread every 250 ms; strip clone; font Scale2x; unicode cache; small-panel painter; recorder mutex per present | overlay/perf.rs:314-324, 542-559; overlay/painted.rs:47-83, 217-221; overlay/font.rs:112-175, 348-353; overlay/painted/small.rs:57-89; canvas.rs:302-406 | a perf panel shown (hotkey or `LARP_PANEL_*`) | periodic spike every 8th frame; ~1 ms per paint on its own thread | 030-F5, 030-F6, 030-F7, 030-F8, 030-F9, 030-F10 |

## Rejected or downgraded
| slice finding id | what it claimed | why it is wrong or smaller, with the lines that show it |
|---|---|---|
| 048-F4 | Snapshot, compare and merge read write-combined mapped windows over the bus; "under 1 MB a frame took the snapshots … to 26-120 ms" (high) | The 26-120 ms measurement (shadow.rs:2285-2290) is the doc of `closing`: card-copy Closed ranges once went through `writing` and now take `closing` (2291-2303), with no snapshot. For real shader writes into mapped windows, the doc says "that run: '0.0 MB compared in 0 ranges of windows outside buffers'" (335-340). The path exists and is counted (`MAPPED[3]`, 2317-2319). Downgraded to low. |
| 048-F9 | Snapshots over 64 MiB are re-made, ~42,000 page faults for a 174 MB buffer (medium) | `give_back` drops buffers over 64 MiB (756-759), but `copy_jobs` writes only the declared parts (1081-1111), so faults scale with bytes snapshotted, not with the copy's length. Copies with a card buffer take no snapshot (2347-2350), and the big title buffers go to the card (comment 246-250). Downgraded to low. |
| 055-F12 | `unguarded` allocates up to six Vecs per change of mapping (650-1,100 a frame) (medium) | A single-block fast path with no Vec covers the common single-page remaps (watch.rs:1723-1752: "zero `Vec` allocations under `GUARDS`"). Temporaries are made only for multi-block changes. The wait on `GUARDS` itself is rank 2. Downgraded to low. |
| 042-F2 | Host copy made on the first using thread under the texture's lock (high) | Confirmed, but placed textures (the streaming bulk) take `texheap` (resource.rs:2381-2391) and alias-pool members are placed (2415-2438). Only committed, at-address and `texture_at` textures pay ~0.31 ms. Medium (rank 10). |
| 052-F1 | AGAIN refills re-upload unchanged bytes (high) | Confirmed that it re-uploads (1336, 1419-1423), but neither the share of AGAIN events nor whether the bytes really are unchanged can be told from the code; the work runs mostly on the texture thread. Medium (rank 30). |
| 049-F2 | `merge_under_writes` settles flights (high) | The mechanism is confirmed (2693-2761), but the frequency is not shown. The 4-5 settles a frame in the comment (2700-2705) were before the journal fallback that now exists (2706). Medium (rank 9). |
| 030-F1 | Once the heap bound is reached, every owned copy is committed at 1-3 ms (high) | `may_grow` only stops heaps when kept > 2×(live+size)+64 MB (ownedslab.rs:95-101). Whether play reaches that is not shown, and the 1-3 ms figure is the RTX 5060 measurement of the pre-slab path (4-9). Medium (rank 40). |
| 049-F7 (part) | Unsized asks refresh "the window at 0 … 1-45 ms" | The window-at-0 and null-page cases (comments 4121-4126, 4766-4768, 4850-4852) are now refused: `if address < NULL_PAGE { … return None; }` (4769-4774) and `if start < NULL_PAGE {` (4859-4865). The 4 MiB memory claim stands (rank 21). |
| 028-F13 | MVFG pyramid barriers cost up to ~1.5 ms a title frame (medium) | MVFG runs only when frame generation uses that generator (dlssfg.rs:1569). The shipped configuration has frame generation off. Moved to the switch table. |
| 027-F7, 027-F8 | `mfg::enabled` per present; DLSS-G rescans | Reached only through frame-generation switching (slfg/dlssfg callers). Frame generation is off in the shipped configuration. Moved to the switch table. |
| 041-F2 (arithmetic) | ~80,000 classifier queries × 50-150 ns = 4-12 ms | Upper bound: it assumes most queries fall inside the taken bounding box, which the code does not show (regions.rs:349-355 answer exactly outside it). Kept medium, merged into rank 14 with a lower estimate. |
| 043-F2 (rate) | "Two new textures in a frame already cost about 0.6 ms" | The per-creation figure is real (texheap.rs:5-8), but the texheap path, not this one, covers "the title's streaming … by the thousand a second" (2381-2383). Merged into rank 10 as medium. |

## Low findings
Each line gives the title | where | ids.
- Release-build atomic counters `EVER` and `Object::events` that only diagnostics read | bufobj.rs:894-899, 914-921, 957-981, 1050-1055 | 002-F3
- Heap-bound rescans walk the whole object map under the write lock | bufobj.rs:330-358 | 002-F4
- Packed index extent read allocates and copies up to 64 KiB per geometry per build | bvh.rs:55-77 | 002-F10
- Readback copies of whole textures each writing submission, with barriers | copyback.rs:222-275; copyback/buffers.rs:476-495 | 004-F2
- Redundant CPU zeroing of memory D3D12 or the allocator already zeroed (readback blocks; the 16 MiB memory directory on the title thread) | copyback/buffers.rs:156-164; memory.rs:224-282 | 004-F3, 027-F5
- A committed readback resource made and destroyed per readback item | copyback/buffers.rs:557-623 | 004-F4
- Owed copies re-queued with linear scans (failure path) | copyback/buffers.rs:508-516 | 004-F5
- Readback buffer pool capped at 4 per object, so past that one is created per copy | copyback/readbacks.rs:120-136 | 005-F1
- Whole-object BLAKE3 hash through a guarded read at every landing and every lock close | copyback/readbacks.rs:540-549, 595, 664 | 005-F2
- Landing writes each range with a kernel call (merged into rank 5) | copyback/readbacks.rs:583-590 | 005-F3
- Global UAV barrier ahead of copy-back copies | copyback/readbacks.rs:499 | 005-F4
- Every list's readback write list cloned per submission | copyback/readbacks.rs:431-447 | 005-F5
- Readback `RwLock` per title lock/unlock (merged into rank 14) | copyback/readbacks.rs:345-350 | 005-F7
- `made::at` global mutex per host object; `made::log` formats each frame line whatever the log level | made.rs:26-60 | 027-F6
- `mfg::enabled` env read per present [frame generation only] | mfg.rs:77-79 | 027-F7
- DLSS-G module rescans [frame generation + `LARP_MFG_UNLOCKER`] | mfg.rs:646-751 | 027-F8
- Transient read buffers allocated zeroed then overwritten | mips.rs:448-451, 784 | 028-F6
- `GetCopyableFootprints` per kept piece only for a diagnostics counter, under the MIPS lock | mips.rs:1508, 1521-1522 | 028-F7
- Detile does a footprint call per piece and quadratic slice bookkeeping | mips.rs:1255-1384 | 028-F8
- One global MIPS mutex for storage workers, stream tick, views and submission; DXGI query under it | mips.rs:510-515, 936-950, 1720-1738 | 028-F9
- Row prefix of every loaded texture copied and kept | mips.rs:1970-1971 | 028-F10
- A level image is copied three times | mips.rs:2387-2388, 2464-2466 | 028-F11
- Small per-call allocations on landing and CPU-image paths | mips.rs:961-962, 1428 | 028-F12
- MVFG resolve re-encodes fetches [frame generation only] | mvfg.hlsl:229-242, 399-469 | 028-F14
- MVFG prep loads the neighbourhood twice [frame generation only] | mvfg.hlsl:79-110 | 028-F15
- MVFG scatter: 4 atomics per texel and a second pass [frame generation only] | mvfg.hlsl:139-175 | 028-F16
- Premise summary line formats counts in release | mips.rs:2836-2843 | 028-F17
- Every owned copy takes at least 64 KiB | ownedslab.rs:125 | 030-F3
- Slab mutex held across `CreateHeap` | ownedslab.rs:143, 169-174 | 030-F4
- Medium panel built on the present thread every 250 ms [panel shown] | overlay/perf.rs:314-324, 542-559 | 030-F5
- Painted strip cloned per show [panel shown] | overlay/painted.rs:217-221 | 030-F6
- Scale2x glyphs recomputed per character per raster [panel shown] | overlay/font.rs:112-175 | 030-F7
- Unicode glyph cache clones the mask under a global mutex; no eviction [panel shown] | overlay/font.rs:348-353, 439 | 030-F8
- Small-panel painter allocates a ~1 MB canvas per paint [panel shown] | overlay/painted/small.rs:57-89; canvas.rs:302-406 | 030-F9
- Recorder mutex and clock reads per present [panel shown] | overlay/painted.rs:47-83 | 030-F10
- Each block hand-out re-asks the storage scheduler about every resting block under both pager locks | pager.rs:540-578, 636-639, 722 | 031-F3
- Buddy allocator splits larger blocks at lower addresses before exact-size free blocks | pager.rs:433-442 | 031-F4
- Dispatch hook global HashMap per dispatch [diagnostics] | passes.rs:294-297 | 031-F6
- ResourceBarrier hook `GetDesc` + mutex [diagnostics] | passes.rs:337-367 | 031-F7
- ExecuteIndirect hook `RwLock` scan [diagnostics] | passes.rs:303-308 | 031-F8
- Reservation table only grows; O(n²) publish under the write lock per reservation | regions.rs:1294-1318, 1238-1286 | 041-F4
- Graphics-heap queries allocate and sort when more than 8 runs; per map entry in `heap_buffer` | regions.rs:1459-1508 | 041-F5
- Taking/untaking a buffer takes the `OWNED` write lock and a second mutex, even for buffers never taken | regions.rs:903-930, 182-211, 409-423; wcheap.rs:932-936 | 041-F6, 056-F3
- Release-build error counters and a global mutex per stale read or refusal | regions.rs:1601-1610, 1680-1711 | 041-F7
- Residency priority: two QueryInterface calls and a kernel call per created resource | residency.rs:133-181 | 041-F8
- `HostTexture::layouts` allocates a Vec per call | resource.rs:2063-2070 | 042-F7
- `HostTexture::stated` rescans all subresources per barrier entry | resource.rs:2074-2105 | 042-F8
- Target/depth view descriptions repeat the host lookup and `GetDesc` | resource.rs:633-641 | 042-F9
- `footprint` builds a full console layout per call | resource.rs:199-215, 1018-1061, 1426-1466 | 042-F10
- Release-build statistics atomics on the recording path | resource.rs:343-344, 401-402 | 042-F12
- `host_resource`/`host_copy` lock and clone (merged into rank 17) | resource.rs:2217-2245 | 043-F6
- `shape_of` calls `GetDevice` and `CheckFeatureSupport` per host texture | resource.rs:2182-2206 | 043-F7
- `textures_at` allocates two Vecs and takes two global locks | resource.rs:3019-3039 | 043-F8
- `placed_bytes_from` computes the console layout twice | resource.rs:3260-3272 | 043-F9
- Once-a-second window sweep under `LOOSE` with two COM calls each | shadow.rs:1601-1643 | 048-F11
- Per-piece and per-call allocations in merge and compare helpers | shadow.rs:1081-1414, 2553 | 048-F12
- `card_dirty` locks per card copy per send | shadow.rs:438-464 | 048-F13
- Shader writes to mapped windows read over the bus (downgraded) | shadow.rs:2317-2319, 2380-2382, 1124-1126, 2521-2532 | 048-F4
- Snapshot buffers sized to the whole copy; over 64 MiB re-made (downgraded) | shadow.rs:726-783, 2383-2391 | 048-F9
- `take_exact` per-range allocations and release-build region accounting (merged into rank 20) | shadow.rs:3109-3142 | 049-F10
- `update`, `stale_why`, `merge_under_writes` allocate per call (64 KiB zeroed `title`) | shadow.rs:2631-2915 | 049-F11
- `unregister` drops the copy under the table's write lock | shadow.rs:4046-4053 | 049-F12
- Overlap search in release whose result is thrown away | texevents.rs:1341-1351, 1425-1426 | 052-F4
- Every read goes title memory → thread-local buffer → detile (one extra copy) | texevents.rs:1149-1176, 919-924 | 052-F6
- Thread-local read buffer keeps the largest texture ever read, per thread | texevents.rs:1125-1127, 1152-1155, 3305-3309 | 052-F7, 053-F8
- Upload arenas not reused; own buffer per upload over 8 MiB | texevents.rs:1031-1111 | 052-F8
- `hold()` registry and held-slots locks per changed slot making | texevents.rs:1960-2124, 741-760 | 052-F9
- `takes()` locks two maps per call (merged into rank 18) | texevents.rs:126-129 | 052-F10
- Per-submission scans of held and lingering slots under locks | texevents.rs:2179-2273 | 052-F11
- Caches that only grow: `SHAPES`, `written` | texevents.rs:365-374, 1438-1440 | 052-F12
- Without unaligned-block support, host textures keep unfilled upper levels | texevents.rs:388-399 | 052-F13
- Slot making waits on another thread's placed-texture creation (`OnceLock`) | texevents.rs:577-615 | 052-F14
- Whole texture re-uploaded at each per-level Unmap | texevents.rs:2951-2963, 3029-3042 | 053-F5
- `feed_made` takes `OBJECTS` several times and allocates per event | texevents.rs:3240-3378 | 053-F7
- `Objects.filled` never pruned at release | texevents.rs:2929-2937 | 053-F9
- `release()` nested work under `REGISTRY` with a scan of queued uploads | texevents.rs:2617-2666 | 053-F10
- `freed_held` global mutex per changing making while any hold exists | texevents.rs:2471-2489 | 053-F11
- Drain re-locks every pending upload twice per pass | texevents.rs:3598-3687 | 053-F12
- Per-handle Vec allocations on the mip-handle send path | texevents.rs:2577, 2603-2605 | 053-F15
- Mapping thread waits for in-place reads while holding the title's mapping table | watch.rs:1626-1655 | 055-F10
- `unguarded` multi-block temporaries (downgraded) | watch.rs:1709-1801 | 055-F12
- Journal lock acquisition writes a shared "taker" cache line | watch.rs:660-699; stall.rs:226-238 | 055-F14
- `ask_ahead` per flush allocation, sort and `GUARDS` hold | watch.rs:80-132 | 055-F15
- `views_mapped` alias walk under `GUARDS` (frame reset: ~28,000 views) | watch.rs:992-1011 | 055-F16
- Contention on `GUARDS` turns in-place reads into `ReadProcessMemory` | watch.rs:1036-1053 | 055-F17
- Write-fault handler takes `GUARDS` for any write AV in the process | watch.rs:1814-1839 | 055-F18
- Journal `written` and `found` never pruned (bounded by address range) | watch.rs:30-55, 343-345, 404-413 | 055-F19
- `opening` builds two temporary Vecs and holds `GUARDS` across protection changes | watch.rs:1168-1190 | 055-F20
- QPC timing and shared counters per WC-heap alloc/free in all builds | wcdemand.rs:102-107, 137-143 | 055-F21
- `tex_lock`/`tex_unlock` query up to six shared indexes and a global mutex (merged into rank 14) | wcheap.rs:651-836 | 056-F1
- An open write lock with a null resource is never removed from `OPEN`, so that range is never made final | wcheap.rs:699-712, 769 | 056-F2
- Each write-lock close on a taken buffer queues a whole-buffer upload (merged into rank 34) | wcheap.rs:787-803 | 056-F4
- Diagnostics-only lows: 002-F8, 002-F9, 002-F11, 004-F6 (`LARP_CARD_TIMES`), 004-F7 (tracy), 004-F8, 005-F6, 005-F14, 005-F15, 005-F16, 005-F17, 027-F9, 031-F6, 031-F7, 031-F8, 041-F9, 042-F11, 043-F10, 053-F14, 056-F5, 056-F6, 056-F7, 056-F8, 056-F9 | see the switch table | as listed

## Shortcuts in this area
| path:line | text | costs time / costs memory / narrows behaviour only |
|---|---|---|
| crates/larp-gpu/src/console.rs:19 | "shortcut: later system updates gave Series S titles more (amount not published here); the title sizes nothing from this figure (it goes by the device type), so update it if a title does." | narrows behaviour only |
| crates/larp-gpu/src/copystat.rs:524 | "shortcut: the walk takes about 0.6 s on a thread of its own, and a query of a region of gigabytes holds up other threads' memory calls for its length (89 ms for the 6.2 GB pool), so it runs with every sixth memory line only." | costs time (diagnostics builds) |
| crates/larp-gpu/src/memory.rs:32 | "shortcut: a copy that is numbered is kept until nothing named it for [`IDLE_FRAMES`] frames, and there are at most [`COPIES`] of them (4 MiB windows mostly: 4 GiB at most). Every list of such a shader brings up to date the numbered copies something named in the last [`IDLE_FRAMES`] frames and, if it can store by address, declares them written (the bytes are compared on the CPU afterwards, as for any unordered access view): a dirty-page mask written by the shader would bound both." | costs time and costs memory (ranks 4, 8) |
| crates/larp-gpu/src/memory.rs:354 | "shortcut: a page of a title buffer inside this one that has a copy of its own is given this copy too." | narrows behaviour only |
| crates/larp-gpu/src/memory.rs:764 | "shortcut: a shader that reaches a page of an idle copy through a pointer it read (no root view, no constant, no fault: the page has its copy) reads it as it stands; the copy is brought up to date again once something names it." | narrows behaviour only |
| crates/larp-gpu/src/resource.rs:278 | "shortcut: copies between such a target and a texture the title fills itself in the 16-bit format are skipped ([`stands_in`]); convert them if a pass turns out to need one." | narrows behaviour only |
| crates/larp-gpu/src/resource.rs:1089 | "shortcut: the console runtime's own choice of page size and memory type is not known; this is the plausible one." | narrows behaviour only |
| crates/larp-gpu/src/resource.rs:1589 | "shortcut: as for `alias_of`'s answer, the texture is used after the table's lock is let go: the title releases a texture only after the lists that name it ran, and rewrites the views placed at it." | narrows behaviour only |
| crates/larp-gpu/src/shadow.rs:41 | "shortcut: only the ranges draws are known to read are brought up to date (vertex and index buffer views, constant buffers in tables, root descriptors, buffer views in tables); buffers read through directly indexed heaps keep what their first use copied." | narrows behaviour only |
| crates/larp-gpu/src/shadow.rs:2237 | "shortcut: what shaders wrote is found by keeping the range's bytes before the submission (a copy per declared range and submission); a GPU-side dirty mask would save that if big ranges make it slow." | costs time (and memory for snapshots) (rank 1) |
| crates/larp-gpu/src/shadow.rs:4788 | "shortcut: a window is 4 MiB however little of it is read (the memory line says how much was ever asked for, and how much was ever copied): 803 windows held 3.3 GB in one run's gameplay, and all that was ever asked for in them lay within 1.6 GB; …" | costs memory (and time: refreshes of unsized asks to the window end) (rank 21) |

## Measured-cost comments in this area
- crates/larp-gpu/src/cardzones.rs:61-63 (an observed failure, not a cost), 69 (also 1154), 905-908, 979-980
- crates/larp-gpu/src/copystat.rs:299-301, 346-350, 375-378, 518-523, 524-527, 1108-1112, 1275-1278
- crates/larp-gpu/src/host.rs:14210-14215 (in `write_mapped`; describes the replaced `WriteProcessMemory` path: "1.2-1.9 s a frame for 430-800 pieces")
- crates/larp-gpu/src/made.rs:9-11
- crates/larp-gpu/src/memory.rs:51-52, 759-763
- crates/larp-gpu/src/mips.rs:166-170
- crates/larp-gpu/src/ownedslab.rs:4-9
- crates/larp-gpu/src/regions.rs:114-117
- crates/larp-gpu/src/resource.rs:1323-1327, 1807-1808, 2381-2383 (a rate), 3257-3259
- crates/larp-gpu/src/texheap.rs:5-8 (quoted by 043-F2: "171,774 of them in 150 s at 0.31 ms each on the title's render thread, 72% of the time of its long frames")
- crates/larp-gpu/src/shadow.rs:86-88, 215-217, 221-226, 246-250, 327-330, 338-339, 542-549, 729-731, 826-830, 1588-1590, 2285-2290, 2309-2312, 2464-2468, 2700-2705, 2834-2836, 3900-3903, 4121-4126, 4766-4768, 4788-4798, 4850-4852
- crates/larp-gpu/src/texevents.rs:427-430, 1299-1300, 1915-1917 (a count)
- crates/larp-gpu/src/watch.rs:66-69, 76-78, 222-225, 263-266, 286-288, 543-544, 576-578, 634-636, 797-799, 829, 913-916, 998-999, 1162-1163, 1229-1231, 1388-1392
- crates/larp-gpu/src/writers.rs:24-26 (a count), 116-118 (qualitative)

## Themes and unknowns
- **Title memory is mirrored, not shared.** Most of the top cost comes from keeping host copies of title memory coherent in both directions. Title → copy: write-watch askings, page guards with faults, whole 64 KiB page refreshes, and 4 MiB windows (ranks 2, 3, 21, 23-26). GPU → title: snapshot and compare of declared ranges, per-run kernel writes, and settles (ranks 1, 4, 5, 9, 11-13). The code's own shortcuts name the missing piece twice: a GPU-written dirty mask (memory.rs:32, shadow.rs:2237). Measured comments put these in the tens of ms a frame, against a 31 ms frame.
- **Global locks on per-draw, per-copy and per-view paths.** `GUARDS`, `REGISTRY`, `EVENT`, `MEMORY`, `LOOSE`, `TARGETS_AT`/`ADDRESSED`/`PLACED_TEXTURES`, the `BUFFERS`/`OWNED`/`OBJECTS` RwLocks and `SPANS` are taken from the title's recording threads, the submit thread and the relay. Several are held across system calls (VirtualProtect, NtWriteVirtualMemory, CreateCommittedResource, GetWriteWatch). The lock-free fast paths only answer "outside the span".
- **Work on the thread the frame waits on.** Texture detiles in the drain, `writing` per declaration, snapshot waits, settles, the readback scan and `take_exact` counting all run on the submitting thread. Host-texture creation, Unmap detiles, level reads and zero-fills run on title threads.
- **Growth over a session that fits "slower after playtime".** Placed-view textures are never released (rank 7). Numbered copies are kept up to 1,023 (rank 8). Windows pinned by slots or GPU-owned are never let go (rank 21). Owned-copy heaps hold dead ranges (rank 40). The reservation table, `SHAPES`, `written`, `Objects.filled` and the journal only grow (lows). The first three can reach GB of host memory or VRAM.
- **Release builds doing diagnostics work.** `regions::why` in `take_exact`, `EVER` and `events` counters, wcdemand timing, release `MERGED`/`WIDE_POOL`/`OWNED_UPLOADS` counters, the overlap search thrown away in `placed()`, and `GetCopyableFootprints` for `CARD_BYTES`.
- **What could not be settled from the code.**
  - Per-frame counts that set the severity of ranks 5-6, 9, 14-19, 27-34 and 38-42: runs per write-back piece; bytes read at drains; settles; in-span classifier queries; placed-view uses; memory-by-address draws and lists; pager and WC-heap allocs/frees; AGAIN/LEVELS events; Unmaps; lock closes; level reads; owned-copy fallbacks; exec-read snapshot overflow.
  - Almost all of these are counted, but release builds compile out most of the counters (`add()` in texevents, `STORED`, `SNAP_STATS`) or print them only from diagnostics `copystat`.
  - A diagnostics or tracy run of a long session, reading the memory line (`placed_textures()`, windows held, numbered copies), `MERGE_SETTLES`, `BYTES_AT_DRAIN`/`DEFERRED`, `WHOLE`, pager/wcdemand commit figures and guard-fault counts, would settle them.
  - The measured comments quoted are from earlier runs (some under Wine, some at 375-800 ms frames) and give orders of magnitude, not current costs.
