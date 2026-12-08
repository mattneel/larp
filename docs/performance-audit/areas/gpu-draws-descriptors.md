# Area: gpu-draws-descriptors
## Reports read
| slice id | lines of the report | findings in it |
|---|---|---|
| larp-gpu-006 (descriptor.rs) | 1-191 | 15 (F1 high; F2-F7 medium; F8-F15 low) |
| larp-gpu-007 (descriptor/host.rs 1-2557) | 1-132 | 10 (F1-F3 medium; F4-F10 low) |
| larp-gpu-008 (descriptor/host.rs 2558-5113) | 1-146 | 11 (F1 high; F2, F8 medium; rest low) |
| larp-gpu-009 (stripes.rs, read_tests.rs, stage.rs, device.rs) | 1-186 | 14 (F1-F3, F5-F9 medium; F4, F10-F14 low) |
| larp-gpu-012 (draw.rs 1-2695) | 1-191 | 15 (F1 high; F2-F7 medium; F8-F15 low) |
| larp-gpu-013 (draw.rs 2696-5390) | 1-152 | 11 (F1, F2 high; F3 medium; F4-F11 low) |
| larp-gpu-014 (draw.rs 5391-8083) | 1-221 | 18 (F1, F3-F7 medium; rest low) |
| larp-gpu-017 (heapfeed.rs, heaps.rs) | 1-178 | 14 (F1, F2, F12 high; F3-F5, F11, F13 medium; rest low) |
| larp-gpu-044 (root.rs, rootsize.rs) | 1-65 | 4 (F1 medium; F2-F4 low) |
| larp-gpu-050 (sharpen, shows, signature, skinstat, slfg, slfg/abi) | 1-128 | 9 (F1, F4, F7 medium; rest low) |
| larp-gpu-051 (slotfree, sparse, staging, stall, streamed, submitzones, tablefill, tableslots, tdr) | 1-212 | 16 (F1-F6 medium; rest low) |
| larp-gpu-054 (texheap, texlevels, texture, titleviews, vmcalls) | 1-185 | 14 (F1, F6, F9 medium; rest low) |

## Ranked findings that apply to the shipped program
Counts used: 7,000-8,000 draws, 2,000 dispatches (about 17,000 stage binds: two stages a draw), 15,000 table fills, 213 lists, 9 submissions, 12,000 copy-queue copies, 31 ms a frame. Per-operation costs are estimates (uncontended lock ~20-50 ns, cross-core RMW ~50-100 ns, D3D12 view creation ~0.1-0.3 µs). "Aggregate" means summed over the title's recording threads, which run in parallel; the per-thread share is roughly the aggregate over 6-8 threads.

| rank | title | where (path:lines) | runs | estimated cost at the scale above, with the arithmetic | kind | verdict | slice finding ids |
|---|---|---|---|---|---|---|---|
| 1 | Heap buffer-view pass refreshes every picked, unwatched host copy whole every frame | crates/larp-gpu/src/draw.rs:4056-4081 (pass 3826-4101) | once a frame (first list binding a `SLOT_STRIDES` stage); the copies run at that list's submission | the code's own figure: "The pass costs some 30 ms a frame this way" (4062), i.e. about the whole 31 ms frame; not re-derivable from the code | frame time on the CPU (submission) | confirmed (measured-cost comment in the shipped path; no switch) | 013-F1 |
| 2 | Placed-view shape table only grows; once full (4,194,304) every placed view becomes a locked, BTree-indexed ownerless entry, 1M of them kept | descriptor.rs:554-583, 824-839, 801-861, 909-936 | per placed view create with a new shape; after the cap per placed view create | shapes ~120 B each in 1,024-entry pages + a 32 MiB index touched a page per new shape: ~70 MB at the comment's "hundreds of thousands in a session", ~0.5 GB at the cap; after the cap ~1M ownerless entries × ~300 B ≈ 300 MB and 3-4 BTree descents on 128-byte keys under `VIEWS` per placed view | growth over a session; then frame time | confirmed mechanism; how fast shapes appear after padding normalisation is not shown (resource desc keeps buffer width, view desc keeps element range) | 006-F1, 006-F2 |
| 3 | Resources made for placed texture views over object memory, and their VRAM host copies, are kept for the run | descriptor/host.rs:3710; resource.rs:3199-3206, 3394-3418 | per new (address, description) of a placed texture view resolved by `placed_texture` | one resource + one host texture per new pair, never freed: VRAM grows with every address reused with another description | growth over a session (VRAM) | confirmed (append-only, "kept for the run" 3203-3204, 3319-3320); rate not shown | 008-F1 |
| 4 | Fed-heap copies never merge across 92-byte draw records: one copy region per announcement | heapfeed.rs:344-383; staging.rs:113 | per announcement (at least one per drawpacket item, heap_events.rs:1208-1223), sent per submission | 92 B cut padded to 96 (staging.rs:113) so `prev.offset + prev.len != next.offset` (351): ~7,500+ regions a frame, matching the 12,000 copies of 32 MB; ~0.1-0.2 µs each to record (~1-1.5 ms) plus per-region copy-engine overhead the graphics queue waits behind at each of 9 submissions | frame time on the CPU; GPU time (copy queue) | confirmed | 017-F2 |
| 5 | One process-wide `FEED` mutex held for every announcement, with two clock reads and the copy into upload memory inside it | heapfeed.rs:637-711, 391-409 | per announcement (≥7,500 a frame), plus send per submission | ~0.15-0.3 µs held each × 7,500-10,000 ≈ 1.2-3 ms of serialised hold a frame on the title's job threads, before contention; the 2 `Instant::now` add ~0.2-0.4 ms of it | frame time on the CPU (serialised) | confirmed; hold time is measured at run time (`HELD_US`, 698) but not shown in code | 017-F1, 017-F4 |
| 6 | Every descriptor the title writes runs the host making path on its own thread: stripe mutex, record re-read, `freed_held`/registry locks, `note_buffer` mutexes, an unconditional remake of every placed view, keep/retire, a second null view | descriptor.rs:1145-1149, 1664-1686, 1703-1720, 1563-1583, 761-771, 586-593; descriptor/host.rs:1689-1983, 1320-1388, 1476-1489 | per view create (14,000 CBVs a frame, descriptor.rs:498; "tens of thousands" placed views a frame, stage.rs:2237-2238) and per copied slot | CBV write ~0.1-0.2 µs (note_buffer returns early, host.rs:1360-1367); placed view ~0.3-0.5 µs (shape hash, desc normalised twice, View clones, remake with `buffers`+`changed` mutexes): 14,000×0.15 + 20,000×0.35 ≈ 9 ms aggregate, ~1 ms per thread | frame time on the CPU | confirmed; what share of writes land in a shader-visible heap (`shader_slot`, descriptor.rs:170-180, makes nothing otherwise) is not shown | 006-F6, 006-F7, 006-F8, 006-F13, 007-F2, 007-F3, 007-F4, 007-F5, 007-F6, 009-F13 |
| 7 | A driver resource, a `Box` and a private-data COM call for every short-lived upload/read-back buffer | heaps.rs:335-400 | per placed buffer made (per `HostList::upload` copy, read-backs, indirect args) | "made and freed every frame by the hundred" (heaps.rs:5-6): 200-500 × ~3-10 µs (create + destroy) ≈ 0.6-5 ms a frame | frame time on the CPU | confirmed; per-frame count is a comment, not counted in code | 017-F12 |
| 8 | Freed view slots are given back one by one inside `Host::submit`, each with the `FREED` lock and a host-slot remake | slotfree.rs:216-272, 101-131, 179-210; texevents.rs:2410-2428; host.rs:10927-10930 | per submission (batch) and per title free | "up to some 2,800 a frame" (slotfree.rs:65-66) × ~0.1-0.6 µs (lock + BTreeMap remove + `make_from` null view + retire) ≈ 0.3-1.7 ms a frame on the submitting thread | frame time on the CPU (submit thread) | confirmed; share of slots that hold something is not shown | 051-F1, 051-F8, 051-F9 |
| 9 | Kind-0 records (samplers, views of resource objects) are read under the global `VIEWS` mutex with a View clone, and used sampler entries are re-mirrored at every bind before the "unchanged" check | descriptor.rs:1430-1441; descriptor/host.rs:1689-1711, 1817; draw.rs:5173-5238, 5347-5353, 3421, 5967 | per used sampler entry per stage bind; per owed kind-0 table entry | ~17,000 stage binds × 1-3 sampler entries × ~0.1-0.15 µs (stripe mutex + `VIEWS` mutex + ~110-byte clone) ≈ 2-7 ms aggregate, all threads on one mutex line | frame time on the CPU | confirmed; sampler entries per stage not shown | 006-F3, 007-F1, 013-F8 |
| 10 | Building a table's list takes or makes a view for every entry the layout names, read or not | draw.rs:5652-5732, 6257-6266 | per transient table fill's first bind; per persistent table after a write | 15,000 fills × (entries the stage does not read) × ~0.1-0.3 µs; at 5 unread entries a fill ≈ 7-20 ms aggregate | frame time on the CPU | confirmed (`make_held` at 6261-6262 does not look at `read`); entries per layout not shown | 014-F3 |
| 11 | One process-wide `MOVED` count makes every standing list re-walk all its entries | draw.rs:5750-5796, 5322-5323; descriptor/stage.rs:684-693 | per table per stage bind after any move anywhere | a move re-walks every standing list once (entries × `list_entry`), plus a linear `bytes.contains` per entry (5759) | frame time on the CPU | confirmed; moves per frame not shown | 014-F1, 014-F2 |
| 12 | List-wide counts (a title copy's refresh epoch, any texture's read→write) make every entry of every list owed again | draw.rs:1402-1419, 5797-5817; host.rs:12616-12623, 12112-12114 | per bind after any title copy (~56 per list) or texture write transition in the list | O(table entries) per bind instead of O(1) whenever a copy or a write transition happened since the last bind | frame time on the CPU | confirmed | 012-F6, 014-F7 |
| 13 | Root views without the engine's size: root CBVs taken as 64 KiB, root UAVs as the rest of the buffer, root SRV sizes used once per thread | draw.rs:1973-2001, 3608-3617, 3639-3710; rootsize.rs:180-196 | per root CBV/UAV per draw or dispatch | a root CBV off 256 bytes in title memory: 64 KiB CPU fill at submission instead of a few hundred bytes (100 a frame ≈ 6.5 MB, ~0.5-1 ms); GPU-owned: a 64 KiB card copy, 16 per 1 MiB list buffer; root UAV with stores: snapshot/compare of the whole rest of the buffer once per copy per submission | frame time on the CPU (submission) | confirmed mechanism; how many root views take these paths is not shown (CBVs in list upload blocks skip it, draw.rs:3564-3568) | 012-F1, 013-F3, 044-F1 |
| 14 | Per placed buffer view made at create: an `Arc<Framed>`, a 128-byte View clone, a shared `Arc<Shadow>` increment, the host copy looked up twice, a linear resource dedup | descriptor/stage.rs:1996-2051, 333-359 | per placed buffer view of the Typed/Unordered/Outside ways ("tens of thousands" a frame) | ~10,000-20,000 × (alloc + free ~100 ns + 2 contended RMWs ~100-200 ns + second `shadow::found` ~50-200 ns) ≈ 2.5-10 ms aggregate | frame time on the CPU | confirmed; share of views not taking the `Bytes` way is counted only in diagnostics | 009-F2, 009-F3, 009-F4 |
| 15 | Table constant views: an unconditional global counter RMW, a shared `Arc` clone, and off the fed path the `IN_AIR` read lock twice and the `NAMED` mutex | draw.rs:1561-1660 | per constant view entry resolved in a list build | ~14,000+ a frame × ~0.1-0.2 µs (counter + Arc clone/drop on the fed heap's one line) ≈ 1.5-3 ms aggregate | frame time on the CPU | confirmed, but smaller: the common fed path (1561-1570) takes no `IN_AIR`/`NAMED` lock | 012-F3 |
| 16 | Bind-path copy lookups: the 64-answer memo is wiped by any change anywhere, and every answer is an `Arc` clone (and often a COM AddRef) of a copy all threads share | draw.rs:607-685, 3168-3242; descriptor/host.rs:2815-2836, 2854, 3156 | several per draw (vertex, index, root views, constants) | tens of thousands of lookups × 2 RMWs on the fed heap's refcount line (~100-200 ns) ≈ 2-6 ms aggregate | frame time on the CPU | confirmed (632, 667, 637-641); `stage::changed` rate not shown | 012-F4, 013-F4, 008-F4 |
| 17 | Every root CBV is re-resolved and its refresh re-asked at every draw | draw.rs:3564-3572, 1973-2000; host.rs:12784-12798 | per root CBV per draw | ~7,500-15,000 × (memo find + `deferred` mutex + hash insert, ~0.1 µs) ≈ 1-1.5 ms aggregate | frame time on the CPU | confirmed | 012-F5 |
| 18 | Persistent tables' lists live per title list, are rebuilt in each list, and their vectors over 4 KiB are dropped each time; one slot write invalidates the whole table | draw.rs:853-860, 1032-1081, 5588-5597; tablefill.rs:257-279 | per list submission/reset, then per first bind of each persistent table per list | 213 lists × entries of each persistent table bound (e.g. 213 × 4,096 = 870,000 entry builds a frame if each binds one) | frame time on the CPU | confirmed; persistent table sizes not shown | 012-F7, 051-F13 |
| 19 | Entries read as a slot alone and half-float twins get new dynamic slots, new host views and a private copy of the whole list at every bind | draw.rs:5405-5471, 6289-6307, 6314-6330 | per bind of stages with `slot_views` or `half_views` | per such bind: per entry a `make_held` (~0.2-0.5 µs) + an O(table) copy, plus `Vec` allocations | frame time on the CPU | confirmed; number of such programs not shown | 014-F4, 014-F5, 014-F18 |
| 20 | UAV entries are never steady: re-resolved, refresh re-asked and a `GpuWrite` step pushed at every use | draw.rs:7468-7507, 7580-7610; host.rs:12821-12830; shadow.rs:2335-2341 | per UAV entry per bind | ~2,000 dispatches × a few UAVs × ~0.2-0.3 µs ≈ 1-2 ms aggregate; the duplicates cost two locks each at submission | frame time on the CPU | confirmed, but smaller: duplicate steps are dropped at submission (shadow.rs:2335-2341), no second snapshot | 014-F6 |
| 21 | Two atomic RMWs per record write on 64 stripe lines that readers on other threads load | descriptor.rs:1206-1240 | per layer record write | ~20,000-35,000 writes × ~70 ns (first RMW remote) ≈ 1.4-2.5 ms aggregate | frame time on the CPU | confirmed | 006-F5 |
| 22 | Resolving a placed texture view takes 3-4 global mutexes (6 in `make`), twice for a staged view | descriptor/host.rs:3573-3577, 3678-3711, 3797-3813; texevents.rs:126-129 | per placed texture view resolved without a staged use; per making | thousands of global lock round trips a frame (`TARGETS_AT`, `ADDRESSED`, `PLACED_TEXTURES`) | frame time on the CPU | confirmed; count not shown | 008-F2, 008-F3 |
| 23 | Each host-copy change scans every per-frame view of every open set, under the copy table's lock | descriptor/stage.rs:649-669, 341-346 | per host-copy change | ~20,000 live views × ~1-5 ns ≈ 20-100 µs per change; 10 changes a frame ≈ 0.2-1 ms | frame time on the CPU | confirmed; changes per frame not shown | 009-F1 |
| 24 | Placed records with no slot or table entry take a thread mutex and one of 64 shard mutexes at every list build | descriptor/stage.rs:1645-1702; draw.rs:6133-6134 | per such table entry per list build | ~0.1-0.2 µs each; at 10,000 a frame ≈ 1-2 ms aggregate | frame time on the CPU | confirmed; how many records take this way is counted only in diagnostics | 009-F5 |
| 25 | A COM AddRef on the arena buffer for every staging piece, released on the submit thread | staging.rs:181-190 | per piece (each fed-heap announcement, buffer-object uploads) | ~10,000 × 2 interlocked ops on one line between title threads and the submit thread ≈ 0.5-1 ms aggregate, part of it inside `FEED` | frame time on the CPU | confirmed | 051-F6 |
| 26 | The change log keeps 4,096 changes; past that the heap pass looks at all ~83,000 slots and fresh makings are retired | descriptor/stage.rs:146-148, 706-732; draw.rs:3872-3919 | on a heap pass after more than 4,096 changes | "to look at all 83,000 slots takes 0.1 s at best" (draw.rs:3873): a 100 ms hitch each time | stall or hitch | confirmed; how often 4,096 changes come between passes is not shown | 009-F8 |
| 27 | Record readers spin 2,048 times then sleep 1 ms while any write in their stripe is under way or just finished | descriptor.rs:1242-1291; read_tests.rs:50-82 | per record read meeting a write in its 1/64 stripe | ≥1 ms per sleep on a recording or submit thread (timer at 1 ms, runtime.rs:200-221); spins ~60-100 µs | stall or hitch | confirmed, but rarer: writers hold the count only across one 16-32 byte store (descriptor.rs:1169-1177, 1714-1716; slotfree.rs:182-188), so a sleep needs a writer preempted there | 006-F4, 009-F9 |
| 28 | A texture's host copy is created synchronously on the thread that first makes a view of it | resource.rs:1673-1702; descriptor/host.rs:3442, 3497, 3650 | first view of each texture (streaming) | tens of µs to ms per creation on a title or recording thread (texheap.rs:5-8 measured 0.31 ms each for committed ones) | stall or hitch | confirmed | 008-F8 |
| 29 | Sweep reads every entry of every page ever made, every 4 frames, on the submitting thread | descriptor/stage.rs:2148-2221 | every 4 frames | pages of 4,096 × ~48 B: 20 pages ≈ 4 MB read ≈ 0.3-0.5 ms per sweep; grows with the highest index used | stall or hitch (periodic) | confirmed; page count not shown | 009-F6 |
| 30 | Ended staged views and sets wait behind the oldest live list without bound | descriptor/stage.rs:474-508, 419-431, 537-569 | per ended view/set while a list stays live | unbounded growth of `ended`, staged slots never returned (262,144-slot region), views fall back to per-bind making | growth over a session | cannot tell: whether any title list stays live without submit/reset (warned once at 493-503) | 009-F7 |
| 31 | Constants copied on the card each bring a null-resource UAV barrier and two transitions into the draw stream | host.rs:12647-12699; draw.rs:1592-1634, 1990-1997 | per card-copied table/root constant view | each a pipeline drain mid-list (tens of µs of GPU idle); a few dozen a frame ≈ 0.5 ms GPU | GPU time | confirmed; count only in `CARD_CONSTANTS` | 012-F2 |
| 32 | Sending a tile unmapping puts the graphics queue behind all copy-queue work and every compute flight | sparse.rs:507-546; host.rs:10484-10492 | per submission carrying an unmapping (chunks idle 2 s) | loses copy/compute overlap for that submission: a GPU bubble of up to the copy queue's backlog | GPU time (periodic) | confirmed; unmapping rate not shown | 051-F4 |
| 33 | Mapping a streamed-geometry chunk makes the copy queue wait for all earlier graphics work | sparse.rs:544-549; host.rs:10499-10533 | per submission that maps geometry chunks | the submission's copies (and the lists behind them) start only after the graphics queue drains | GPU time (periodic) | confirmed; mapping rate not shown | 051-F5 |
| 34 | The same bytes announced twice before a send are taken and copied twice | heapfeed.rs:365-383; apps/larp/src/heap_events.rs:425-428 | per overlapping announcement | up to double the upload bytes of retired transient pages within the 32 MB a frame | frame time on the CPU; GPU time (copy) | cannot tell overlap volume; mechanism confirmed (`push_queued` looks only at the last entry) | 017-F3 |
| 35 | Announcements or uploads over 4 MiB, and arena exhaustion, create upload buffers on the announcing thread | heapfeed.rs:681-709; staging.rs:107-112, 226-239 | per >4 MiB piece; when no 16 MiB arena is reusable | a committed/placed upload resource (hundreds of µs to ms) plus a multi-MB WC memcpy on a title or update thread | stall or hitch | confirmed; count not shown | 017-F5, 051-F7 |
| 36 | A 128 MiB heap is created on whatever thread found no room; one spare a kind, released at once | heaps.rs:141-222, 252-257 | on a take with no room | a ms-scale `CreateHeap` on a recording/submit thread; repeated when use swings by a heap | stall or hitch | confirmed | 017-F13 |
| 37 | Views placed in another format over a host-written texture are served by a texture→buffer→texture copy per list, under a global mutex | texture.rs:72-246 | per list's first read of the view and after each write of the source | 2 × the texture's bytes per copy (a 4K RGBA16F: ~132 MB moved, ~0.1-0.2 ms GPU) plus barriers; a whole-texture buffer per view | GPU time | confirmed; count only in `formatviews` line | 054-F1, 054-F2 |
| 38 | Title-memory view index: a `BTreeSet` allocation per 64 KiB block per mapped view, all under the `VIEWS` mutex in-place readers take | titleviews.rs:25-47, 106-162 | per view mapped/unmapped; `shown` per in-place read | ~0.1-0.3 µs per block; a frame reset (~28,000 views × ~20 blocks) ≈ 560,000 inserts, a 100+ ms hitch holding the lock the submit path reads under; 20-80 MB held | stall or hitch; memory | confirmed; Windows mapping rate during play not shown (2,400 a frame is a Wine figure) | 054-F6, 054-F7, 054-F8 |
| 39 | Texture heaps grow past the budget and go back only when empty: card memory ratchets to its peak | texheap.rs:18-24, 123-154, 165-170 | per placed texture; accumulates | card memory stays at the session's peak plus fragmentation; heaps past the target push toward OS demotion | growth over a session (VRAM) | confirmed (doc 165-170); fragmentation reached not shown | 054-F9 |

## Details
### 1. Heap buffer-view pass refreshes every picked, unwatched host copy whole every frame
- What the code does: once a frame, under the global `HEAP_PICKS` mutex, the pass collects one span per host copy that any buffer view of the view heap covers, then asks each span's refresh; a copy that is not write-watched is copied whole: `shadow.refresh(list, *from, to - from, Ask::sized(Who::HeapViews, to - from));` (draw.rs:4080), with the comment "Memory that is not write-watched is copied whole by every refresh ... The pass costs some 30 ms a frame this way." (4056-4062).
- Why it costs: nothing says which of the heap's buffers a computed index picks (3815-3821), so every unwatched buffer behind any heap view is copied from title memory each frame whether a shader reads it or not.
- Checked: draw.rs:3826-4101 (gates at 3856 `first_use(ONCE)` and 3864-3868 once a frame; `EVERY = 1` at 4072); shadow.rs:1848-1859 (`refresh` defers to `list.defer_refresh`, "Brings `len` bytes at `address` up to date when `list` is submitted"), so the copying lands at that list's submission, not in the pass itself.
- How sure: the 30 ms is the code's own measured figure, in the shipped path with no switch. It depends on how many host copies are unwatched (`Shadow::unwatched`, shadow.rs:1797-1801).
- Fix direction: write-watch those buffers (or track title writes into them) so only changed pages are copied; refresh only spans whose memory changed since the last frame.

### 2. Placed-view shape table only grows; at its cap placed views fall into locked ownerless entries
- What the code does: every distinct (unordered, resource description, view description without address) gets a permanent number: `let page = SHAPE_PAGES[at / SHAPE_PAGE].get_or_init(|| (0..SHAPE_PAGE).map(|_| std::sync::OnceLock::new()).collect());` (descriptor.rs:834). At `SHAPES` (1 << 22) `Views::shape` returns `None` (830-832) and `words_for` falls to `VIEWS.lock().unwrap_or_else(|e| e.into_inner()).entry(view)` (935), where views without a resource are kept up to `.unwrap_or(1 << 20)` (817).
- Why it costs: memory grows with play time (pages of ~120 B shapes plus a 32 MiB `SHAPE_INDEX` touched a 4 KiB page per new shape); after the cap every placed view create takes the process-wide `VIEWS` mutex and 3-4 BTree walks on ~128-byte keys (850-852, 883, 899), and up to 1M entries (~300 MB) stay. The comment at 802-807 measured this state before the padding fix: "Kept for the run they took 16.7 GB after 70 minutes and the frame time doubled, which is the slowdown and the stuttering sound after long play."
- Checked: descriptor.rs:554-671 (shape pages, index, thread cache), 718-771 (`normalize_placed_desc`, `shape_of`), 801-936; resource.rs:3245-3250 (`placed_desc_key` zeroes only words 1 and 13: buffer width stays in the key).
- How sure: the mechanism is certain; whether the cap is still reached after normalisation is not: the comment at 577-578 says shapes are "hundreds of thousands in a session". The diagnostics `shapes_line`/`views_kept` would settle it.
- Fix direction: take buffer width and element range out of the shape (carry them in the record as the address is), or give shapes a refcount/epoch so they can be freed; replace the ownerless BTreeMap with a hash keyed by a view hash and a much smaller cap.

### 3. Resources made for placed texture views, and their host copies, are kept for the run
- What the code does: `let texture = crate::resource::texture_at(address, resource)?;` (descriptor/host.rs:3710) makes, per new (address, description), a resource whose host copy is a VRAM texture; `PLACED_TEXTURES` is "append-only for the life of the process" (resource.rs:3319-3320, 3355-3356) and its doc says "The resource is kept for the run ... and so is its host texture once made" (3203-3204).
- Why it costs: every address the title reuses with another description adds a resource and a host texture that nothing frees; VRAM and the 15-word-key BTreeMap every lookup walks both grow.
- Checked: resource.rs:3199-3206, 3349-3420 (insert, no removal anywhere; grep finds only reads, len and inserts); descriptor/host.rs:3678-3711 (reached for placed texture views where an object lies and no cast applies).
- How sure: growth is certain; its rate depends on how the title reuses object memory with other descriptions, not shown. `resource.rs:2211` reports the map's length.
- Fix direction: free these resources (or at least their host copies) when the object at the address is released or the address is reused with another shape; bound with LRU.

### 4. Fed-heap copies never merge across 92-byte draw records
- What the code does: a queued copy merges with the previous one only if `prev.offset.checked_add(prev.len) == Some(next.offset)` (heapfeed.rs:351); staging cuts are padded, `let piece = len.max(1).next_multiple_of(16);` (staging.rs:113), so a 92-byte record leaves 4 bytes and the next one never continues it.
- Why it costs: each draw record announced by `drawpacket_built` (apps/larp/src/heap_events.rs:1208-1223, `t.draw_record` is 92 bytes per 1206) becomes its own `CopyBufferRegion` on the copy queue, which each submission waits for; this fits the measured 12,000 copies averaging 2.7 KB.
- Checked: heapfeed.rs:344-409; staging.rs:107-127, 175-190; heap_events.rs:1205-1226.
- How sure: certain for consecutive 92-byte announcements; interleaving between threads breaks runs further. The `lie()` statistic (heapfeed.rs:1705-1734, with `LARP_CARD_TIMES`) would measure adjacency.
- Fix direction: cut at the real length (align only a run's start), or sort queued copies by destination at send and merge touching spans.

### 5. One `FEED` mutex held for every announcement
- What the code does: `let mut feed = feed();` then `let held = std::time::Instant::now();` (heapfeed.rs:654-655), the staging cut, the memcpy into write-combined upload memory (`take(from, data, to - from)`, 406) and the queue push all under the lock; `count(HELD_US, held.elapsed().as_micros() as u64);` (698) reads the clock again.
- Why it costs: every job thread building drawpackets, setting materials or kicking transient pages serialises on one lock, and the submit thread's `send` takes it too.
- Checked: heapfeed.rs:637-711, 391-409; heap_events.rs:1208-1223 (one announcement per drawpacket item at least); heapfeed.rs:123-125 (`on()` is true whenever the hooks are in: the shipped path).
- How sure: mechanism certain; the hold time per announcement is measured at run time (`HELD_US`) but not in the code.
- Fix direction: per-thread staging and per-thread queues merged at submission; move the clock reads behind a diagnostics switch.

### 6. Every descriptor the title writes runs the host making path on its own thread
- What the code does: `fn record(handle: u64, view: View) { if write_record(handle, view) { mirror(handle, host::By::Write); } }` (descriptor.rs:1145-1149); for placed views `host.remake(index, handle, host::By::Write);` (1682) after a comment that the remake is made on every create on purpose (1672-1678); `copy_simple` calls `mirror(dst + i * step, host::By::Write);` per slot (1718-1720). `make_from` then takes `let _made_guard = stripe.lock()` (host.rs:1691), re-reads the record, calls `freed_held` (the global `FREED` map while any freed slot is held, texevents.rs:2471-2489), `not_held`/`not_shown` (registry lock), `note_buffer` (for buffer views `self.buffers.lock()` and `self.changed.lock()`, host.rs:1369-1386), writes a null view when the slot was made before (1947-1958) and `keep` retires the old resource unconditionally (1476-1489) where `keep_shown` (1496-1504) avoids it.
- Why it costs: these run on the title's threads at its own create/copy calls, tens of thousands of times a frame. For placed views the create path also normalises the description twice, keys it twice, hashes 29 words (`shape_hash`, 586-593) and clones the View twice (1608, 1668).
- Checked: descriptor.rs:1145-1178, 1540-1726; descriptor/host.rs:1300-1388, 1476-1512, 1617-1983; perf_flags.rs:38-42 (`opt_view_mirror` on by default, so CBV writes return early in `note_buffer` and skip the null); stage.rs:2237-2238 ("tens of thousands of these views a frame").
- How sure: per-write cost and counts are estimates from code comments. A write into a heap that is not shader-visible makes nothing (`shader_slot`, descriptor.rs:170-180), and how many of the title's writes land in one is not shown. For buffer views the remake makes no descriptor (`later`, host.rs:1900-1915): 006-F7's "~470 a frame" rate and its descriptor-creation cost are both off (see Rejected).
- Fix direction: for buffer views mark the slot dirty with an atomic bit and skip the making at write; remake placed views only when the backing resource changed; compare before `keep` retires; resolve `copy_simple`'s heap once per run and copy host descriptors from the source slot.

### 7. A driver resource and a private-data call for every short-lived buffer
- What the code does: `let placed = unsafe { device.CreatePlacedResource(&heap, at, &desc, state, None, &mut made) };` (heaps.rs:361), then a `Box<Piece>` (375-383) and `if unsafe { buffer.SetPrivateDataInterface(&KEY, &unknown) }.is_err()` (389), on every buffer taken.
- Why it costs: placing saves the memory allocation but not the runtime/driver object creation, the private data store and the destruction (which takes `POOLS` again via `put_back`).
- Checked: heaps.rs:1-30 (module doc: "made and freed every frame by the hundred"), 141-223, 335-400; callers per report (host.rs:12932 "shortcut: one buffer per copy").
- How sure: count is the module comment's; per-call cost is an estimate.
- Fix direction: sub-allocate uploads and read-backs from a few long-lived mapped buffers with fence-based reuse, as `crate::staging` already does.

### 8. Freed view slots are given back one by one inside `Host::submit`
- Code: `for slot in ready { crate::texevents::slot_returning(slot); crate::descriptor::view_slot_returning(slot); push(slot); }` (slotfree.rs:265-271); `slot_returning` does `freed().remove(&handle)` and `crate::descriptor::mirror_now(handle)` (texevents.rs:2414, 2426); `send` is called at host.rs:10929, between `make_waiting` and `advance_started` in the submission.
- Cost: per slot a global lock and BTreeMap removal, a full `make_from` (stripe lock, record read, null view, registry lock, retire) on the submitting thread; title frees also take `QUEUE` per free (slotfree.rs:194) and may run the batch on the title's thread; `take_ready` builds a fresh `Vec` (101-131).
- Checked: slotfree.rs:175-272; texevents.rs:2404-2428; host.rs:10921-10930. Sure of the mechanism; the 2,800 a frame is the module's own figure for a driven run.
- Fix: take `FREED` once per batch, and finish the batch after the submission's critical section.

### 9. Kind-0 records read under the global `VIEWS` mutex; sampler entries re-mirrored at every bind
- Code: `let views = VIEWS.lock().unwrap_or_else(|e| e.into_inner());` ... `(*current == generation).then(|| view.clone())` (descriptor.rs:1433-1435); `make_from` calls `view_at` at host.rs:1711 before the `prev_made == key` early path at 1817; `table_entry` calls `host.mirror(index, handle, true)` (draw.rs:5186) for every used sampler entry from `sampler_tables` (5230-5236) and `stage_lists` (5347-5353).
- Cost: two lock round trips and a View copy per used sampler entry per stage bind, with every recording thread on the same `VIEWS` line; also at draw.rs:5967 for owed kind-0 entries.
- Checked: the lines above. Sure; samplers per stage not shown.
- Fix: keep per host slot the key it was made from and compare before reading the view; make the table lock-free to read (paged, generation per entry), as shapes are.

### 10. Table list builds make views for entries the stage does not read
- Code: `for i in 0..built.entries.len() {` ... `self.list_entry(ListEntry { ..., read: reads.has(k), kept, })?` (draw.rs:5652-5722); in `list_entry` a non-staged view takes `let index = self.single(heap_key, host)?; if let Some(resource) = host.make_held(index, &view)` regardless of `read` (6258-6266); staged views go through `stage::take` (6134).
- Cost: per fill, work and dynamic slots in proportion to the layout, not to what the stage reads.
- Checked: draw.rs:5582-5749, 6097-6280. Sure; layout sizes not shown (`tablefill::N::Entries` counts them).
- Fix: fill only the entries the stage reads and leave the rest as the null slot until a bind reads them.

### 11. One global `MOVED` count makes every standing list re-walk its entries
- Code: `if built.counts.moved != now.moved {` then `for e in &mut built.entries {` ... `if built.bytes.contains(&(k as TableSlot)) {` ... `self.list_entry(...)` (draw.rs:5750-5777); `MOVED.fetch_add(1, Release)` from `moved_now` (stage.rs:686-688) at changes, sweeps and makings that met a change.
- Cost: any move anywhere invalidates every list on every thread; the `contains` makes the re-walk O(entries × bytes entries).
- Checked: draw.rs:5322-5333, 5750-5796; stage.rs:602-693, 2165-2170. Sure; moves per frame not shown.
- Fix: per-entry or per-heap generations; a bitset for bytes entries.

### 12. List-wide counts make every entry owed again
- Code: `fn refreshes_now` clears `self.read`/`self.write` on any epoch change (draw.rs:1402-1410); `defer_copy` does `deferred.refreshed.clear(); self.refresh_epoch.fetch_add(1, ...)` for every title copy (host.rs:12620-12622); `uses` bumps `texture_writes` on any read→write transition (12112-12114), and `stand` re-owes every `Lasts::Counts` entry (draw.rs:5797-5815).
- Cost: with ~56 title copies a list and write transitions between compute passes, binds fall back to per-entry work most of the time.
- Checked: the lines above. Sure.
- Fix: invalidate only entries whose ranges the copy's destination meets, and track texture readiness per texture.

### 13. Root views without the engine's size
- Code: `let len = shadow.left(address).min(1 << 16);` (draw.rs:1980; `size` only labels the `Ask`, 1983); `Some(&Root::View(address, _)) => Some(address),` and `let len = s.left(a);` for root UAVs (3609, 3651); rootsize gives a size only to the next SRV bind of that address on that thread and never to a UAV: `let size = if uav || address == 0 { None }` ... `entry.set((0, 0, 0));` (rootsize.rs:184-191).
- Cost: a root CBV whose host address is not on 256 bytes gets a 64 KiB CPU fill (`list.defer_fill(to, address as *const u8, len as usize, ...)`, 1999) or a 64 KiB card copy (1992, 16 per list's 1 MiB buffer, host.rs:12653-12670); a writing root UAV declares the whole rest of its buffer, snapshotted per copy per submission (shadow.rs:2305-2312); sizeless SRV binds refresh the rest of the buffer.
- Checked: draw.rs:1966-2048, 3541-3572, 3631-3710; rootsize.rs:1-55, 180-202; host.rs:12647-12699. Root CBVs in a list-handed-out block on 256 bytes skip this (3564-3568). How many take each path is not shown (`CARD_CONSTANTS[6]`, `regions::refused`).
- Fix: pass `size` when non-zero to the refresh, fill and card copy (as `refresh_root_srv` does), keep root SRV/UAV sizes per list while the address stays bound.

### 14. Per placed buffer view made at create: allocations, shared refcounts, two copy lookups
- Code: `let Some((resource, shift)) = super::host::make(view, cpu(heap, slot))` then `let resolved = super::host::buffer_copy_by(view)` (stage.rs:2011, 2027); `let framed = Arc::new(framed);` ... `inner.framed.push(framed.clone());` (347, 357); `.map(|((copy, at, len), _)| (copy.shared(), at, len))` (2029); `!inner.resources.iter().any(|r| r.as_raw() == resource.as_raw())` (353).
- Cost: per view a heap allocation and free, a 128-byte View clone, increments of an `Arc<Shadow>` every thread shares, a second `shadow::found`, and set vectors regrown from empty every frame.
- Checked: stage.rs:1864-1922, 1996-2051, 330-359. Sure; the split of views by `Way` is counted only in diagnostics.
- Fix: return the copy from `host::make`; store `Framed` in a per-set slab; hold the copy once per set.

### 15. Table constant views: global counter, shared refcounts, and locks off the fed path
- Code: `crate::host::CONSTANTS_IN_PLACE.fetch_add(1, Ordering::Relaxed);` (draw.rs:1567) and `CARD_CONSTANTS[...]` RMWs (1597-1615) in every build; `crate::host::flights_write(...)` (1637) takes the `IN_AIR` read lock; `let mut named = NAMED.lock()` (1624) on every card copy.
- Cost: shared cache lines written by all recording threads per constant view.
- Checked: draw.rs:1553-1660. Verdict "smaller": the fed path returns at 1570 before `flights_write` and `NAMED`.
- Fix: per-thread counts summed at report time; check the name count before locking.

### 16. Bind-path lookups: memo wiped by any change; every answer an `Arc` clone
- Code: `if seq != self.seq || frame != self.frame { self.clear(); ...}` (draw.rs:637-641); `return Some(fed.clone());` (632) and `return Some(shadow.clone());` (667); the vertex/index key includes `crate::descriptor::stage::seq()` (3168-3242); descriptor/host.rs:2815-2836 returns `shadow.buffer.clone()` per view made.
- Cost: any host-copy change on any thread empties every list's memo; each answer is two RMWs on a refcount line all threads share (the fed heap's one `Arc`).
- Checked: draw.rs:596-686; stage.rs:588-600, 695-700. Sure; `stage::changed` rate not shown.
- Fix: invalidate by range (the change log has start/end); return borrows of copies that live for the run.

### 17. Every root CBV re-resolved and its refresh re-asked at every draw
- Code: `let Some(gpu) = block.or_else(|| root_view(list, &mut self.memo, address, size))` (draw.rs:3568) for every root CBV of every stage; `root_view` does `memo.find` and `shadow.refresh` (1979-1986), which locks `deferred` and inserts into a hash set (host.rs:12791-12797).
- Checked: draw.rs:3541-3572, 1973-2001. Only `Sent::set` skips the D3D call when unchanged. Sure.
- Fix: remember per root parameter the (address, refresh key, GPU address) last resolved, as the vertex/index path does.

### 18. Persistent tables' lists rebuilt per list, one write invalidates the whole table
- Code: `for (_, mut b) in self.persistent.drain() { b.reuse(); self.built_pool.put(b); }` (draw.rs:856-859) at every `tables_done`; `reuse_built_vec` drops any vector over `BUILT_KEEP_BYTES` (4 KiB, 1033-1043); `stand` rebuilds when `built.writes != tablefill::writes(i)` (5588-5597), and `written` bumps one count per table (tablefill.rs:257-279).
- Checked: the lines above. Sure; persistent table sizes not shown (`tablefill` report line).
- Fix: share persistent tables' lists across lists keyed by table and write count; keep vector capacity; track writes per entry range.

### 19. Slot-viewed entries and half twins remade each bind
- Code: `let viewed: Vec<(u32, ResourceType)> = built ... .collect();` (draw.rs:5418-5426), `words.extend_from_slice(&built.words);` (5440), `let word = self.view_entry(...)` (5466) which does `self.single(...)`, `host.make_held(index, &view)` and `readable` (6300-6304); `half_twins(...)` and `twin_entry` (5411, 5457) and a linear `find` over entries per twin (5446-5449).
- Checked: draw.rs:5399-5472, 6289-6307. Sure; programs with `slot_views`/`half_views` not counted in release.
- Fix: compute these once when the list is built and keep them in `Built`.

### 20. UAV entries never steady
- Code: `defer_gpu_write` pushes `Step::GpuWrite(shadow.clone(), address, len)` with no dedup (host.rs:12827-12829); `readable` returns `None` for declared UAV buffers (draw.rs:7468-7507).
- Verdict smaller: at submission `if pending.contains(&range) { ... return; }` (shadow.rs:2338-2341) drops repeats after two locks each, so no second snapshot. The per-bind re-resolution on recording threads remains.
- Fix: declare a range's GPU write once per list, as `defer_refresh` dedups with `refreshed`.

### 21. Two atomic RMWs per record write on shared stripe lines
- Code: `stripe.fetch_add(1, Ordering::Relaxed);` (descriptor.rs:1236) and `self.0.fetch_add(STRIPE_DONE - 1, ...)` (1225), 64 stripes of 128 bytes by `(handle >> 5) % STRIPES` (1208-1217).
- Checked: descriptor.rs:1168-1240. Sure; the share of remote lines is not shown.
- Fix: a per-slot version word in the record's layer-owned bytes.

### 22. Placed texture resolution takes 3-6 global mutexes
- Code: `if resource[0] == BUFFER || crate::texevents::takes(view)` (host.rs:3686) → `object_at`; `match crate::resource::cast_at(address, resource, format)` (3693); `crate::resource::texture_at(address, resource)?` (3710) → `PLACED_TEXTURES.lock()` (resource.rs:3395); `make` calls `takes` again at 3574; the per-thread cache is opt-in (`LARP_TEXTURE_AT_CACHE`, resource.rs:3352).
- Checked: the lines above; texevents.rs:126-129. Sure; count not shown.
- Fix: one lookup of what lies at the address, passed down; keep the resolved texture in the staged view.

### 23. Each host-copy change scans every per-frame view of every open set
- Code: `for f in inner.framed.iter().filter(|f| f.range.0 < end && start < f.range.1) {` (stage.rs:663) after copying `OPEN_SETS` into a `Vec` (658-659); the bounds `FRAMED_FROM`/`FRAMED_TO` only widen (341-346), so the early exit at 653 rarely applies; `changed` is "Called with the copies' table locked" (586-587).
- Checked: stage.rs:580-670. Sure; changes per frame not shown.
- Fix: index framed views by address or keep a range envelope per set; call after the table lock is released.

### 24. Records without a slot take two mutexes per list-build entry
- Code: `let framed = with_mine(|m| { m.begin(); ...` and `let mut shared = shard(key).lock()` (stage.rs:1647-1686), reached from `stage::take` in `list_entry` (draw.rs:6134) when `quick` has no answer.
- Checked: stage.rs:1641-1702. Sure; count only in diagnostics.
- Fix: give these records a `PLACED_TABLE` entry so `quick` answers them lock-free.

### 25. A COM AddRef per staging piece
- Code: `Piece { buffer: a.buffer.clone(), offset: at, ... arena: Some(i) }` (staging.rs:189).
- Checked: staging.rs:179-190; called under `FEED` from heapfeed.rs:393. Sure.
- Fix: name the arena by index (already carried) and borrow its buffer at copy time.

### 26. Change log of 4,096; an overflow means a full heap pass
- Code: `const LOG: usize = 4096;` (stage.rs:146-148); `if log.front().is_none_or(|c| c.0 > after + 1) { return None; }` (711-713); the heap pass then does `slots.extend(host.buffer_slots());` (draw.rs:3914-3918), and its comment: "to look at all 83,000 slots takes 0.1 s at best" (3873). `met_since` returns true too (731), so a view just made is retired.
- Checked: stage.rs:580-601, 702-732; draw.rs:3872-3919. Sure of the effect; how often 4,096 changes accumulate between passes is not shown.
- Fix: size the log to the change rate, or keep a coarse address bitmap as a second level.

### 27. Record readers sleep 1 ms after 2,048 spins
- Code: `const READ_SPINS: u32 = 2048;` and `sleep(std::time::Duration::from_millis(1));` (descriptor.rs:1249, 1288); the retry fires when `stripe.load(Ordering::Relaxed) != before`, i.e. also when any other write in the 1/64 stripe completed.
- Verdict rarer: every writer's guard covers one store (descriptor.rs:1169-1177; copy_simple 1714-1716; slotfree.rs:182-188), so 2,048 consecutive failures need a preempted writer. 009-F9's "up to 15.6 ms" is wrong for this process: `timeBeginPeriod(1)` with throttling opted out (runtime.rs:200-221).
- Fix: per-slot sequence words; wait on the address instead of sleeping.

### 28. Host copy created on the first view's thread
- Code: `let Some((texture, casts)) = host_texture(&r.desc, layout, clear, Some(&r.host.casts), at) else {` under `r.host.made.lock()` (resource.rs:1679-1699), reached from `host_copy`/`host_resource` at descriptor/host.rs:3442, 3497 and `make` on title and recording threads.
- Checked: resource.rs:1671-1705. Sure; creations during play not counted.
- Fix: create host copies ahead on a worker, null view until ready.

### 29. Sweep reads every page every 4 frames
- Code: `for (p, page) in table.0.iter().enumerate() {` / `for (n, e) in page.iter().enumerate() {` (stage.rs:2157-2159), then every `SHARED` shard locked and iterated (2191-2212), on the submitting thread before a submission.
- Checked: stage.rs:2144-2221. Pages are never freed. Page count not shown.
- Fix: keep a list of entries with `used != 0`; spread over frames.

### 30. Ended views wait behind the oldest live list
- Code: `while self.ended.front().is_some_and(|(stamp, _)| *stamp < oldest) {` (stage.rs:425) with a once-only warning past `WAITING_MOST` (493-503).
- Verdict: cannot tell; depends on a title list made live (first table bind) and never submitted, reset or dropped (`Live::end`, 556-569). If it happens, growth is unbounded and the 262,144 staged slots run out.
- Fix: end liveness at a frame boundary; report every occurrence.

### 31. Card-copied constants bring a global UAV barrier and two transitions
- Code: `self.list.ResourceBarrier(&[transition(buffer, constants, D3D12_RESOURCE_STATE_COPY_DEST)]);` then a `D3D12_RESOURCE_BARRIER_TYPE_UAV` with no resource, `CopyBufferRegion`, and the transition back (host.rs:12681-12690), per call.
- Checked: host.rs:12638-12699; draw.rs:1592-1634, 1990-1997. Sure; count only in `CARD_CONSTANTS`.
- Fix: batch a list's card copies into its prelude with one barrier set.

### 32. Tile unmapping puts the graphics queue behind all copies and compute flights
- Code: `if unmaps { self.behind_copies(crate::queues::GRAPHICS); self.graphics_send(crate::queues::SEND_TILES, |_| false); }` (host.rs:10485-10488), called from `sparse::send` when chunks have been idle 2 s (sparse.rs:507-546).
- Checked: the lines above. Sure; unmapping rate not shown.
- Fix: batch unmappings (at most once a frame) and fence only against flights that can touch the buffer.

### 33. Geometry tile mapping makes the copy queue wait for earlier graphics work
- Code: `if geometry { host.geometry_tiles_sent(); }` (sparse.rs:547-549) signals the tiles fence behind all earlier graphics work (host.rs:10499-10506); `copies_behind_tiles` makes the copy queue `Wait` for it (10517-10533).
- Checked: the lines above. Sure; mapping rate not shown.
- Fix: map on the copy queue or a queue with no earlier work.

### 34. Same bytes announced twice are copied twice
- Code: `self.queued.push(Queued { buffer, offset, arena, at, len, pieces: 1 });` (heapfeed.rs:379) with only the last entry looked at (366-377).
- Verdict: mechanism confirmed; overlap volume not shown (heap_events.rs:425-428 says retired pages are sent whole and again at release).
- Fix: index queued copies by destination per send and drop covered spans.

### 35. Large announcements and uploads create upload buffers on the announcing thread
- Code: `if len > ARENA_PIECE_MOST { return Err(want(true)); }` (staging.rs:110-112), then `match want.make() {` (heapfeed.rs:702) on the announcing thread; the same for buffer-object uploads (shadow.rs:3921-3945 per 051-F7).
- Checked: staging.rs:103-127; heapfeed.rs:697-710. Sure; count not shown.
- Fix: a reused pool of large upload buffers; split large announcements across arenas.

### 36. 128 MiB heap created on the asking thread
- Code: `let made = unsafe { device.CreateHeap(&desc, &mut heap) };` (heaps.rs:187) after `take` finds no free piece (141-168).
- Checked: heaps.rs:135-223. Sure; frequency not shown.
- Fix: grow ahead on a background thread; release with hysteresis.

### 37. Alias views copied texture→buffer→texture per list
- Code: the copy runs at `list.first_use(placed)` or after a write of the source (texture.rs:158-168), through a whole-texture buffer made per view under `THROUGH` (72-157).
- Checked: texture.rs:120-178. Sure; count only in the `formatviews` line.
- Fix: one copy per source per submission, or alias the source's memory with a placed resource in a castable format.

### 38. Title-memory view index under one mutex
- Code: `self.by_bytes.entry(key).or_default().insert(address);` per 64 KiB block (titleviews.rs:35-39) under `VIEWS` (106-108), which `shown` also takes for every in-place read (148-162).
- Checked: titleviews.rs:25-162. Sure; the 2,400 changes a frame is a Wine measurement (vmcalls.rs:5-11), the Windows rate is not shown.
- Fix: index only aliased blocks; let readers avoid the writer's lock.

### 39. Texture heaps ratchet to the peak
- Code: `let grow = crate::cardmem::may_grow(BLOCK);` (texheap.rs:123); the doc: "the heap itself goes back to the system only when it is empty, so letting textures go lowers the second figure and, as a rule, not the card's memory in use" (165-170); past the target a heap is made all the same (18-24, `PAST_TARGET` 151).
- Checked: texheap.rs:1-30, 115-170. Sure of the policy; fragmentation reached in play not shown.
- Fix: defragment pools when over the target, or release sparsely used heaps by moving their textures.

## Only with a switch or in diagnostics builds
| title | where | which switch or build | cost when on | ids |
|---|---|---|---|---|
| NIS sharpening copies the whole upscaled picture, switches heap/root signature/pipeline mid-list, and compiles its shader and makes its texture on the recording thread | sharpen.rs:439-464, 296-378 | layer sharpening strength above 0 (default 0: `static ASKED: AtomicU32 = AtomicU32::new(0);` sharpen.rs:62, "Off by default", 11-12) with DLSS | ~133 MB of traffic (~0.15 ms GPU) a frame at 4K RGBA16F, a second 4K texture resident; a one-frame hitch at first use or resize | 050-F1, 050-F2, 050-F3 |
| Streamline frame generation: a refused switch retried at every present with logs and module walks; module walks per switch; an env read per present | slfg.rs:926-1018, 930-984, 944-949 | `LARP_FG_BACKEND=streamline` (or `larp run` picking it) with frame generation on; the walks also need `LARP_MFG_UNLOCKER` | up to 3 `slDLSSGSetOptions`, a few-hundred-module walk and 2-4 log lines per present while refused | 050-F4, 050-F5, 050-F6 |
| Every watch-lock take and wait note reads the clock | stall.rs:109-129, 254-288 | `LARP_STALL_S=0` (default 20 starts the watcher that keeps `COARSE`, 242-252, 255-262) | ~34,600 QPC reads a frame, ~0.7-1 ms aggregate | 051-F3 |
| Opt-in per-list copy memo writes a shared count per lookup and is cleared by any staged change | descriptor/host.rs:2636-2747, 2823-2836 | `LARP_COPY_MEMO=1` | an `Arc` clone/upgrade per lookup; low hit rate | 008-F5 |
| `lie()` sorts all queued copies per send | heapfeed.rs:1705-1734 | `LARP_CARD_TIMES` | O(n log n) over thousands of copies per submission | 017-F7 |
| HUD layout check per single-target draw (resource lock, `GetDesc`, shader-hash string compares) | draw.rs:6591-6640 | minimap edge placement or scale ≠ 1 (`hud_layout::active`, hud_layout.rs:50-54; defaults off) | a few hundred ns per draw, ~1-2 ms a frame | 014-F12 |
| Views table walked under `VIEWS` for the memory line | descriptor.rs:946-974 | diagnostics | ms holding the lock every view create needs | 006-F14 |
| Unbounded set of distinct null buffer views under a global mutex | descriptor/host.rs:2489-2509 | diagnostics | growth, a lock per null making | 007-F10, 008-F11 |
| Staged texture re-resolved at every use to check it | descriptor/host.rs:3828-3856 | diagnostics | doubles rank 22's locks per use | 008-F11 |
| Every memo hit resolved a second time | draw.rs:615-631, 651-665 | diagnostics | doubles bind-path lookups | 012-F14 |
| Global mutex per quad-mask set | draw.rs:205-217 | diagnostics | a lock per `set_quad_mask` | 012-F15 |
| Full draw description formatted per draw | draw.rs:6400-6461 | diagnostics (with DEBUG) | several allocations per draw | 014-F15 |
| Every carried entry recomputed with a full `list_entry` | draw.rs:5673-5684, 5870-5919 | diagnostics | doubles build work, consumes dynamic slots | 014-F16 |
| Whole-heap compare at every flip under `FEED` | heapfeed.rs:787-860 | diagnostics + `LARP_HEAP_CHECK=1` | a full-heap memcmp a frame with announcers blocked | 017-F8 |
| Read tracking per bind and per submission | heapfeed.rs:1098-1131, 1359-1384, 1434-1535 | diagnostics + `LARP_HEAP_CHECK=1` | hash per ask, compares under `FEED` | 017-F9 |
| Root size map and tallies under two global mutexes; map never cleared | rootsize.rs:161-162, 170-171, 206-209, 229-230, 258-259 | diagnostics | thousands of locks a frame; slow growth | 044-F2, 044-F3 |
| Every host descriptor write recorded under one mutex; destruction scans all shown slots | shows.rs:146-217 | diagnostics (`wrote` is empty in release, shows.rs:26-32) | milliseconds a frame | 050-F7, 050-F8 |
| Sun-tan statistics map never pruned | skinstat.rs:36-125 | diagnostics | small growth | 050-F9 |
| Material-table census per draw; waiting-set mirror per free | tableslots.rs:122-160; slotfree.rs:158-168, 190-191, 255-260, 281-302 | diagnostics | locks and formatting per bind/free | 051-F15, 051-F16 |
| texlevels binds and stamps under global mutexes | texlevels.rs:97-113, 214-251 | diagnostics (module gated) | a lock per texture table bind | 054-F12 |
| vmcalls timing per call | vmcalls.rs:194-220, 300-314 | diagnostics | two QPC + shared RMWs per call | 054-F13 |
| `mapped_bytes` probes per 64 KiB block | texture.rs:497-553 | diagnostics | a syscall/locked read per missing block | 054-F14 |

## Rejected or downgraded
| slice finding id | what it claimed | why it is wrong or smaller, with the lines that show it |
|---|---|---|
| 012-F1 (high → medium, rank 13) | 64 KiB root CBVs: up to 9.8 MB/frame of memcpy | Mechanism confirmed (draw.rs:1980, 1998-1999), but no count is shown for root CBVs off 256 bytes or GPU-owned; CBVs inside list upload blocks on 256 bytes bypass `root_view` (3564-3568). The 150-draw figure is an assumption. |
| 013-F2 (high → low) | `WHOLE` map of last whole-refresh frame grows without bound | True growth (draw.rs:4063-4078, no removal), but one `FastMap<usize, u64>` entry (~16-32 B) per unwatched host copy ever refreshed: 1 MB needs ~40,000 copies. |
| 006-F2 (medium, merged into rank 2) | ~330 MB of ownerless entries | Only reached when constant views do not fit a record (descriptor.rs:696-708) or after the shapes are full (830-832); otherwise placed views never become ownerless. |
| 006-F7 (rate and cost corrected, merged into rank 6) | ~470 placed creates a frame, each a ~1-2 µs host descriptor creation | Placed views are "tens of thousands ... a frame" (stage.rs:2237-2238), so the remake runs far more often; but for buffer views it creates no descriptor: `let later = !for_draw && (view.is_buffer() || waiting.is_some());` (descriptor/host.rs:1900) leaves `kept` None, and the null is skipped when the slot was not made (1949-1954). |
| 006-F8 (low → part of rank 6) | tens of µs a frame | At tens of thousands of placed creates a frame (stage.rs:2237-2238) the double normalisation, keying, 29-round hash and View clones are milliseconds aggregate. |
| 009-F9 (smaller) | a sleep can last up to 15.6 ms | The process sets `timeBeginPeriod(1)` and opts out of timer-resolution throttling (larp-hle runtime.rs:200-221). Also rarer: writer guards span one store (descriptor.rs:1169-1177, 1714-1716). |
| 006-F4 (smaller) | readers sleep whenever a writer in the stripe is slow | Same as above: the guard covers a single 16-32 byte store; a sleep needs 2,048 consecutive failed reads. |
| 012-F3 (smaller) | `IN_AIR` lock twice and `NAMED` mutex per constant view | The common fed-heap path returns at draw.rs:1570 before `flights_write` (1637) and before the `NAMED` lock (1624). |
| 014-F6 (smaller) | N copy-back steps for the same range per list | Repeats are dropped at submission: `if pending.contains(&range) { ... return; }` (shadow.rs:2338-2341), so no extra snapshot; the cost left is two locks per step and the per-bind recording work. |
| 017-F4 (smaller) | QPC ~20-30 ns × 2 × 8,000 ≈ 0.3-0.5 ms | On current Windows QPC is a user-mode TSC read (~10-25 ns); folded into rank 5 as part of the lock hold. |
| 017-F11 (medium → low) | scan of every heap's free list under `POOLS` | `take` stops at the first fitting piece per heap (heaps.rs:151) over a handful of 128 MiB heaps per kind; no measured fragmentation supports hundreds of steps per take. |
| 051-F2 (medium → low) | `TAKER` written on every take | Stores happen only when the taking thread or the 100 ms coarse time changes (stall.rs:232-237); the watch lock itself already moves a line on each alternation. |
| 050-F1 (medium → switch-only) | NIS copy every frame | Sharpening is off unless asked (sharpen.rs:11-12, 62-73); the launcher sets no strength. |
| 050-F4 (medium → switch-only) | Streamline retries every present | slfg runs only with the Streamline backend (report notes: default `ngx` returns after one atomic load); frame generation is off in the shipped config. |
| 050-F7 (medium → diagnostics-only) | global mutex per host descriptor write | `wrote` is an empty inline in release (shows.rs:26-32). |
| 051-F3 (medium → switch-only) | clock read per note/take | Only with `LARP_STALL_S=0`; the default (20) starts the watcher that keeps `COARSE` (stall.rs:242-262). |
| 009-F6 (kept medium, arithmetic reduced) | 19 MiB read every 4 frames at 50 pages | 50 pages is an assumption; the walk reads one `used` word per 48-byte entry sequentially. |

## Low findings
- Writes before a heap's first draw queued with repeats, without bound, replayed under the `pending` lock | descriptor.rs:86-107, 197-199 | 006-F9
- A leaked copy of the heap list per heap create and per heap drop | descriptor.rs:162-167 | 006-F10
- Dynamic slots: heap-wide mutex with a bool-by-bool ring scan; release per range under the `SHADER_HEAPS` RwLock with a slot lock each under `next`; a list's spare singles dropped on a heap switch | descriptor.rs:313-321; descriptor/host.rs:1015-1068, 4156-4187; draw.rs:848-850, 6379-6395 | 006-F11, 007-F7, 008-F9, 012-F8, 014-F8
- Vec allocations per `copy` call and per `ended_in` | descriptor.rs:1746-1763, 1369-1378 | 006-F12
- `copy_simple` mirrors slot by slot (→ rank 6) | descriptor.rs:1712-1720 | 006-F13
- Global `WAITING` mutex and linear duplicate check for textures without a host copy | descriptor.rs:1013-1143 | 006-F15
- Redundant normalisation, keying, hashing and View clones per placed view (→ rank 6, upgraded) | descriptor.rs:1563-1583, 761-771, 586-593 | 006-F8
- `note_buffer` two heap mutexes and global counters per buffer-view making (→ rank 6) | descriptor/host.rs:1320-1388 | 007-F4
- A rewritten buffer view made null at the write and real at the next draw (→ rank 6) | descriptor/host.rs:1900-1958 | 007-F5
- Stripe lock held across driver calls; 64 stripes by low index bits by default (→ rank 6) | descriptor/host.rs:1689-1983; stripes.rs:13-39 | 007-F6, 009-F13
- Per-slot `kept` mutexes (~40-50 MB per view heap) keep a slot's last resource alive until rewritten | descriptor/host.rs:91-95, 542-548 | 007-F8
- Start-up probe heap of 2M descriptors and full null fill | descriptor/host.rs:298-336, 595-629 | 007-F9
- Staged placed texture resolved twice when made (→ rank 22) | descriptor/host.rs:3797-3813 | 008-F3
- Arc/COM count taken per view made and per root UAV (→ rank 16) | descriptor/host.rs:2815-2836, 2854, 3156, 3422, 3438 | 008-F4
- `typed_store` global mutex and linear scan per unordered texture view | descriptor/host.rs:3298-3322 | 008-F6
- Host-copy lookups and `GetDesc` repeated per texture view made | descriptor/host.rs:3497-3543, 3168-3170, 3232-3235, 3347-3352 | 008-F7
- Texture null views re-created at every null making | descriptor/host.rs:3862-3909, 4080-4091 | 008-F10
- Linear dedup of a set's resources per view (→ rank 14) | descriptor/stage.rs:352-356 | 009-F4
- `NAMED` global mutex per placed texture/mip view written | descriptor/stage.rs:992-1016 | 009-F10
- Thread `Mine`s registered for ever; an exited thread keeps up to 256 staged slots | descriptor/stage.rs:1942-1958, 2054-2080 | 009-F11
- `ORDER` lock per list begin/end and per ended view; small bursts dropped inline | descriptor/stage.rs:513-568, 268-277 | 009-F12
- Pipeline-library methods return `E_NOTIMPL` for every pipeline (start-up) | device.rs:343-358 | 009-F14
- Root constants stored as a heap `Vec` per slot, reallocated on kind change | draw.rs:35, 2314-2320, 2697-2710 | 012-F9, 013-F10
- View bias recomputed per draw with `GetGPUVirtualAddress` and a linear block scan | draw.rs:2009-2025, 2480-2503 | 012-F10
- Per-list readiness bitsets sized to the whole staged region, never shrunk (~224 KiB per list state) | draw.rs:1254-1282, 1456-1481 | 012-F11
- Heap-pass bookkeeping in BTree containers under the global `HEAP_PICKS` | draw.rs:1765-1873 | 012-F12
- Quad-mask variants run pixel work the depth test would reject | draw.rs:2609-2638 | 012-F13
- `WHOLE` map never pruned (downgraded from high) | draw.rs:4063-4078 | 013-F2
- Vertex/index memo keyed on the global `SEQ`; standing buffers noted per draw (→ rank 16) | draw.rs:3168-3242 | 013-F4
- Pipeline change takes three list mutexes and a string `BTreeSet` lookup | draw.rs:3367-3375 | 013-F5
- Render target views re-created at every `set_targets` and replay | draw.rs:2734-2813, 2944-2957 | 013-F6
- Root constants gathered and `memory::ready` called per bind of memory-reading stages | draw.rs:3085-3110, 3438-3450 | 013-F7
- Sampler entries re-mirrored at every bind (→ rank 9) | draw.rs:5173-5238, 3421 | 013-F8
- `cast::<ID3D12GraphicsCommandList6>` per mesh dispatch | draw.rs:5128-5129 | 013-F9
- Global `DRAWN`/`DISPATCHED` counters per draw/dispatch | draw.rs:4256, 4330, 5149, 5156, 6550, 6554, 6850, 6854, 7082, 7084 | 013-F11, 014-F14
- Linear `bytes.contains` per entry in the re-walk (→ rank 11) | draw.rs:5756-5761 | 014-F2
- Indirect dispatches with a group base split into a clamp pass plus a compute re-bind | draw.rs:6958-7011, 7055-7063 | 014-F9
- Command signature COM clone per indirect call | draw.rs:7179-7193 | 014-F10
- CPU rectangle expansion with per-slot scans and a deferred CPU copy | draw.rs:6687-6791 | 014-F11
- Frontend projection check on one-triangle draws at native size | draw.rs:6642-6683 | 014-F13
- Lists in an earlier scratch chunk copied whole into the bind's chunk | draw.rs:5513-5541 | 014-F17
- Per-bind scan of bytes entries for slot-viewed ones (→ rank 19) | draw.rs:5418-5426 | 014-F18
- `send` under `FEED`: `taken` per cut and a `Vec` regrown from empty | heapfeed.rs:1780-1838 | 017-F6
- First fill copies the whole heap through one upload buffer (start-up) | heapfeed.rs:427-480 | 017-F10
- Taking a heap piece scans the heaps' free lists under `POOLS` (downgraded) | heaps.rs:141-168 | 017-F11
- 64 KiB minimum per piece; long-lived pieces pin 128 MiB heaps | heaps.rs:343-347, 141-164 | 017-F14
- Root signature blob copied and kept, never read | root.rs:163-168, 183-188 | 044-F4
- `TAKER` line written when the taker changes (downgraded) | stall.rs:219-238 | 051-F2
- Upload over 4 MiB makes its own buffer (→ rank 35) | staging.rs:107-112, 226-239 | 051-F7
- `take_ready` grows a fresh `Vec` per batch (→ rank 8) | slotfree.rs:101-131 | 051-F8
- Every title view-slot free takes the global `QUEUE` mutex (→ rank 8) | slotfree.rs:179-210 | 051-F9
- Global `SPARSE` mutex and BTreeMap walks per span made and dropped | sparse.rs:353-392, 432-461 | 051-F10
- Idle queue keeps an entry per release for 2 s and keeps `send` armed | sparse.rs:451-454, 507-515, 539 | 051-F11
- `update` sorts and allocates five vectors per group per tile send | sparse.rs:557-589 | 051-F12
- One write counter per persistent table (→ rank 18) | tablefill.rs:257-279 | 051-F13
- `DiscardVirtualMemory` per placed range on the streaming thread; demand-zero faults on reuse | streamed.rs:130-180 | 051-F14
- `THROUGH` mutex and Arc clone per aliased bind, buffer made under it (→ rank 37) | texture.rs:72-157 | 054-F2
- `HOST_WRITTEN_AT` retained by an O(n) `retain` per resource release in every build, for a debug line (checked: texture.rs:322-331, 284-312) | texture.rs:252-331 | 054-F3, 054-F4
- `readable` zeroes 4 KiB per question and probes absent pages through the full reader | texture.rs:429-490 | 054-F5
- `by_bytes` holds an entry and a set per block (→ rank 38) | titleviews.rs:14-20, 35-39 | 054-F7
- Vec allocation per alias lookup and per unmap (→ rank 38) | titleviews.rs:52-63, 129-142 | 054-F8
- Per-placement budget query, driver calls and the global `made::at` mutex on the render thread | texheap.rs:115-163 | 054-F10
- Placed render targets get no optimized clear value | texheap.rs:47-59, 115-119; resource.rs:2384-2390 | 054-F11
- Switch-only or diagnostics lows are in that table: 008-F5, 014-F12, 017-F7, 050-F2, 050-F3, 050-F5, 050-F6, 006-F14, 007-F10, 008-F11, 012-F14, 012-F15, 014-F15, 014-F16, 017-F8, 017-F9, 044-F2, 044-F3, 050-F8, 050-F9, 051-F15, 051-F16, 054-F12, 054-F13, 054-F14

## Shortcuts in this area
| path:line | text | effect |
|---|---|---|
| crates/larp-gpu/src/descriptor.rs:1816 | "shortcut: a placement is recognised by its size matching the count, since the plain and extended descriptions share the slot and the interface version; find the flag that tells them apart if a title trips over this." | narrows behaviour only |
| crates/larp-gpu/src/descriptor/host.rs:3051 | "shortcut: what shaders write stays in the host copy; title memory (and so the CPU, and copies run on the CPU) does not see it." | narrows behaviour only |
| crates/larp-gpu/src/descriptor/host.rs:3229 | "shortcut: such a view (sRGB of UNORM, say) reads without its conversion; cast with castable formats if colors come out wrong (counted by pair in the format views' line)." | narrows behaviour only |
| crates/larp-gpu/src/descriptor/host.rs:3597 | "shortcut: unordered access to a texture the title placed itself is not mirrored; give it a resource as shader views of such textures get when a dispatch writes one." | narrows behaviour only |
| crates/larp-gpu/src/descriptor/host.rs:4117 | "shortcut: slots with no view at all (kind unknown) get this null 2D view; null buffer views there did not stop the world's low-address page faults, so they are not the cause." | narrows behaviour only |
| crates/larp-gpu/src/device.rs:161 | "shortcut: the creation interface is the only sign of the newer layouts we have (the title, April 2026, versus Minecraft, March 2022); look for a better one if a title breaks the rule." | narrows behaviour only |
| crates/larp-gpu/src/device.rs:303 | "shortcut: every use of every format; answer from the host device once there is one." | narrows behaviour only |
| crates/larp-gpu/src/draw.rs:832 | "shortcut: a list the title runs a second time without a reset then reads slots others may have taken (logged once)." | narrows behaviour only |
| crates/larp-gpu/src/draw.rs:1969 | "shortcut: a root view has no size; constant buffers are taken as 64 KiB (cut at their buffer's end)." | costs time (and scratch/card-constants memory; rank 13) |
| crates/larp-gpu/src/draw.rs:2008 | "shortcut: found again here, not taken from the list's slot." | costs time |
| crates/larp-gpu/src/draw.rs:2777 | "shortcut: a view without a description or a format has no null view to stand for it and is left out, as before." | narrows behaviour only |
| crates/larp-gpu/src/draw.rs:3637 | "shortcut: a root view has no size: the view, the refresh and the copy back cover all that is left of the title's buffer." | costs time (rank 13) |
| crates/larp-gpu/src/draw.rs:3726 | "shortcut: a root view has no size; without the engine's (`crate::rootsize`) all that is left of its buffer is brought up to date. (Root views were taken as 1 MiB: 1,452 of the 2,021 mesh vertex streams of a cutscene frame reach further, and what lay past the first megabyte was never brought up to date - meshes without bodies, exploded triangles.)" | costs time (rank 13) |
| crates/larp-gpu/src/draw.rs:3822 | "shortcut: the buffers are read, not written: what such a shader writes through a picked unordered access view stays in the host copy. A list refreshes them where it first runs such a shader; title writes recorded later in the same list are not seen." | narrows behaviour only |
| crates/larp-gpu/src/draw.rs:3862 | "shortcut: what the title writes into such buffers between lists of one frame is seen a frame late." | narrows behaviour only |
| crates/larp-gpu/src/draw.rs:6906-6908 | "shortcut: in a pipeline without that stage, a rectangle with no per-vertex inputs is drawn as its first triangle (three vertices, half of it), and one with vertex buffers is not drawn." | narrows behaviour only |
| crates/larp-gpu/src/host.rs:12932 (outside this area's slices; cited by 017) | "shortcut: one buffer per copy; pool them once uploads are frequent." | costs time (rank 7) |

## Measured-cost comments in this area
- crates/larp-gpu/src/descriptor.rs:84-85: "Made late because a host view heap the size of the title's costs over 100 MB of commit, which its boot needs for its page pool."
- crates/larp-gpu/src/descriptor.rs:498-501: "The title writes some 14,000 constant buffer views a frame, each at the address its constants have that frame: 2,450,139 entries after four minutes of play, 1,047 MB with the index, and 11,000 more every second."
- crates/larp-gpu/src/descriptor.rs:577-578: "(The shapes are as many as the title has sizes of buffers bound by address, hundreds of thousands in a session, …)"
- crates/larp-gpu/src/descriptor.rs:675-677: "the title's recording threads name tens of thousands a frame, and a count all of them write is a line of memory they pass between them"
- crates/larp-gpu/src/descriptor.rs:802-807: "Once the shapes of placed views are full (... 4,194,304 after half an hour), every placed view it writes becomes such an entry, some 15,000 a second. Kept for the run they took 16.7 GB after 70 minutes and the frame time doubled, which is the slowdown and the stuttering sound after long play."
- crates/larp-gpu/src/descriptor.rs:1244-1248: "32 spins (~1 µs) caused command-list recording threads to hit 1 ms sleeps ... producing periodic 50–100 ms frame-time spikes on Windows (first measured in #923). 2048 spins (~tens of µs) lets normal writers finish without sleeping ..."
- crates/larp-gpu/src/descriptor/stage.rs:510-512: "a burst (a sweep's, #889: 65,537 waited at once) on the releasing thread, not on the thread that records or submits."
- crates/larp-gpu/src/descriptor/stage.rs:873-875: "most changes meet nothing, and a search of every class at each was what a change cost."
- crates/larp-gpu/src/descriptor/stage.rs:2237-2238: "The title's recording threads make tens of thousands of these views a frame"
- crates/larp-gpu/src/descriptor/host/stripes.rs:2-3: "Modes 1 and 2 hash the slot into at most 1024 and 16384 cache-line-sized locks respectively (64 KiB and 1 MiB per large heap)." (a size)
- crates/larp-gpu/src/draw.rs:110-115: "every range declared costs a snapshot and a compare of its bytes: 3.97 GB a frame in 31 submissions, 0.49 s of snapshots and 0.28 s of comparing."
- crates/larp-gpu/src/draw.rs:761-763: "kept with the list's state so that a bind allocates none (a run's profile: heap allocation 6% of the recording threads' samples)."
- crates/larp-gpu/src/draw.rs:1780-1783: "working the spans out from every slot at every pass was most of the pass (some 80,000 slots for 6,400 copies, each hashed into a map made anew)."
- crates/larp-gpu/src/draw.rs:3439-3441: "A shader that stores only through its views declares no copy of title memory by address written (every one was, each list: GBs a frame compared on the CPU)."
- crates/larp-gpu/src/draw.rs:3728-3729: "Root views were taken as 1 MiB: 1,452 of the 2,021 mesh vertex streams of a cutscene frame reach further"
- crates/larp-gpu/src/draw.rs:3859-3861: "The pass itself once per frame: per list it ran up to 51 times a frame over 81,000 views and 4,100 host copies, 18 s of every frame."
- crates/larp-gpu/src/draw.rs:3873: "to look at all 83,000 slots takes 0.1 s at best"
- crates/larp-gpu/src/draw.rs:3933: "(One run: none found in 45 reports, 16,000 slots swept a frame.)"
- crates/larp-gpu/src/draw.rs:4057-4062: "It was once refreshed only every 120 frames (unmapped pages read one by one cost 14 GB a frame in one run, before they were remembered): ... The pass costs some 30 ms a frame this way."
- crates/larp-gpu/src/draw.rs:6901-6902: "Indirect rectangles (the title's tiled lighting, 256 indirect draws a frame, makes their corners from the vertex number)"
- crates/larp-gpu/src/draw.rs:7925 (benchmark test): "~22% unique changes (every ~9th call), ~78% duplicates matching observed frame traffic."
- crates/larp-gpu/src/rootsize.rs:19-21: "the structure builder's compute binds (pulls1: 74 of its 620 slot 7 binds a frame) matched an address some other view of some other size once had."
- crates/larp-gpu/src/rootsize.rs:53-55: "Cutting root views at 1 MiB once left mesh streams stale ("meshes without bodies, exploded triangles"); the sizes seen so far reach 0.58 MB."
- crates/larp-gpu/src/slotfree.rs:65-66: "Slots waiting at most. The pool holds 327,680; a driven run frees up to some 2,800 a frame."
- crates/larp-gpu/src/slotfree.rs:497: "// Driven run: ~2,800 frees/frame x 3+ frames queued (~8,400 entries, first 2,800 stamped waiting on GPU finish)."
- crates/larp-gpu/src/stall.rs:105-108: "One run: 8,346 notes and 26,239 locks taken a frame, each with a read of the clock."
- crates/larp-gpu/src/stall.rs:16-17: "One run stopped for 4 min 30 s with nothing said; this says who waits for whom." (a stall duration)
- crates/larp-gpu/src/texheap.rs:5-8: "a capture of a drive had 171,774 of them in 150 s at 0.31 ms each on the title's render thread, 72% of the time of its long frames."
- crates/larp-gpu/src/texheap.rs:28-29: "the title streams tens of thousands of textures smaller than 64 KiB, and at the default each takes that."
- crates/larp-gpu/src/texture.rs:437-443: "8.8 ms for one question in the title's 1.1 GB block (round 6). Asked three or more times for each of 3,000 textures a frame, the walks took 208-264 ms a frame, and the submitting thread's write-watch askings waited behind them (one run: 8-22 askings a frame of 6-21 ms each, 46-172 ms)."
- crates/larp-gpu/src/texture.rs:512-515: "By page, a texture half there cost a failed kernel read for each of its missing pages at each asking: 1,663 textures "uploaded in part", asked every frame, took 90-160 ms a frame."
- crates/larp-gpu/src/titleviews.rs:241-243: "The shape measured in game: about 28,000 views, most of 5 to 33 or more blocks, most blocks shown at a few other addresses."
- crates/larp-gpu/src/vmcalls.rs:5-11: "Under Wine every one of these calls takes the process's one lock over its memory map ... (2,400 changes a frame while the world streams, 1.9 s a frame "under way" in one run). ... in that run the process ran 1.5 s of processor time in a 3.6 s frame."
- Seen while checking, outside this area's slices: crates/larp-gpu/src/host.rs:12611-12615 ("a call into the kernel for some 480 bytes, 14,042 times a frame in one run (6.8 MB; "moves 19 ms" with the refreshes' own reads)"); host.rs:12630-12632 ("waits for the flight to land (52-80 ms a frame in the world, one table constant buffer of 512 bytes)"); shadow.rs:2285-2290 ("under 1 MB a frame took the snapshots from 2.3 ms ... to 26-120 ms, 62% of the submitting thread"); shadow.rs:2307-2312 ("fresh snapshots cost ~2.3 million page faults per world frame").

## Themes and unknowns
- **Process-wide locks and shared lines on per-draw and per-write paths.** `VIEWS` (rank 9), `FEED` (5), `FREED`/registry (6, 8), `PLACED_TEXTURES`/`TARGETS_AT`/`ADDRESSED` (22), `NAMED`, `ORDER`, `CHANGES`, `HEAP_PICKS`, `POOLS`, `THROUGH`, the titleviews `VIEWS`; plus global counters and shared `Arc`/COM refcounts written per view, per lookup, per piece (14, 15, 16, 21, 25). Each is small; together they are milliseconds of aggregate CPU on the title's recording threads, and they serialise those threads. The code already shows the cure in places (lock-free shape reads, `SHADER_HEAPS_READ`, `keep_shown`, thread-local `ways` counts); it is not applied uniformly.
- **Global invalidation counters.** `stage::SEQ` (memo, vertex/index key), `MOVED` (every standing list), the list's refresh epoch on any title copy, `texture_writes` on any write transition, one write count per persistent table: any change anywhere makes unrelated work be redone (ranks 11, 12, 16, 18).
- **Work proportional to layout or buffer size rather than to what is read.** Table builds make every entry (10), slot views and twins per bind (19), root views as 64 KiB or rest-of-buffer (13), the heap pass refreshing every unwatched buffer every frame (1).
- **Things kept for the run.** Shapes (2), placed-view textures and host copies (3), the `WHOLE` map, the views table's `list`, `MINES`, texture heaps at their peak (39), pages of the staged tables (29). The long-play slowdown the user reports matches the mechanism the code's own comment measured (descriptor.rs:802-807); the padding fix (721-758) and the ownerless cap (811-819) reduce it but do not remove growth in 2 and 3.
- **Copy-queue granularity.** Fed-heap announcements are one region each (4), duplicates are not trimmed (34), and the graphics queue waits for the copy queue every submission; tile mappings add cross-queue waits (32, 33).
- **Unknowns and what would settle them** (all counters exist in the code, mostly printed only in diagnostics builds or with `LARP_CARD_TIMES`): unwatched copies and bytes in the heap pass (`buffer views picked by index` debug line, `HEAP_BUFFER_MICROS`); shapes reached in a long session (`shapes_line`, `views_kept`); `PLACED_TEXTURES` size (resource.rs:2211); `FEED` hold time (`HELD_US`) and copy adjacency (`lie_line`); placed views by `Way`, moves and retakes (`tablefill::N::Retaken`, `Entries`, `ByteViews`), `CARD_CONSTANTS`, `HEAP_PASS_WHY` (how often the 4,096-change log overflows); what share of the title's view writes land in a shader-visible heap; whether any title list stays live (the warning at stage.rs:497-501); the Windows rate of title-memory view changes (vmcalls line); fragmentation of the texture heaps (`cardmem` counts). A release build with `LARP_CARD_TIMES` set, run for an hour, would answer most of them.
