//! From Fidelity / VODKA (ReVictory thin lists), GPL-3.0-or-later.
//! List calls that only write down their arguments (on by default in this
//! build, as in VODKA; `LARP_DEFER_LISTS=0` records them directly as
//! before); what they mean is worked out by threads of ours, beside the
//! title's.
//!
//! Why: the title's render workers spend most of their time inside our
//! translation of its list calls. An xperf at a heavy spot (12/07,
//! larp-r4-720p): six recording threads about 55% busy each, 72% of their
//! time inside larp and the driver below it, 28% in the title's own code;
//! the title's submitting thread hands them a phase of work and waits for
//! all of them (66% of its time), so the frame is that loop, while the rest
//! of a 36-thread processor sits idle. On the console such a call writes a
//! few words into the list's memory and the card reads them when the list
//! runs. So it is here now: a call appends its arguments (and copies of what
//! they point at) to a stream of words; threads of ours run the stream, call
//! by call and in order, through the list methods there were before, on a
//! list of ours ([`Recording::back`]) the title never sees. They begin while
//! the title still records (every [`CHUNK`] words are handed over), many
//! lists at a time. A submission waits until its lists are translated
//! (`crate::queue` takes the lists of ours in their place).
//!
//! The design is ReVictory's thin lists (`victory_gpu::list::thin`), made
//! for larp's lists without its line of submissions: the title's submitting
//! thread waits at its submission, and translates the list itself if no
//! thread of ours has begun it.
//!
//! What may be looked at later than before, and why that is all right: all
//! that the console's card looks at when the list runs (descriptor heaps,
//! tables, constants, upload memory, indirect arguments) must stay as it is
//! until the list has run. What D3D12 reads at the call is copied at the
//! call: the arrays and structures passed, and the render target, depth and
//! clear views, whose slots may be written again right after. What the
//! title's thread told us just before the call (a table it filled,
//! `crate::tablefill::noted`; a root view's size, `crate::rootsize`) is
//! taken at the call. A rewrite of a global block's table, once a frame,
//! first waits until what was handed over before it is translated
//! ([`drain`]): the rewrite puts a null entry there for a moment.
//!
//! A method not written down here still works: its function reaches the
//! list through `with_state` / `host_list`, which wait until the stream so
//! far is translated and give it the list of ours ([`for_external`]).
//!
//! `LARP_DEFER_LISTS=auto`: lists are written down, and whether threads of
//! ours or the title's own translate them is tried and chosen while the
//! title runs ([`adapt`]).
//!
//! Translating threads: half the logical processors, 2 to 8 (VODKA's 6C/12T
//! A/B: 6 beat 10, which shared the cores with the title's own threads);
//! `LARP_THIN_THREADS` sets the count (1 to 32).
//!
//! Lifetimes (VODKA 0.5.2, skuza-oss/vodka@9ce1d88): each COM object a call
//! passes (pipeline, resources, heaps, signatures, query heaps, the
//! resources its barriers and copies name) is pinned with `AddRef` when the
//! call is written down and let go once the stream that names it is
//! translated to its close, or dropped: a title that releases an object
//! right after the call no longer leaves a translating thread with a freed
//! one. Here also the resources of the render target, depth and clear views
//! a call copies.
//!
//! Scheduling (VODKA): streams' memory is kept per thread, a chunk's end and
//! the next chunk are one lock, submitters are woken only when one waits,
//! and a submission promotes its lists still queued ahead of others and
//! translates them itself before it sleeps.
//!
//! Scheduling (VODKA 0.7.3, skuza-oss/vodka#2091): the lists of a submission
//! that waits come first. Its recordings are marked ([`Recording::required`])
//! before any of its lists is closed. A thread of ours takes a marked one
//! before any other, the one with the most words left first
//! ([`take_ready`]); one in the middle of an unmarked list puts it back at
//! the end of a chunk and takes a marked one in its place ([`handoff`]). The
//! thread that translates a list a submission or a call from outside the
//! stream waits for runs above normal priority, and at normal priority, as
//! before, once it is on a list nobody waits for or has none
//! ([`WorkerSlot`]). A submission is woken when a list of its own is closed,
//! not at each chunk (a call from outside the stream at each chunk, as
//! before), and looks through the queue again only if a wait ran out. A
//! thread of ours is woken for a recording only if one sleeps, and the list
//! of ours is made outside the recording's lock: a title thread handing a
//! chunk over does not wait for it.

use super::*;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

use crate::draw::{IndexView, VertexView};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D12::D3D12_VIEWPORT;

/// Words after which a stream is handed to the translating threads (384:
/// the best of 128, 384, 1024 and 4096 at a heavy spot).
const CHUNK: usize = 384;

fn chunk() -> usize {
    CHUNK
}

/// Translating threads with a lock of their own of each table ([`LOCKS`]);
/// more share the last.
const MOST_THREADS: usize = 32;

/// Whether list calls are only written down (with a host device): unless
/// `LARP_DEFER_LISTS` is `0`, `off`, `false` or `no`, which records them
/// directly, as without the deferral.
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let asked = std::env::var("LARP_DEFER_LISTS").ok().map(|v| v.trim().to_ascii_lowercase());
        let auto = asked.as_deref() == Some("auto");
        // On by default, as VODKA ships it (its city A/B: +6.8% frames);
        // the direct recording stays one switch away.
        let enabled = !matches!(asked.as_deref(), Some("0" | "off" | "false" | "no"));
        if !enabled {
            tracing::info!("deferred lists: off (LARP_DEFER_LISTS=0), list calls are recorded directly");
            return false;
        }
        // Asked for but no host device yet: said, so a tester does not take a run without it
        // for one with it (jfm1894 on #3863; every caller today comes after the device).
        if crate::host::host().is_none() {
            tracing::warn!(asked = asked.as_deref(), "LARP_DEFER_LISTS asked for before the host device was made: off for this run");
            return false;
        }
        let _ = AUTO.set(auto);
        start();
        true
    })
}

mod adapt;

/// `LARP_DEFER_LISTS=auto` ([`adapt`]).
static AUTO: OnceLock<bool> = OnceLock::new();
/// Whether threads of ours translate what is handed over now (always with
/// `LARP_DEFER_LISTS=1`; as [`adapt`] decides with `auto`).
static DEFERRING: AtomicBool = AtomicBool::new(true);
static ADAPT: Mutex<Option<adapt::Adapt>> = Mutex::new(None);

fn deferring() -> bool {
    DEFERRING.load(Relaxed)
}

/// A frame the title presented (`crate::host`'s meter): with
/// `LARP_DEFER_LISTS=auto`, tells [`adapt`], which may switch who translates.
pub(crate) fn frame(now: std::time::Instant) {
    if !AUTO.get().copied().unwrap_or(false) {
        return;
    }
    let mut adapt = held(&ADAPT);
    let adapt = adapt.get_or_insert_with(|| {
        tracing::info!("deferred lists (auto): trying threads of ours and the title's own in turn");
        adapt::Adapt::new(now)
    });
    let verdict = adapt.frame(now, crate::draw::drawn());
    DEFERRING.store(adapt.defer(), Relaxed);
    if let Some(v) = verdict {
        tracing::info!(
            ours = v.defer,
            pairs = v.pairs,
            ours_better_in = v.wins,
            score_ours_over_titles = format_args!("{:.3}", v.ratio),
            "deferred lists (auto): {} translate for the next {} s",
            if v.defer { "threads of ours" } else { "the title's threads" },
            adapt::HOLD.as_secs(),
        );
    }
}

fn held<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Calls COM `IUnknown::AddRef` (vtable slot 1) on a non-null object pointer.
///
/// # Safety
/// `ptr` must be null or point to a live COM `Object` whose vtable slot 1 is `AddRef`.
#[inline]
unsafe fn com_add_ref(ptr: This) {
    if ptr.is_null() {
        return;
    }
    // SAFETY: every console/host COM object starts with a vtable pointer whose
    // slot 1 is `extern "system" fn(This) -> u32` (`AddRef`).
    let vtable = unsafe { (*ptr).table() };
    let add_ref: extern "system" fn(This) -> u32 = unsafe { std::mem::transmute(*vtable.add(1)) };
    add_ref(ptr);
}

/// Calls COM `IUnknown::Release` (vtable slot 2) on a non-null object pointer.
///
/// # Safety
/// `ptr` must match a prior [`com_add_ref`] call on a live COM `Object`.
#[inline]
unsafe fn com_release(ptr: This) {
    if ptr.is_null() {
        return;
    }
    let vtable = unsafe { (*ptr).table() };
    let release: extern "system" fn(This) -> u32 = unsafe { std::mem::transmute(*vtable.add(2)) };
    release(ptr);
}

fn release_refs(refs: Vec<usize>) {
    for ptr in refs {
        // SAFETY: every entry came from `Front::retain`, which called `com_add_ref`.
        unsafe { com_release(ptr as This) };
    }
}

/// What a title list keeps: the recording being written and its words not
/// handed over yet.
#[derive(Default)]
pub(super) struct Front {
    recording: Option<Arc<Recording>>,
    words: Vec<u64>,
    /// COM objects (`Pipeline`, `Resource`, `Heap`, `Signature`, ...) referenced
    /// by `words` that have been `AddRef`d on the title thread and will move
    /// into [`Recording`]'s `inner.refs` at [`Self::hand_over`].
    refs: Vec<usize>,
    /// Last object retained for this recording (avoids redundant atomics on
    /// repeated binds of the same PSO/heap).
    last_ref: usize,
    closed: bool,
    submitted: bool,
    /// Blocks [`allocate_upload`] handed out while nothing was recorded (the
    /// list closed): kept until the next reset, as without the deferral.
    unrecorded: Vec<Vec<u8>>,
}

impl Drop for Front {
    fn drop(&mut self) {
        self.leave();
    }
}

impl Front {
    /// Pins a COM object pointer (`Pipeline`, `Resource`, `Heap`, `Signature`, ...)
    /// until this recording finishes translating or drops, preventing UAF on
    /// `larp-list-*` translator threads if the title frees the object early.
    #[inline]
    fn retain(&mut self, ptr: This) {
        if self.closed || self.recording.is_none() || ptr.is_null() {
            return;
        }
        let addr = ptr as usize;
        if addr == self.last_ref {
            return;
        }
        // SAFETY: title is actively passing this COM pointer into a list call.
        unsafe { com_add_ref(ptr) };
        self.refs.push(addr);
        self.last_ref = addr;
    }

    /// Pins the resource of the render target view (`depth`: the depth
    /// view) recorded at `handle`, as [`Self::retain`]: its record is copied
    /// into the stream, and the translation follows its resource. A slot
    /// that holds no such view pins nothing.
    fn retain_view(&mut self, handle: u64, depth: bool) {
        let record = if depth { crate::descriptor::dsv_record(handle) } else { crate::descriptor::rtv_record(handle) };
        if let Some(record) = record {
            self.retain(record.resource);
        }
    }

    /// Lets go of the recording there is: one never submitted is not run
    /// any further (its calls are passed over).
    fn leave(&mut self) {
        if let Some(recording) = self.recording.take()
            && !self.submitted
        {
            recording.abandoned.store(true, Release);
        }
        self.words.clear();
        self.last_ref = 0;
        let refs = std::mem::take(&mut self.refs);
        if !refs.is_empty() {
            release_refs(refs);
        }
    }

    /// Begins a recording, with `pipeline` bound.
    pub(super) fn begin(&mut self, kind: u32, pipeline: This) {
        self.leave();
        let recording = Arc::new(Recording::new(kind));
        self.recording = Some(recording);
        self.unrecorded.clear();
        self.closed = false;
        self.submitted = false;
        self.retain(pipeline);
        self.put(RESET, &[pipeline as u64]);
    }

    #[inline]
    fn put(&mut self, op: u64, args: &[u64]) {
        if self.closed || self.recording.is_none() {
            return;
        }
        self.words.push(op | (args.len() as u64) << 16);
        self.words.extend_from_slice(args);
        if self.words.len() >= chunk() {
            self.hand_over();
        }
    }

    /// [`Self::put`] of some words and then the bytes of some things.
    fn put_with(&mut self, op: u64, args: &[u64], blobs: &[&[u8]]) {
        if self.closed || self.recording.is_none() {
            return;
        }
        let at = self.words.len();
        self.words.push(0);
        self.words.extend_from_slice(args);
        for blob in blobs {
            let from = self.words.len();
            self.words.resize(from + blob.len().div_ceil(8), 0);
            // SAFETY: the words just made hold the bytes; plain data.
            unsafe {
                std::ptr::copy_nonoverlapping(blob.as_ptr(), self.words.as_mut_ptr().add(from).cast(), blob.len())
            };
        }
        let len = (self.words.len() - at - 1) as u64;
        self.words[at] = op | len << 16;
        if self.words.len() >= chunk() {
            self.hand_over();
        }
    }

    fn hand_over(&mut self) {
        let Some(recording) = &self.recording else { return };
        if self.words.is_empty() {
            return;
        }
        let fresh = take_word_buf();
        let words = std::mem::replace(&mut self.words, fresh);
        let refs = std::mem::take(&mut self.refs);
        recording.handed_words.fetch_add(words.len() as u64, Release);
        recording.handed.fetch_add(1, Release);
        let schedule = {
            let mut inner = held(&recording.inner);
            inner.chunks.push_back(words);
            if !refs.is_empty() {
                inner.refs.extend(refs);
            }
            !std::mem::replace(&mut inner.scheduled, true)
        };
        if !schedule {
            // A thread (of ours, or the title's) is on it and takes this
            // chunk too, in order.
            return;
        }
        // Not deferring: translated here, at once, as without the deferral
        // ([`adapt`]). Not while this thread rewrites a global table: the
        // translation would wait for the rewrite it is inside.
        if !deferring() && !REWRITING.get() {
            recording.clone().run_guarded();
            return;
        }
        // One a submission waits for goes ahead of the others. A thread of
        // ours is woken only if one sleeps: the count is under the queue's
        // lock, so none goes to sleep past this recording.
        let wake = {
            let mut ready = held(&READY);
            if recording.required.load(Acquire) {
                ready.queue.push_front(recording.clone());
            } else {
                ready.queue.push_back(recording.clone());
            }
            ready.idle != 0
        };
        if wake {
            WORK.notify_one();
        }
    }

    fn close(&mut self) {
        if self.closed {
            return;
        }
        self.put(CLOSE, &[]);
        self.closed = true;
        self.hand_over();
    }
}

/// Streams' memory to use again.
static WORDS: Mutex<Pool> = Mutex::new(Pool::new());

/// The most bytes of streams [`WORDS`] keeps: a stream is usually made with
/// `chunk() + 256` words (5 KiB), so 1,024 of them are 5 MiB. Without a
/// ceiling in bytes, 1,024 streams grown to `16 * CHUNK` words would be kept
/// for good (48 MiB).
const POOL_BYTES: usize = 8 << 20;

/// Streams kept to use again, at most 1,024 and [`POOL_BYTES`].
struct Pool {
    streams: Vec<Vec<u64>>,
    bytes: usize,
}

impl Pool {
    const fn new() -> Self {
        Pool { streams: Vec::new(), bytes: 0 }
    }

    fn take(&mut self) -> Option<Vec<u64>> {
        let s = self.streams.pop()?;
        self.bytes -= s.capacity() * 8;
        Some(s)
    }

    /// Keeps `s` if it fits; else it is freed.
    fn keep(&mut self, mut s: Vec<u64>) {
        let bytes = s.capacity() * 8;
        if self.streams.len() < 1024 && s.capacity() <= 16 * CHUNK && self.bytes + bytes <= POOL_BYTES {
            s.clear();
            self.bytes += bytes;
            self.streams.push(s);
        }
    }
}

/// Thread-local word-buffer cache so recording & translator threads recycle
/// 384-word chunks without hitting the global `WORDS` mutex on every hand-over.
const TLS_WORDS_MAX: usize = 8;
const TLS_WORDS_BATCH: usize = 4;

thread_local! {
    static TLS_WORDS: std::cell::RefCell<Vec<Vec<u64>>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn take_word_buf() -> Vec<u64> {
    if let Ok(Some(buf)) = TLS_WORDS.try_with(|c| c.borrow_mut().pop()) {
        return buf;
    }
    let mut pulled = [const { None }; TLS_WORDS_BATCH];
    let mut n = 0;
    {
        let mut pool = held(&WORDS);
        while n < TLS_WORDS_BATCH {
            if let Some(s) = pool.take() {
                pulled[n] = Some(s);
                n += 1;
            } else {
                break;
            }
        }
    }
    if n == 0 {
        return Vec::with_capacity(chunk() + 256);
    }
    let first = pulled[0].take().unwrap();
    if n > 1 {
        let _ = TLS_WORDS.try_with(|c| {
            let mut local = c.borrow_mut();
            for slot in &mut pulled[1..n] {
                if let Some(s) = slot.take() {
                    local.push(s);
                }
            }
        });
    }
    first
}

fn give_back(streams: Vec<Vec<u64>>) {
    if streams.is_empty() {
        return;
    }
    let mut spill = Vec::new();
    let kept_local = TLS_WORDS.try_with(|c| {
        let mut local = c.borrow_mut();
        for mut s in streams {
            if s.capacity() <= 16 * CHUNK && local.len() < TLS_WORDS_MAX {
                s.clear();
                local.push(s);
            } else {
                spill.push(s);
            }
        }
    });
    if kept_local.is_err() || !spill.is_empty() {
        let mut words = held(&WORDS);
        for s in spill {
            words.keep(s);
        }
    }
}

/// Recordings with words to translate, waiting for a thread, and how many
/// threads of ours sleep for one. Both are under one lock: a hand-over wakes
/// a thread only if one sleeps, and none goes to sleep past a recording put
/// there.
struct ReadyQueue {
    queue: VecDeque<Arc<Recording>>,
    idle: usize,
}

impl ReadyQueue {
    const fn new() -> Self {
        ReadyQueue { queue: VecDeque::new(), idle: 0 }
    }
}

static READY: Mutex<ReadyQueue> = Mutex::new(ReadyQueue::new());
static WORK: Condvar = Condvar::new();

/// Submissions that wait for their lists now ([`Submission`]): while there
/// is one, threads of ours take the recordings it marked first.
static SUBMITTING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// A submission that waits for its lists: from its first recording not
/// translated yet until all of them are.
struct Submission;

impl Submission {
    fn begin() -> Self {
        SUBMITTING.fetch_add(1, AcqRel);
        Submission
    }
}

impl Drop for Submission {
    fn drop(&mut self) {
        SUBMITTING.fetch_sub(1, Release);
    }
}

/// Takes out of `ready` the recording a submission waits for with the most
/// words left (among equals, the one nearest the front).
fn take_required(ready: &mut VecDeque<Arc<Recording>>) -> Option<Arc<Recording>> {
    let mut best: Option<(usize, u64)> = None;
    for (i, r) in ready.iter().enumerate() {
        if !r.required.load(Acquire) {
            continue;
        }
        let work = r.remaining_work();
        // (More, not as much: equals stay in the order they are in.)
        if best.is_none_or(|(_, most)| work > most) {
            best = Some((i, work));
        }
    }
    let (index, _) = best?;
    ready.remove(index)
}

/// The recording a thread of ours takes next: while a submission waits
/// (`submitting`), one it waits for, if there is one; else the first.
fn take_ready(ready: &mut VecDeque<Arc<Recording>>, submitting: bool) -> Option<Arc<Recording>> {
    if submitting && let Some(required) = take_required(ready) {
        return Some(required);
    }
    ready.pop_front()
}

/// For a thread of ours at the end of a chunk of `current`, holding its
/// lock, its next chunk not taken: if nobody waits for `current` and a
/// recording a submission waits for is in `ready`, that one is the thread's
/// now, and `current` goes to the end of `ready`. It stays scheduled: the
/// thread that takes it finds its list of ours and the chunks left, in
/// order.
fn handoff(ready: &mut VecDeque<Arc<Recording>>, current: &Arc<Recording>) -> Option<Arc<Recording>> {
    if current.required.load(Acquire) || current.waiters.load(Acquire) != 0 {
        return None;
    }
    let next = take_required(ready)?;
    ready.push_back(current.clone());
    Some(next)
}

// ---------------------------------------------------------------------------
// The priority lent to a thread whose recording is waited for (VODKA 0.7.3).
//
// A thread of ours runs at normal priority, as before. While it translates a
// recording a submission waits for, or one a call from outside the stream
// waits for, it runs above normal: the frame, or a title thread, stands still
// until that recording is translated, and at normal priority the title's
// other threads take the processor from it when all are busy. It raises
// itself when it takes such a recording ([`Recording::run_inner`]); a waiter
// raises the thread already on one ([`boost_owner`]). It puts itself back
// when it has no such recording ([`work`]).

/// A thread of ours and the recording it is on, as one word
/// ([`Recording::owner`]): the thread's slot plus one, then its epoch
/// ([`WorkerSlot`]). 0: no thread of ours.
#[inline]
fn pack_owner(slot: usize, epoch: u64) -> u64 {
    ((slot as u64) + 1) | (epoch << 8)
}

#[inline]
fn unpack_owner(packed: u64) -> Option<(usize, u64)> {
    let tag = (packed & 0xff) as usize;
    if tag == 0 || tag > MOST_THREADS {
        return None;
    }
    Some((tag - 1, packed >> 8))
}

/// A handle of the calling thread by which another thread sets its priority
/// (0: none, and then only the thread itself sets it).
fn duplicate_current_thread_handle() -> usize {
    use windows_sys::Win32::Foundation::{DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetCurrentThread, THREAD_SET_INFORMATION};
    let mut handle: HANDLE = std::ptr::null_mut();
    // SAFETY: duplicates this thread's pseudo handle into a real one of this
    // process. A thread of ours lives as long as the process, so the handle
    // stays good.
    let ok = unsafe {
        let process = GetCurrentProcess();
        DuplicateHandle(process, GetCurrentThread(), process, &raw mut handle, THREAD_SET_INFORMATION, 0, 0)
    };
    if ok != 0 {
        return handle as usize;
    }
    // SAFETY: as above, with the access the thread's own handle has.
    let ok = unsafe {
        let process = GetCurrentProcess();
        DuplicateHandle(process, GetCurrentThread(), process, &raw mut handle, 0, 0, DUPLICATE_SAME_ACCESS)
    };
    if ok != 0 { handle as usize } else { 0 }
}

/// Sets a thread's priority to above normal, or to normal: the thread of
/// `handle`, or with no handle the calling thread, if it is the one meant
/// (`is_self`). Whether it was set.
fn set_thread_priority_os(handle: usize, is_self: bool, above_normal: bool) -> bool {
    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL, THREAD_PRIORITY_NORMAL,
    };
    let target: HANDLE = if handle != 0 {
        handle as HANDLE
    } else if is_self {
        // SAFETY: the calling thread's pseudo handle, used at once.
        unsafe { GetCurrentThread() }
    } else {
        return false;
    };
    let level = if above_normal { THREAD_PRIORITY_ABOVE_NORMAL } else { THREAD_PRIORITY_NORMAL };
    // SAFETY: the calling thread's pseudo handle, or the handle of a thread
    // of ours.
    unsafe { SetThreadPriority(target, level) != 0 }
}

struct WorkerCtrl {
    /// The thread's handle ([`duplicate_current_thread_handle`]).
    handle: usize,
    /// The thread runs above normal.
    boosted: bool,
}

/// A thread of ours, for the priority it is lent.
///
/// `epoch` is even while the thread is between recordings and odd while it
/// translates one. A waiter raises the thread it finds on a recording
/// ([`Recording::owner`]) only while the thread is at that epoch still, and
/// says so in `boosted` before it looks at the epoch a last time; the thread
/// ends its epoch before it looks at `boosted`. Both in one order (`SeqCst`):
/// either the waiter sees the epoch ended and takes its word back, or the
/// thread sees it was raised and puts itself back. No thread stays above
/// normal without a recording that is waited for.
#[repr(align(64))]
struct WorkerSlot {
    epoch: AtomicU64,
    /// `ctrl.boosted`, to read without the lock.
    boosted: AtomicBool,
    ctrl: Mutex<WorkerCtrl>,
}

impl WorkerSlot {
    const fn new() -> Self {
        WorkerSlot {
            epoch: AtomicU64::new(0),
            boosted: AtomicBool::new(false),
            ctrl: Mutex::new(WorkerCtrl { handle: 0, boosted: false }),
        }
    }

    /// On the thread itself, when it starts.
    fn register_current_thread(&self) {
        let handle = duplicate_current_thread_handle();
        held(&self.ctrl).handle = handle;
    }

    #[inline]
    fn is_boosted(&self) -> bool {
        // (In the order of the waiter's last look at the epoch: see the type.)
        self.boosted.load(SeqCst)
    }

    /// The thread takes a recording: its epoch from now on.
    fn begin_recording(&self) -> u64 {
        self.epoch.fetch_add(1, SeqCst) + 1
    }

    /// The thread leaves its recording.
    fn end_recording(&self) {
        self.epoch.fetch_add(1, SeqCst);
    }

    /// Raises the thread if it is at `epoch` still and not raised (`is_self`:
    /// the thread itself calls). Whether this call raised it.
    fn boost_if_epoch(&self, epoch: u64, is_self: bool) -> bool {
        let raised = self.boost_if_epoch_with(epoch, is_self, set_thread_priority_os);
        #[cfg(test)]
        {
            RAISED.fetch_add(u64::from(raised), Relaxed);
        }
        raised
    }

    fn boost_if_epoch_with(&self, epoch: u64, is_self: bool, set: impl FnOnce(usize, bool, bool) -> bool) -> bool {
        if epoch & 1 == 0 || self.epoch.load(Acquire) != epoch || self.boosted.load(Acquire) {
            return false;
        }
        let mut ctrl = held(&self.ctrl);
        if ctrl.boosted || self.epoch.load(SeqCst) != epoch {
            return false;
        }
        // Said before the last look at the epoch: a thread that ends this
        // epoch from here on sees it, and puts itself back once this lock is
        // let go ([`Self::ensure_normal`]).
        self.boosted.store(true, SeqCst);
        if self.epoch.load(SeqCst) != epoch {
            self.boosted.store(false, Release);
            return false;
        }
        if set(ctrl.handle, is_self, true) {
            ctrl.boosted = true;
            true
        } else {
            self.boosted.store(false, Release);
            false
        }
    }

    /// The thread puts itself back to normal priority, if it was raised.
    /// Whether this call did.
    fn ensure_normal(&self) -> bool {
        let put_back = self.ensure_normal_with(set_thread_priority_os);
        #[cfg(test)]
        {
            PUT_BACK.fetch_add(u64::from(put_back), Relaxed);
        }
        put_back
    }

    fn ensure_normal_with(&self, mut set: impl FnMut(usize, bool, bool) -> bool) -> bool {
        if !self.is_boosted() {
            return false;
        }
        let mut ctrl = held(&self.ctrl);
        if !ctrl.boosted {
            // (A waiter's word that it took back.)
            self.boosted.store(false, Release);
            return false;
        }
        // By its handle, else as the calling thread: only the thread itself
        // puts itself back.
        let restored = set(ctrl.handle, true, false) || (ctrl.handle != 0 && set(0, true, false));
        if !restored {
            // It stays marked, so it tries again the next time it has no
            // recording that is waited for; it goes on, and sleeps, all the
            // same.
            drop(ctrl);
            static SAID: std::sync::Once = std::sync::Once::new();
            SAID.call_once(|| {
                tracing::warn!("deferred lists: a translating thread could not be put back to normal priority");
            });
            return false;
        }
        ctrl.boosted = false;
        self.boosted.store(false, Release);
        true
    }
}

/// The threads of ours, by their number ([`start`]).
static WORKER_SLOTS: [WorkerSlot; MOST_THREADS] = [const { WorkerSlot::new() }; MOST_THREADS];

/// A thread of ours on a recording: when it leaves, the recording names it
/// no longer and its epoch ends.
struct OwnerGuard<'a> {
    owner: &'a AtomicU64,
    worker: &'a WorkerSlot,
    token: u64,
}

impl Drop for OwnerGuard<'_> {
    fn drop(&mut self) {
        // (Its own name only: a recording it put back in the queue may have
        // its next thread's by now.)
        let _ = self.owner.compare_exchange(self.token, 0, Release, Relaxed);
        self.worker.end_recording();
    }
}

/// Raises the thread of ours that translates `rec` now, if one does: a
/// submission, or a call from outside the stream, waits for it.
fn boost_owner(rec: &Recording) {
    if let Some((slot, epoch)) = unpack_owner(rec.owner.load(Acquire)) {
        WORKER_SLOTS[slot].boost_if_epoch(epoch, false);
    }
}

/// Wakes `count` sleeping threads of ours.
fn wake_workers(count: usize) {
    if count > 1 {
        WORK.notify_all();
    } else if count == 1 {
        WORK.notify_one();
    }
}

/// Lists of ours no recording uses.
static BACKS: Mutex<Vec<usize>> = Mutex::new(Vec::new());

/// A title list's calls, handed over in chunks, and the list of ours they
/// are made on.
pub(crate) struct Recording {
    kind: u32,
    inner: Mutex<Inner>,
    /// Translated to its end.
    done: AtomicBool,
    /// A submission waits for it: set before the submission closes its list,
    /// and for good (a reset begins another recording).
    required: AtomicBool,
    /// Number of threads currently waiting on [`Self::moved`]; avoids calling
    /// `Condvar::notify_all()` on every chunk when no submitter is waiting.
    waiters: std::sync::atomic::AtomicU32,
    /// Mirror of `inner.back` for lock-free reads once created.
    back_ptr: std::sync::atomic::AtomicUsize,
    /// Told when chunks are translated and when it is done.
    moved: Condvar,
    abandoned: AtomicBool,
    /// Chunks handed over, and translated.
    handed: AtomicU64,
    translated: AtomicU64,
    /// Words handed over, and translated: how much of it is left
    /// ([`Self::remaining_work`]), for the order among the recordings a
    /// submission waits for.
    handed_words: AtomicU64,
    translated_words: AtomicU64,
    /// The thread of ours that translates it now ([`pack_owner`]; 0: none,
    /// or a title thread), for a waiter to raise ([`boost_owner`]).
    owner: AtomicU64,
}

#[derive(Default)]
struct Inner {
    chunks: VecDeque<Vec<u64>>,
    /// Streams translated (commands may name places in them until the end).
    kept: Vec<Vec<u64>>,
    /// COM objects (`This`) pinned via `AddRef` for the duration of this
    /// recording; released after `CLOSE` finishes translating or on `Drop`.
    refs: Vec<usize>,
    /// It is among [`READY`] or being translated.
    scheduled: bool,
    /// The list of ours (0: none yet).
    back: usize,
    /// Calls from outside the stream that wait for its chunks to be
    /// translated (a submission waits for its close only). Counted and
    /// looked at under this lock, as the chunks translated are.
    progress_waiters: usize,
    /// That list was closed by the stream.
    closed: bool,
}

impl Inner {
    /// Whether the end of a chunk is told ([`Recording::moved`]): to a call
    /// from outside the stream each one, to a submission the one that closed
    /// the list (`closed`). Told at each chunk, a submission would look
    /// through its lists again while they are all still being translated.
    fn needs_wake(&self, closed: bool, waiters: &std::sync::atomic::AtomicU32) -> bool {
        self.progress_waiters != 0 || (closed && waiters.load(Acquire) != 0)
    }
}

impl Recording {
    fn new(kind: u32) -> Self {
        Recording {
            kind,
            inner: Mutex::default(),
            done: AtomicBool::new(false),
            required: AtomicBool::new(false),
            waiters: std::sync::atomic::AtomicU32::new(0),
            back_ptr: std::sync::atomic::AtomicUsize::new(0),
            moved: Condvar::new(),
            abandoned: AtomicBool::new(false),
            handed: AtomicU64::new(0),
            translated: AtomicU64::new(0),
            handed_words: AtomicU64::new(0),
            translated_words: AtomicU64::new(0),
            owner: AtomicU64::new(0),
        }
    }

    /// Words handed over and not translated yet.
    #[inline]
    fn remaining_work(&self) -> u64 {
        self.handed_words.load(Relaxed).saturating_sub(self.translated_words.load(Relaxed))
    }

    fn done(&self) -> bool {
        self.done.load(Acquire)
    }

    /// The list of ours it went to (null: none yet).
    fn back(&self) -> This {
        let p = self.back_ptr.load(Acquire);
        if p != 0 {
            return p as This;
        }
        held(&self.inner).back as This
    }

    /// Takes it out of [`READY`] if no thread has taken it yet: the caller
    /// translates it ([`Self::run_guarded`]).
    fn claim(self: &Arc<Self>) -> bool {
        let mut ready = held(&READY);
        match ready.queue.iter().position(|r| Arc::ptr_eq(r, self)) {
            Some(i) => {
                ready.queue.remove(i);
                true
            }
            None => false,
        }
    }

    /// Waits until the chunks handed over so far are translated (and with
    /// `whole`, until it is done); translates it here if no thread of ours
    /// has taken it.
    fn wait(self: &Arc<Self>, whole: bool) {
        let target = self.handed.load(Acquire);
        loop {
            let finished = if whole { self.done() } else { self.translated.load(Acquire) >= target };
            if finished {
                return;
            }
            if self.claim() {
                self.run_guarded();
                continue;
            }
            // A thread of ours is on it: above normal while this one waits.
            boost_owner(self);
            let inner = held(&self.inner);
            let finished = if whole { self.done() } else { self.translated.load(Acquire) >= target };
            if finished {
                return;
            }
            // (Timed: a chunk handed after the check is told too, but a
            // claim of ours races the thread that takes it.)
            self.wait_for_change(inner, whole, std::time::Duration::from_millis(2));
        }
    }

    /// Waits to be told ([`Self::moved`]), `timeout` at most: of each chunk
    /// translated, or with `whole` of the close only ([`Inner::needs_wake`]).
    /// Whether it was told (it may have been told of something else).
    fn wait_for_change(&self, mut inner: std::sync::MutexGuard<'_, Inner>, whole: bool, timeout: std::time::Duration) -> bool {
        if !whole {
            inner.progress_waiters += 1;
        }
        self.waiters.fetch_add(1, AcqRel);
        let (mut inner, result) = self.moved.wait_timeout(inner, timeout).unwrap_or_else(|e| e.into_inner());
        self.waiters.fetch_sub(1, Release);
        if !whole {
            inner.progress_waiters -= 1;
        }
        !result.timed_out()
    }

    /// Translates what there is, on a thread that is not one of ours (it
    /// leaves the recording for no other).
    fn run_guarded(self: &Arc<Self>) {
        let _ = self.run_slice(None);
    }

    /// [`Self::run_inner`], for the thread of ours in `slot`, or for another
    /// thread.
    fn run_slice(self: &Arc<Self>, slot: Option<usize>) -> Option<Arc<Self>> {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.run_inner(slot.is_some(), slot)))
            .unwrap_or_else(|_| crate::host::fail(format_args!("a thread that translates lists panicked")))
    }

    #[cfg(test)]
    fn run(self: &Arc<Self>, worker: bool) -> Option<Arc<Self>> {
        self.run_inner(worker, None)
    }

    /// Translates what there is. A thread of ours (`worker`) leaves it at
    /// the end of a chunk if a submission waits for another recording and
    /// nobody for this one: the other, which it takes in its place, is
    /// returned ([`handoff`]). Combines recording the previous chunk's
    /// completion with popping the next chunk under a single `self.inner`
    /// lock.
    fn run_inner(self: &Arc<Self>, worker: bool, slot: Option<usize>) -> Option<Arc<Self>> {
        // The thread of ours it is on, for a waiter to raise it by, until
        // this returns.
        let active = slot.map(|s| (s, WORKER_SLOTS[s].begin_recording()));
        let _owner = active.map(|(s, epoch)| {
            let token = pack_owner(s, epoch);
            self.owner.store(token, Release);
            OwnerGuard { owner: &self.owner, worker: &WORKER_SLOTS[s], token }
        });
        let mut prev: Option<(Vec<u64>, bool)> = None;
        let mut back: This = std::ptr::null();
        loop {
            let (chunk, wake_done, need_back) = {
                let mut inner = held(&self.inner);
                if let Some((done_chunk, closed)) = prev.take() {
                    let done_words = done_chunk.len() as u64;
                    inner.kept.push(done_chunk);
                    self.translated_words.fetch_add(done_words, Release);
                    self.translated.fetch_add(1, Release);
                    let wake = inner.needs_wake(closed, &self.waiters);
                    if closed {
                        inner.closed = true;
                        let kept = std::mem::take(&mut inner.kept);
                        let next_chunk = inner.chunks.pop_front();
                        let refs = if next_chunk.is_none() {
                            inner.scheduled = false;
                            std::mem::take(&mut inner.refs)
                        } else {
                            Vec::new()
                        };
                        self.done.store(true, Release);
                        drop(inner);
                        // (Told first: a submission asleep does not wait for
                        // the streams' memory and the objects to be let go.)
                        if wake {
                            self.moved.notify_all();
                        }
                        give_back(kept);
                        if !refs.is_empty() {
                            release_refs(refs);
                        }
                        (next_chunk?, false, false)
                    } else {
                        if worker
                            && SUBMITTING.load(Acquire) != 0
                            && !self.required.load(Acquire)
                            && !inner.chunks.is_empty()
                            && !wake
                            && let Ok(mut ready) = READY.try_lock()
                            && let Some(next) = handoff(&mut ready.queue, self)
                        {
                            // One recording being translated for one that
                            // waited: as many are left to take as before.
                            #[cfg(test)]
                            {
                                HANDOFFS.fetch_add(1, Relaxed);
                            }
                            return Some(next);
                        }
                        let Some(next_chunk) = inner.chunks.pop_front() else {
                            inner.scheduled = false;
                            drop(inner);
                            if wake {
                                self.moved.notify_all();
                            }
                            return None;
                        };
                        (next_chunk, wake, false)
                    }
                } else {
                    let Some(chunk) = inner.chunks.pop_front() else {
                        inner.scheduled = false;
                        let wake = self.waiters.load(Acquire) != 0;
                        drop(inner);
                        if wake {
                            self.moved.notify_all();
                        }
                        return None;
                    };
                    back = inner.back as This;
                    (chunk, false, inner.back == 0)
                }
            };
            if wake_done {
                self.moved.notify_all();
            }
            // Made (or taken from those kept) outside the recording's lock: a
            // title thread that hands a chunk over, or a submission, does
            // not wait behind it.
            if need_back {
                let b = back_list(self.kind) as usize;
                self.back_ptr.store(b, Release);
                held(&self.inner).back = b;
                back = b as This;
            }
            // A submission waits for it (it may have come since the last
            // chunk): above normal, until this thread is on a recording
            // nobody waits for ([`work`]).
            if let Some((s, epoch)) = active
                && !WORKER_SLOTS[s].is_boosted()
                && self.required.load(Acquire)
                && SUBMITTING.load(Acquire) != 0
            {
                WORKER_SLOTS[s].boost_if_epoch(epoch, true);
            }
            // (A global table is read under [`reading`], at each draw.)
            let (_calls, closed) = translate(back, &chunk, &self.abandoned);
            prev = Some((chunk, closed));
        }
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        let inner = self.inner.get_mut().unwrap_or_else(|e| e.into_inner());
        give_back(inner.chunks.drain(..).chain(std::mem::take(&mut inner.kept)).collect());
        if inner.back != 0 {
            if !inner.closed {
                // Left in the middle.
                super::close(inner.back as This);
            }
            const BACKS_MOST: usize = 256;
            let keep = {
                let mut backs = held(&BACKS);
                (backs.len() < BACKS_MOST).then(|| backs.push(inner.back)).is_some()
            };
            if !keep {
                // SAFETY: `back_list` made it with `Box::into_raw`; nobody uses it.
                unsafe { drop(Box::from_raw(inner.back as *mut List)) };
            }
        }
        let refs = std::mem::take(&mut inner.refs);
        if !refs.is_empty() {
            release_refs(refs);
        }
    }
}

/// A list of ours, closed (opened by its stream's first call, a reset).
fn back_list(kind: u32) -> This {
    if let Some(back) = held(&BACKS).pop() {
        // SAFETY: a list of ours nobody uses.
        unsafe { (*(back as *mut List)).kind = kind };
        return back as This;
    }
    Box::into_raw(super::back_list_boxed(kind)).cast_const().cast()
}

thread_local! {
    /// This thread is one of ours that translates.
    static TRANSLATOR: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn threads() -> usize {
    if let Ok(raw) = std::env::var("LARP_THIN_THREADS")
        && let Ok(n) = raw.trim().parse::<usize>()
        && n >= 1
    {
        return n.min(MOST_THREADS);
    }
    let cpus = std::thread::available_parallelism().map_or(8, |n| n.get());
    // Empirical 6C/12T A/B benchmark (Ryzen 6C/12T city pure-CPU): 6 translators
    // hit 43.00 median FPS (23.30 ms, cpu_med 6.00 ms) vs 40.80 FPS with 10
    // (+2.20 FPS / +5.4%) because 10 translators oversubscribe 6 physical cores
    // alongside the Xbox title threads. Half logical cores (6 on 12T, 8 on 16T+)
    // keeps both title and translator threads off each other's cores.
    (cpus / 2).clamp(2, 8)
}

/// The tests end the threads they start ([`work`]).
#[cfg(test)]
static WORKERS_STOP: AtomicBool = AtomicBool::new(false);
/// Recordings threads of ours left for one a submission waited for, and
/// the times one was raised above normal priority and put back, by the
/// system's own calls.
#[cfg(test)]
static HANDOFFS: AtomicU64 = AtomicU64::new(0);
#[cfg(test)]
static RAISED: AtomicU64 = AtomicU64::new(0);
#[cfg(test)]
static PUT_BACK: AtomicU64 = AtomicU64::new(0);

/// What the thread of ours in `slot` does, for good: takes a recording
/// ([`take_ready`]), translates it, and the one it left it for
/// ([`handoff`]), then sleeps until there is another.
fn work(slot: usize) {
    loop {
        let mut recording = {
            let mut ready = held(&READY);
            // Nothing to take and above normal still: back to normal before
            // it sleeps (outside the queue's lock; the queue is looked at
            // again after).
            if ready.queue.is_empty() && WORKER_SLOTS[slot].is_boosted() {
                drop(ready);
                WORKER_SLOTS[slot].ensure_normal();
                ready = held(&READY);
            }
            loop {
                #[cfg(test)]
                {
                    if WORKERS_STOP.load(Acquire) {
                        return;
                    }
                }
                if let Some(r) = take_ready(&mut ready.queue, SUBMITTING.load(Acquire) != 0) {
                    break r;
                }
                ready.idle += 1;
                ready = WORK.wait(ready).unwrap_or_else(|e| e.into_inner());
                ready.idle -= 1;
            }
        };
        loop {
            // Above normal only for a recording a submission waits for.
            if WORKER_SLOTS[slot].is_boosted()
                && (!recording.required.load(Acquire) || SUBMITTING.load(Acquire) == 0)
            {
                WORKER_SLOTS[slot].ensure_normal();
            }
            match recording.run_slice(Some(slot)) {
                Some(next) => recording = next,
                None => break,
            }
        }
    }
}

fn start() {
    let n = threads();
    for i in 0..n {
        let worker = move || {
            TRANSLATOR.set(true);
            let slot = i.min(MOST_THREADS - 1);
            SHARD.set(slot);
            WORKER_SLOTS[slot].register_current_thread();
            work(slot);
        };
        if let Err(e) = std::thread::Builder::new().name(format!("larp-list-{i}")).spawn(worker) {
            tracing::warn!(error = %e, "deferred lists: a thread less to translate them");
        }
    }
    tracing::info!(
        threads = n,
        auto = AUTO.get().copied().unwrap_or(false),
        order = "submission-first",
        priority = "on-demand",
        "deferred lists: list calls are written down and translated by threads of ours (on by default; \
         LARP_DEFER_LISTS=0 records them directly, auto tries both ways)"
    );
}

/// The front of a title list whose calls are written down.
fn front<'a>(this: This) -> &'a mut Front {
    // SAFETY: the title passes one of our lists; a list is recorded by one
    // thread at a time.
    unsafe { &mut (*this.cast_mut().cast::<List>()).thin }
}

/// Whether `this` is a title list whose calls are written down.
pub(crate) fn is_front(this: This) -> bool {
    if this.is_null() {
        return false;
    }
    // SAFETY: an object whose first field is its function table.
    let table = unsafe { this.cast::<*const ()>().read() };
    table == super::THIN_FUNCTIONS.0.as_ptr().cast() || table == super::NEWER_THIN_FUNCTIONS.0.as_ptr().cast()
}

/// The list of ours to use for `this` now, for a call made outside the
/// stream (a method not written down, an upscaler's or a ray tracing
/// build's recording): what was handed over before is translated first, so
/// the call takes its place in order. `this` itself if it is not a title
/// list written down; null if it has no recording.
pub(crate) fn for_external(this: This) -> This {
    if !is_front(this) {
        return this;
    }
    let front = front(this);
    front.hand_over();
    let Some(recording) = front.recording.clone() else {
        return std::ptr::null();
    };
    recording.wait(false);
    recording.back()
}

/// The list a submission of `this` will name in its place ([`submitted`]):
/// the list of ours of its recording so far (no wait), else `this`.
pub(crate) fn submitted_as(this: This) -> This {
    if !is_front(this) {
        return this;
    }
    match &front(this).recording {
        Some(recording) => recording.back(),
        None => this,
    }
}

/// The recordings of a submission that still wait for a thread go to the
/// front of `queue`, the one with the most words left first (`pending` is
/// put in that order; only the order of translation changes, never the
/// submission's). The first of them is the caller's to translate; with it,
/// how many sleeping threads of ours there is one of the others for.
fn promote_pending(pending: &mut [Arc<Recording>], queue: &Mutex<ReadyQueue>) -> (Option<Arc<Recording>>, usize) {
    if pending.len() > 1 {
        // (Each key read once: threads of ours go on while it sorts.)
        pending.sort_by_cached_key(|r| std::cmp::Reverse(r.remaining_work()));
    }
    let mut ready = held(queue);
    if ready.queue.is_empty() {
        return (None, 0);
    }
    let mut promoted: Vec<Arc<Recording>> = Vec::new();
    for rec in pending.iter() {
        if !rec.done()
            && let Some(pos) = ready.queue.iter().position(|r| Arc::ptr_eq(r, rec))
            && let Some(r) = ready.queue.remove(pos)
        {
            promoted.push(r);
        }
    }
    let mut ordered = promoted.into_iter();
    let first = ordered.next();
    let others = ordered.len();
    for r in ordered.rev() {
        ready.queue.push_front(r);
    }
    (first, others.min(ready.idle))
}

/// The lists of ours for the title lists of a submission, in order, each
/// translated to its end (lists not written down as they are).
///
/// Batch-aware submission drain (VODKA Wave 8 and 0.7.3): marks every
/// recording of the batch as waited for before it closes any list, so
/// threads of ours take them before the lists of the next frame
/// ([`take_ready`], [`handoff`]) and run above normal while they do
/// ([`WorkerSlot`]); promotes the ones still queued to the front of
/// [`READY`], the largest first, and lets the submitting thread steal &
/// translate any queued recording in the batch before ever sleeping on a
/// condvar.
pub(crate) fn submitted(lists: &[This]) -> Vec<This> {
    let mut out = Vec::with_capacity(lists.len());
    let mut slots: Vec<Option<Arc<Recording>>> = Vec::with_capacity(lists.len());
    let mut pending: Vec<Arc<Recording>> = Vec::new();
    // While it lives, threads of ours take the marked recordings first.
    let mut waiting: Option<Submission> = None;
    // Marked before any list is closed: a thread of ours that wakes, or
    // comes to the end of a chunk, while the lists are closed below sees the
    // whole batch (also a long recording near its end).
    if lists.len() > 1 {
        for &l in lists {
            if is_front(l)
                && let Some(r) = &front(l).recording
                && !r.done()
            {
                waiting.get_or_insert_with(Submission::begin);
                r.required.store(true, Release);
            }
        }
    }
    for &l in lists {
        if !is_front(l) {
            out.push(l);
            slots.push(None);
            continue;
        }
        let front = front(l);
        // (Before the close: its last chunk goes to the front of the queue.)
        if let Some(r) = &front.recording
            && !r.done()
        {
            waiting.get_or_insert_with(Submission::begin);
            r.required.store(true, Release);
        }
        front.close();
        front.submitted = true;
        if let Some(recording) = front.recording.clone() {
            if !recording.done() {
                pending.push(recording.clone());
            }
            out.push(std::ptr::null());
            slots.push(Some(recording));
        }
    }
    if !pending.is_empty() {
        // The threads of ours already on a recording of this batch: above
        // normal from now, beside what this thread translates itself.
        for rec in &pending {
            boost_owner(rec);
        }
        // Promote every queued recording in this blocking submission to the
        // front of `READY` (the largest first) and immediately claim one for
        // this thread if available.
        let (first, wake) = promote_pending(&mut pending, &READY);
        wake_workers(wake);
        if let Some(rec) = first {
            rec.run_guarded();
        }
        // Drain all remaining incomplete recordings: prefer stealing any
        // queued item in this batch over sleeping on an in-flight item.
        let mut check_ready = true;
        loop {
            pending.retain(|r| !r.done());
            if pending.is_empty() {
                break;
            }
            if check_ready {
                let claimed = {
                    let mut ready = held(&READY);
                    let mut found = None;
                    for rec in &pending {
                        if let Some(pos) = ready.queue.iter().position(|r| Arc::ptr_eq(r, rec)) {
                            found = ready.queue.remove(pos);
                            break;
                        }
                    }
                    found
                };
                if let Some(rec) = claimed {
                    rec.run_guarded();
                    continue;
                }
                // All remaining recordings are closed and being translated,
                // and none comes back to the queue: a thread of ours leaves
                // only a recording no submission waits for ([`handoff`]). The
                // queue is looked through again only after a wait that ran
                // out.
                check_ready = false;
            }
            for rec in &pending {
                boost_owner(rec);
            }
            // Wait on the first (the largest) one, until it is closed.
            let target = &pending[0];
            let inner = held(&target.inner);
            if !target.done() && !target.wait_for_change(inner, true, std::time::Duration::from_millis(5)) {
                check_ready = true;
            }
        }
    }
    drop(waiting);
    let mut final_out = Vec::with_capacity(out.len());
    for (i, slot) in slots.into_iter().enumerate() {
        match slot {
            None => final_out.push(out[i]),
            Some(recording) => {
                let back = recording.back();
                if !back.is_null() {
                    final_out.push(back);
                }
            }
        }
    }
    final_out
}

/// Before the title rewrites a global block's table (once a frame): while the
/// returned guard lives, each persistent table this thread writes is kept from
/// the draws being translated, from its first write on ([`table_writing`]).
/// The caller lets one rewrite run at a time (the front end's lock): a rewrite
/// takes tables' locks in the order it writes them. (Waiting first for
/// everything handed over to be translated cost the title's threads ~119 ms a
/// frame at a heavy spot.)
pub(crate) fn drain() -> Option<Rewriting> {
    on().then(Rewriting::begin)
}

/// The title's persistent tables: 62 global blocks, two frame halves each. A
/// set of them is a `u128`; more tables would share locks.
const TABLES: usize = 128;

/// Per persistent table, a lock per translating thread (and one for the
/// others), each on its own cache line: a draw being translated reads a table
/// under its thread's ([`reading`]); a rewrite takes them all. With one lock
/// for all tables every draw stayed out of any rewrite: in a trace of a heavy
/// spot, seven or eight of eight translating threads stood at it a quarter of
/// the time a submission waited for them. A draw holds one table's lock at a
/// time and waits for no other, so a rewrite may take them in any order.
#[repr(align(64))]
struct Shard(std::sync::RwLock<()>);
const SHARDS: usize = MOST_THREADS + 1;
static LOCKS: [[Shard; SHARDS]; TABLES] = [const { [const { Shard(std::sync::RwLock::new(())) }; SHARDS] }; TABLES];

/// The locks a table has in use: one for each translating thread and one for
/// the others.
fn lanes() -> usize {
    static LANES: OnceLock<usize> = OnceLock::new();
    *LANES.get_or_init(|| threads().min(MOST_THREADS) + 1)
}

thread_local! {
    /// This thread's lock of each table.
    static SHARD: std::cell::Cell<usize> = const { std::cell::Cell::new(MOST_THREADS) };
    /// A rewrite is under way on this thread (what it hands over then goes to
    /// threads of ours, whatever [`adapt`] says), the tables it has locked,
    /// and their locks.
    static REWRITING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static LOCKED: std::cell::Cell<u128> = const { std::cell::Cell::new(0) };
    static HELD: std::cell::RefCell<Vec<std::sync::RwLockWriteGuard<'static, ()>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// A rewrite of a global table under way on this thread (not `Send`: the locks
/// it takes are the thread's).
pub(crate) struct Rewriting(std::marker::PhantomData<*const ()>);

impl Rewriting {
    fn begin() -> Self {
        REWRITING.set(true);
        Rewriting(std::marker::PhantomData)
    }
}

impl Drop for Rewriting {
    fn drop(&mut self) {
        REWRITING.set(false);
        LOCKED.set(0);
        HELD.with_borrow_mut(Vec::clear);
    }
}

/// Whether this thread is rewriting a global table.
pub(crate) fn rewriting() -> bool {
    REWRITING.get()
}

/// Persistent table `i` is about to be written on this thread: in a rewrite,
/// no draw reads it until the rewrite ends.
pub(crate) fn table_writing(i: u32) {
    if i as usize >= TABLES {
        // Tables past the locks' count share them (more waiting, no lock missed): said once.
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| tracing::info!(table = i, locks = TABLES, "deferred lists: a table past the lock count; it shares a lock"));
    }
    let table = i as usize % TABLES;
    if !REWRITING.get() || LOCKED.get() >> table & 1 != 0 {
        return;
    }
    HELD.with_borrow_mut(|held| {
        held.extend(LOCKS[table][..lanes()].iter().map(|s| s.0.write().unwrap_or_else(|e| e.into_inner())));
    });
    LOCKED.set(LOCKED.get() | 1 << table);
}

/// Around a draw's reading of persistent table `i` (`crate::draw`), with
/// calls written down: not while it is rewritten.
pub(crate) fn reading(i: u32) -> Option<std::sync::RwLockReadGuard<'static, ()>> {
    if !on() {
        return None;
    }
    let lane = SHARD.get().min(lanes() - 1);
    Some(LOCKS[i as usize % TABLES][lane].0.read().unwrap_or_else(|e| e.into_inner()))
}

// ---------------------------------------------------------------------------
// The words of a call.

/// An argument as a word.
trait Word: Copy {
    fn word(self) -> u64;
    fn unword(w: u64) -> Self;
    /// Retain any COM object pointer carried by this argument.
    #[inline]
    fn retain(self, _front: &mut Front) {}
}
macro_rules! words {
    ($($t:ty),*) => { $(impl Word for $t {
        #[inline]
        fn word(self) -> u64 { self as u64 }
        #[inline]
        fn unword(w: u64) -> Self { w as $t }
    })* };
}
words!(u8, u32, i32, u64);
impl Word for This {
    #[inline]
    fn word(self) -> u64 {
        self as u64
    }
    #[inline]
    fn unword(w: u64) -> Self {
        w as This
    }
    #[inline]
    fn retain(self, front: &mut Front) {
        front.retain(self);
    }
}
impl Word for f32 {
    #[inline]
    fn word(self) -> u64 {
        u64::from(self.to_bits())
    }
    #[inline]
    fn unword(w: u64) -> Self {
        f32::from_bits(w as u32)
    }
}

/// The methods whose arguments are all plain values: the one the title
/// calls, and the call made of it later.
macro_rules! plain {
    ($($op:ident $name:ident = $was:path, ($($a:ident: $t:ty),*);)*) => {
        #[allow(clippy::upper_case_acronyms, non_camel_case_types)]
        #[repr(u64)]
        enum Plain { $($op),* , END }
        $(extern "system" fn $name(this: This $(, $a: $t)*) {
            let f = front(this);
            $(Word::retain($a, f);)*
            f.put(Plain::$op as u64, &[$(Word::word($a)),*]);
        })*
        /// Whether `op` was one of them; made on `list`.
        #[inline]
        fn run_plain(op: u64, list: This, w: &[u64]) -> bool {
            match op {
                $(n if n == Plain::$op as u64 => {
                    let mut words = w.iter();
                    $(let $a: $t = Word::unword(words.next().copied().unwrap_or(0));)*
                    let _ = words;
                    let _ = $was(list $(, $a)*);
                })*
                _ => return false,
            }
            true
        }
    };
}

plain! {
    TOPOLOGY topology = state::topology, (v: u32);
    STENCIL_REF stencil_ref = state::stencil_ref, (v: u32);
    DEPTH_BOUNDS depth_bounds = state::depth_bounds, (min: f32, max: f32);
    QUAD_MASK quad_mask = state::quad_mask, (mask: u64);
    COMPUTE_CONSTANT compute_constant = state::compute_constant, (slot: u32, value: u32, offset: u32);
    GRAPHICS_CONSTANT graphics_constant = state::graphics_constant, (slot: u32, value: u32, offset: u32);
    COMPUTE_VIEW compute_view = state::compute_view, (slot: u32, address: u64);
    GRAPHICS_VIEW graphics_view = state::graphics_view, (slot: u32, address: u64);
    SET_PIPELINE set_pipeline = super::set_pipeline, (pipeline: This);
    DRAW draw = state::draw, (vertices: u32, instances: u32, first: u32, first_instance: u32);
    DRAW_INDEXED draw_indexed = state::draw_indexed, (indices: u32, instances: u32, first: u32, base: i32, first_instance: u32);
    DISPATCH dispatch = state::dispatch, (x: u32, y: u32, z: u32);
    DISPATCH_X dispatch_x = super::dispatch_x, (x: u32, y: u32, z: u32, flags: u32);
    DISPATCH_MESH dispatch_mesh = state::dispatch_mesh, (x: u32, y: u32, z: u32);
    DISPATCH_MESH_X dispatch_mesh_x = state::dispatch_mesh_x, (x: u32, flags: u64, indirect: u64, payload: u64);
    COPY_BUFFER copy_buffer_region = super::copy_buffer_region, (dst: This, dst_offset: u64, src: This, src_offset: u64, len: u64);
    COPY_RESOURCE copy_resource = super::copy_resource, (dst: This, src: This);
    COPY_RESOURCE_X copy_resource_x = super::copy_resource_x, (dst: This, src: This, flags: u32);
    COPY_MEMORY copy_memory = super::copy_memory, (dst: u64, src: u64, len: u64, flags: u32);
    RESOLVE resolve = super::resolve, (dst: This, dst_sub: u32, src: This, src_sub: u32, format: u32);
    BEGIN_QUERY begin_query = super::begin_query, (heap: This, kind: u32, index: u32);
    END_QUERY end_query = super::end_query, (heap: This, kind: u32, index: u32);
    RESOLVE_QUERIES resolve_queries = super::resolve_queries, (heap: This, kind: u32, first: u32, count: u32, buffer: This, offset: u64);
    EXECUTE_INDIRECT execute_indirect = super::execute_indirect, (signature: This, max: u32, arguments: This, offset: u64, count: This, count_offset: u64);
    WRITE32 write32 = super::write32, (address: u64, value: u32, flush: u32, flags: u32);
    WRITE64 write64 = super::write64, (address: u64, value: u64, flush: u32, flags: u32);
    WAIT_VALUE wait_value = super::wait_value, (address: u64, comparison: u32, reference: u32, mask: u32, flags: u32);
    WAIT_VALUE64 wait_value64 = super::wait_value64, (address: u64, comparison: u32, reference: u64, flags: u32);
    SYNC_CACHE sync_cache = super::sync_cache, (flags: u32, control: u32, address: u64, size: u64);
    SYNC_WAIT sync_wait = super::sync_wait, (flags: u32, control: u32, address: u64, size: u64);
}

const fn after(n: u64) -> u64 {
    Plain::END as u64 + n
}
const RESET: u64 = after(0);
const CLOSE: u64 = after(1);
const UPLOAD: u64 = after(2);
const BARRIER: u64 = after(3);
const BARRIER_GROUPS: u64 = after(4);
const VIEWPORTS: u64 = after(5);
const SCISSORS: u64 = after(6);
const BLEND_FACTOR: u64 = after(7);
const HEAPS: u64 = after(8);
const COMPUTE_CONSTANTS: u64 = after(9);
const GRAPHICS_CONSTANTS: u64 = after(10);
const INDEX_BUFFER: u64 = after(11);
const VERTEX_BUFFERS: u64 = after(12);
const TARGETS: u64 = after(13);
const CLEAR_RTV: u64 = after(14);
const CLEAR_DSV: u64 = after(15);
const COPY_TEXTURE: u64 = after(16);
const TABLE: u64 = after(17);
const ROOT_VIEW: u64 = after(18);
// after(19) .. after(21): UAV clears and discards, recorded where the list has them (not in this line:
// its list table leaves those methods unimplemented, so they are not written down).

/// The bytes of `count` things at `items` (none if null).
fn bytes_of<'a, T>(items: *const T, count: usize) -> &'a [u8] {
    if items.is_null() || count == 0 {
        return &[];
    }
    // SAFETY: the title passes `count` items.
    unsafe { std::slice::from_raw_parts(items.cast(), count * size_of::<T>()) }
}

/// Where the things are in a stream (null for none).
fn at<T>(w: &[u64], from: usize, count: usize) -> *const T {
    if count == 0 || from >= w.len() { std::ptr::null() } else { w[from..].as_ptr().cast() }
}

/// [`at`] where an empty array is not null.
fn at_or<T>(w: &[u64], from: usize) -> *const T {
    // SAFETY: at most one past the end.
    unsafe { w.as_ptr().add(from.min(w.len())).cast() }
}

/// A render target or depth view's record: as large as `RtvRecord` (the
/// title's view slots are 128 bytes apart).
const RECORD: usize = size_of::<crate::descriptor::RtvRecord>().div_ceil(8);
fn record(handle: u64) -> [u64; RECORD] {
    let mut words = [0u64; RECORD];
    if handle != 0 {
        // SAFETY: a view slot the title passes (larger than a record).
        unsafe {
            std::ptr::copy_nonoverlapping(
                handle as *const u8,
                words.as_mut_ptr().cast(),
                size_of::<crate::descriptor::RtvRecord>(),
            )
        };
    }
    words
}

// ---------------------------------------------------------------------------
// The methods that write their calls down.

extern "system" fn list_close(this: This) -> HRESULT {
    front(this).close();
    S_OK
}
extern "system" fn list_reset(this: This, allocator: This, pipeline: This) -> HRESULT {
    if allocator.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: the title passes one of our lists.
    let kind = unsafe { (*this.cast::<List>()).kind };
    front(this).begin(kind, pipeline);
    S_OK
}
extern "system" fn list_reset_x(this: This, allocator: This, pipeline: This, _flags: u32) -> HRESULT {
    list_reset(this, allocator, pipeline)
}

/// A block handed out by [`allocate_upload`]: ours until the list of ours
/// takes it (its stream's `UPLOAD`).
struct Upload(Vec<u8>, u64, u64);

/// As [`super::allocate_upload`]: the block is made now (the title writes
/// it at once); the list of ours keeps it and its state is told its range
/// in order.
extern "system" fn allocate_upload(this: This, size: u32, alignment: u32) -> *mut u8 {
    let (size, align) = (u64::from(size), (alignment as usize).max(16));
    let Some(len) = usize::try_from(size).ok().and_then(|s| s.checked_add(align)) else {
        return std::ptr::null_mut();
    };
    if this.is_null() || !align.is_power_of_two() {
        return std::ptr::null_mut();
    }
    let f = front(this);
    let mut block = vec![0u8; len];
    let start = block.as_mut_ptr();
    // SAFETY: the offset is below `align`, so `size` bytes fit after it.
    let place = unsafe { start.add(start.align_offset(align)) };
    if f.closed || f.recording.is_none() {
        // Not null: without the deferral a block is handed out whatever the
        // list's state, and the title reads through what it is given.
        f.unrecorded.push(block);
        return place;
    }
    // (Moving the vector keeps its heap block where it is.)
    let upload = Box::new(Upload(block, place as u64, size));
    f.put(UPLOAD, &[Box::into_raw(upload) as u64]);
    place
}

extern "system" fn barrier(this: This, count: u32, barriers: *const Barrier) -> u32 {
    if !barriers.is_null() {
        let f = front(this);
        // SAFETY: the title passes `count` barriers.
        let slice = unsafe { std::slice::from_raw_parts(barriers, count as usize) };
        for b in slice {
            f.retain(b.first);
            if b.kind == 1 {
                f.retain(b.second as This);
            }
        }
        f.put_with(BARRIER, &[u64::from(count)], &[bytes_of(barriers, count as usize)]);
    }
    0
}

/// `D3D12_BARRIER_GROUP` as the title builds it (`crate::barriers`): its
/// records' size by kind (global, texture, buffer).
#[repr(C)]
#[derive(Clone, Copy)]
struct Group {
    kind: u32,
    count: u32,
    records: *const u8,
}
const _: () = assert!(size_of::<Group>() == 16);
fn group_record_size(kind: u32) -> Option<usize> {
    match kind {
        0 => Some(16),
        1 => Some(64),
        2 => Some(40),
        _ => None,
    }
}
/// The most groups and records a call has (as `crate::barriers` reads them).
const MOST_GROUPS: u32 = 256;
const MOST_RECORDS: u32 = 1024;

/// The groups and their records copied: `(count, carried)`, then per group
/// its kind and count, then the records. Not carried (a group of a kind
/// unknown, too many): null groups, which `crate::barriers` takes as a full
/// barrier.
extern "system" fn barrier_groups(this: This, count: u32, groups: *const u8) {
    let carried = !groups.is_null() && count > 0 && count <= MOST_GROUPS && {
        // SAFETY: the title passes `count` groups.
        let gs = unsafe { std::slice::from_raw_parts(groups.cast::<Group>(), count as usize) };
        gs.iter().all(|g| {
            group_record_size(g.kind).is_some() && (g.count == 0 || (!g.records.is_null() && g.count <= MOST_RECORDS))
        })
    };
    if !carried {
        front(this).put(BARRIER_GROUPS, &[u64::from(count), 0]);
        return;
    }
    // SAFETY: as above.
    let gs = unsafe { std::slice::from_raw_parts(groups.cast::<Group>(), count as usize) };
    let f = front(this);
    let mut heads: Vec<u64> = Vec::with_capacity(gs.len());
    let mut blobs: Vec<&[u8]> = Vec::with_capacity(gs.len());
    for g in gs {
        heads.push(u64::from(g.kind) | u64::from(g.count) << 32);
        let size = group_record_size(g.kind).unwrap_or(0);
        let bytes = bytes_of(g.records, size * g.count as usize);
        // Retain every `ID3D12Resource*` referenced by texture (offset 24, stride 64)
        // or buffer (offset 16, stride 40) barrier records.
        let res_off = match g.kind {
            1 => Some(24usize),
            2 => Some(16usize),
            _ => None,
        };
        if let Some(off) = res_off
            && size >= off + size_of::<usize>()
        {
            for rec in bytes.chunks_exact(size) {
                let raw = usize::from_ne_bytes(rec[off..off + size_of::<usize>()].try_into().unwrap());
                f.retain(raw as This);
            }
        }
        blobs.push(bytes);
    }
    let mut args = vec![u64::from(count), 1];
    args.extend_from_slice(&heads);
    f.put_with(BARRIER_GROUPS, &args, &blobs);
}

extern "system" fn viewports(this: This, count: u32, items: *const D3D12_VIEWPORT) {
    let count = if items.is_null() { 0 } else { count };
    front(this).put_with(VIEWPORTS, &[u64::from(count)], &[bytes_of(items, count as usize)]);
}
extern "system" fn scissors(this: This, count: u32, items: *const RECT) {
    let count = if items.is_null() { 0 } else { count };
    front(this).put_with(SCISSORS, &[u64::from(count)], &[bytes_of(items, count as usize)]);
}
extern "system" fn blend_factor(this: This, factor: *const [f32; 4]) {
    let given = !factor.is_null();
    front(this).put_with(BLEND_FACTOR, &[u64::from(given)], &[bytes_of(factor, usize::from(given))]);
}
extern "system" fn heaps(this: This, count: u32, items: *const This) {
    let count = if items.is_null() { 0 } else { count };
    let f = front(this);
    if count > 0 {
        // SAFETY: the title passes `count` descriptor heap pointers.
        for &heap in unsafe { std::slice::from_raw_parts(items, count as usize) } {
            f.retain(heap);
        }
    }
    f.put_with(HEAPS, &[u64::from(count)], &[bytes_of(items, count as usize)]);
}
fn constants(this: This, op: u64, slot: u32, count: u32, values: *const u32, offset: u32) {
    let count = if values.is_null() { 0 } else { count };
    front(this).put_with(
        op,
        &[u64::from(slot) | u64::from(offset) << 32, u64::from(count)],
        &[bytes_of(values, count as usize)],
    );
}
extern "system" fn compute_constants(this: This, slot: u32, count: u32, values: *const u32, offset: u32) {
    constants(this, COMPUTE_CONSTANTS, slot, count, values, offset);
}
extern "system" fn graphics_constants(this: This, slot: u32, count: u32, values: *const u32, offset: u32) {
    constants(this, GRAPHICS_CONSTANTS, slot, count, values, offset);
}

/// A table bound: with the layout of the fill this thread made just before
/// (`crate::tablefill::noted`, taken now: it is this thread's).
fn bind_table(this: This, compute: bool, slot: u32, handle: u64) {
    let noted = crate::tablefill::noted(handle);
    front(this).put(
        TABLE,
        &[u64::from(compute) | u64::from(noted.is_some()) << 1 | u64::from(slot) << 32, handle, noted.unwrap_or(0)],
    );
}
extern "system" fn compute_table(this: This, slot: u32, handle: u64) {
    bind_table(this, true, slot, handle);
}
extern "system" fn graphics_table(this: This, slot: u32, handle: u64) {
    bind_table(this, false, slot, handle);
}

/// A root shader resource or unordered access view: with the size the
/// engine's setter stored on this thread (`crate::rootsize`, taken now).
fn root_view(this: This, compute: bool, uav: bool, slot: u32, address: u64) {
    let size = state::root_size(compute, uav, slot, address);
    front(this).put(ROOT_VIEW, &[u64::from(compute) | u64::from(slot) << 32, address, size]);
}
extern "system" fn compute_srv(this: This, slot: u32, address: u64) {
    root_view(this, true, false, slot, address);
}
extern "system" fn graphics_srv(this: This, slot: u32, address: u64) {
    root_view(this, false, false, slot, address);
}
extern "system" fn compute_uav(this: This, slot: u32, address: u64) {
    root_view(this, true, true, slot, address);
}
extern "system" fn graphics_uav(this: This, slot: u32, address: u64) {
    root_view(this, false, true, slot, address);
}

extern "system" fn index_buffer(this: This, view: *const IndexView) {
    let given = !view.is_null();
    front(this).put_with(INDEX_BUFFER, &[u64::from(given)], &[bytes_of(view, usize::from(given))]);
}
extern "system" fn vertex_buffers(this: This, start: u32, count: u32, views: *const VertexView) {
    let given = !views.is_null();
    front(this).put_with(
        VERTEX_BUFFERS,
        &[u64::from(start) | u64::from(count) << 32, u64::from(given)],
        &[bytes_of(views, if given { count as usize } else { 0 })],
    );
}
extern "system" fn targets(this: This, count: u32, handles: *const u64, one_range: i32, depth: *const u64) {
    let count = if handles.is_null() { 0 } else { (count as usize).min(8) };
    // SAFETY: the title passes a handle or null.
    let depth = unsafe { depth.as_ref() }.copied().unwrap_or(0);
    let mut records = [0u64; RECORD * 9];
    let mut present = 0u64;
    for i in 0..count {
        // SAFETY: the title passes `count` handles, or the first of a range
        // of views 128 bytes apart.
        let handle = unsafe { if one_range != 0 { *handles + 128 * i as u64 } else { *handles.add(i) } };
        present |= u64::from(handle != 0) << i;
        records[i * RECORD..(i + 1) * RECORD].copy_from_slice(&record(handle));
    }
    records[count * RECORD..(count + 1) * RECORD].copy_from_slice(&record(depth));
    let records = &records[..(count + 1) * RECORD];
    let f = front(this);
    for i in 0..count {
        if present >> i & 1 != 0 {
            // SAFETY: as above.
            let handle = unsafe { if one_range != 0 { *handles + 128 * i as u64 } else { *handles.add(i) } };
            f.retain_view(handle, false);
        }
    }
    if depth != 0 {
        f.retain_view(depth, true);
    }
    f.put_with(
        TARGETS,
        &[count as u64, present, u64::from(depth != 0)],
        &[bytes_of(records.as_ptr(), records.len())],
    );
}
extern "system" fn clear_rtv(this: This, handle: u64, color: *const [f32; 4], count: u32, rects: *const Rect) {
    if handle == 0 || color.is_null() {
        return;
    }
    let count = if rects.is_null() { 0 } else { count };
    let view = record(handle);
    let f = front(this);
    f.retain_view(handle, false);
    f.put_with(
        CLEAR_RTV,
        &[u64::from(count)],
        &[bytes_of(view.as_ptr(), RECORD), bytes_of(color, 1), bytes_of(rects, count as usize)],
    );
}
extern "system" fn clear_dsv(
    this: This,
    handle: u64,
    flags: u32,
    depth: f32,
    stencil: u8,
    count: u32,
    rects: *const Rect,
) {
    if handle == 0 {
        return;
    }
    let count = if rects.is_null() { 0 } else { count };
    let view = record(handle);
    let f = front(this);
    f.retain_view(handle, true);
    f.put_with(
        CLEAR_DSV,
        &[u64::from(count), u64::from(flags) | u64::from(stencil) << 32, Word::word(depth)],
        &[bytes_of(view.as_ptr(), RECORD), bytes_of(rects, count as usize)],
    );
}
extern "system" fn copy_texture_region(
    this: This,
    dst: *const CopyLocation,
    x: u32,
    y: u32,
    z: u32,
    src: *const CopyLocation,
    source_box: *const [u32; 6],
) {
    if dst.is_null() || src.is_null() {
        return;
    }
    let f = front(this);
    // SAFETY: checked non-null; the title passes copy locations.
    unsafe {
        f.retain((*dst).resource);
        f.retain((*src).resource);
    }
    let boxed = !source_box.is_null();
    f.put_with(
        COPY_TEXTURE,
        &[u64::from(x) | u64::from(y) << 32, u64::from(z) | u64::from(boxed) << 32],
        &[bytes_of(dst, 1), bytes_of(src, 1), bytes_of(source_box, usize::from(boxed))],
    );
}
#[allow(clippy::too_many_arguments)] // the method's own arguments
extern "system" fn copy_texture_region_x(
    this: This,
    dst: *const CopyLocation,
    x: u32,
    y: u32,
    z: u32,
    src: *const CopyLocation,
    source_box: *const [u32; 6],
    _flags: u32,
) {
    copy_texture_region(this, dst, x, y, z, src, source_box);
}

// ---------------------------------------------------------------------------
// The calls made of the words.

/// Makes the calls of a stream on `list`: how many, and whether the last
/// one closed it. A recording let go of passes its calls over (all but
/// its reset and close, and the upload blocks it took).
fn translate(list: This, stream: &[u64], abandoned: &AtomicBool) -> (u64, bool) {
    let (mut i, mut calls, mut closed) = (0, 0, false);
    let mut skip = abandoned.load(Acquire);
    while i < stream.len() {
        let (op, len) = (stream[i] & 0xffff, (stream[i] >> 16) as usize);
        let w = &stream[i + 1..(i + 1 + len).min(stream.len())];
        i += 1 + len;
        calls += 1;
        // Looked at every call (a load), not every 64th: a list the title
        // reset without submitting it is passed over from its next call, not
        // up to 63 calls later, which could still follow descriptors to
        // objects the title let go of after its reset.
        if !skip {
            skip = abandoned.load(Acquire);
        }
        if op == UPLOAD {
            // SAFETY: made by `allocate_upload`, named once.
            let Upload(block, place, size) = *unsafe { Box::from_raw(w[0] as *mut Upload) };
            // SAFETY: a list of ours, which this thread translates.
            let back = unsafe { &mut *list.cast_mut().cast::<List>() };
            back.uploads.lock().unwrap_or_else(|e| e.into_inner()).push(block);
            if back.host.is_some() && !skip {
                with_state(list, |_, s| s.upload_block(place, size));
            }
            continue;
        }
        if skip && op != CLOSE && op != RESET {
            continue;
        }
        if run_plain(op, list, w) {
            continue;
        }
        let n = w.first().map_or(0, |&n| n as usize);
        match op {
            RESET => {
                // (Only whether there is an allocator is looked at.)
                let allocator: This = std::ptr::NonNull::<u64>::dangling().as_ptr().cast_const().cast();
                super::reset(list, allocator, w[0] as This);
            }
            CLOSE => {
                super::close(list);
                closed = true;
            }
            BARRIER => {
                super::barrier(list, n as u32, at_or(w, 1));
            }
            BARRIER_GROUPS => {
                let carried = w.get(1) == Some(&1);
                if !carried {
                    super::barrier_groups(list, n as u32, std::ptr::null());
                    continue;
                }
                let mut groups: Vec<Group> = Vec::with_capacity(n);
                let mut from = 2 + n;
                for k in 0..n {
                    let head = w[2 + k];
                    let (kind, count) = (head as u32, (head >> 32) as u32);
                    let bytes = group_record_size(kind).unwrap_or(0) * count as usize;
                    groups.push(Group { kind, count, records: at(w, from, bytes) });
                    from += bytes.div_ceil(8);
                }
                super::barrier_groups(list, n as u32, groups.as_ptr().cast());
            }
            VIEWPORTS => state::viewports(list, n as u32, at(w, 1, n)),
            SCISSORS => state::scissors(list, n as u32, at(w, 1, n)),
            BLEND_FACTOR => state::blend_factor(list, at(w, 1, n)),
            HEAPS => state::heaps(list, n as u32, at(w, 1, n)),
            COMPUTE_CONSTANTS => {
                state::compute_constants(list, w[0] as u32, w[1] as u32, at(w, 2, w[1] as usize), (w[0] >> 32) as u32)
            }
            GRAPHICS_CONSTANTS => {
                state::graphics_constants(list, w[0] as u32, w[1] as u32, at(w, 2, w[1] as usize), (w[0] >> 32) as u32)
            }
            TABLE => {
                let (compute, noted, slot) = (w[0] & 1 != 0, w[0] & 2 != 0, (w[0] >> 32) as u32);
                let (handle, layout) = (w[1], noted.then_some(w[2]));
                with_state(list, |_, s| s.set_table_noted(compute, slot, handle, layout));
            }
            ROOT_VIEW => {
                let (compute, slot) = (w[0] & 1 != 0, (w[0] >> 32) as u32);
                let (address, size) = (w[1], w[2]);
                with_state(list, |_, s| s.set_view(compute, slot, address, size));
            }
            INDEX_BUFFER => state::index_buffer(list, at(w, 1, n)),
            VERTEX_BUFFERS => {
                let views = if w[1] != 0 { at_or(w, 2) } else { std::ptr::null() };
                state::vertex_buffers(list, w[0] as u32, (w[0] >> 32) as u32, views);
            }
            TARGETS => {
                let mut handles = [0u64; 8];
                let place = |k: usize| w[3 + k * RECORD..].as_ptr() as u64;
                for (k, h) in handles.iter_mut().enumerate().take(n) {
                    if w[1] >> k & 1 != 0 {
                        *h = place(k);
                    }
                }
                let depth = if w[2] != 0 { place(n) } else { 0 };
                state::targets(list, n as u32, handles.as_ptr(), 0, &depth);
            }
            CLEAR_RTV => {
                super::clear_rtv(list, w[1..].as_ptr() as u64, at_or(w, 1 + RECORD), n as u32, at(w, 1 + RECORD + 2, n));
            }
            CLEAR_DSV => {
                super::clear_dsv(
                    list,
                    w[3..].as_ptr() as u64,
                    w[1] as u32,
                    Word::unword(w[2]),
                    (w[1] >> 32) as u8,
                    n as u32,
                    at(w, 3 + RECORD, n),
                );
            }
            COPY_TEXTURE => {
                let step = size_of::<CopyLocation>().div_ceil(8);
                let boxed = (w[1] >> 32) as usize;
                super::copy_texture_region(
                    list,
                    at_or(w, 2),
                    w[0] as u32,
                    (w[0] >> 32) as u32,
                    w[1] as u32,
                    at_or(w, 2 + step),
                    at(w, 2 + 2 * step, boxed),
                );
            }
            _ => {}
        }
    }
    (calls, closed)
}

/// The table of a list whose calls are written down: that of the others
/// with the methods that record replaced (slots as in [`super::METHODS`]).
pub(super) const fn table(newer: bool) -> [*const (); 160] {
    let mut f = super::list_table(newer);
    let mut i = 0;
    while i < MINE.len() {
        let (slot, method) = MINE[i];
        f[if newer { newer_slot(slot) } else { slot }] = method;
        i += 1;
    }
    if newer {
        f[142] = quad_mask as *const ();
        f[146] = barrier_groups as *const ();
        f[148] = allocate_upload as *const ();
    }
    f
}

const MINE: [(usize, *const ()); 56] = [
    (9, list_close as *const ()),
    (10, list_reset as *const ()),
    (12, draw as *const ()),
    (13, draw_indexed as *const ()),
    (14, dispatch as *const ()),
    (15, copy_buffer_region as *const ()),
    (16, copy_texture_region as *const ()),
    (17, copy_resource as *const ()),
    (19, resolve as *const ()),
    (20, topology as *const ()),
    (21, viewports as *const ()),
    (22, scissors as *const ()),
    (23, blend_factor as *const ()),
    (24, stencil_ref as *const ()),
    (25, set_pipeline as *const ()),
    (26, barrier as *const ()),
    (28, begin_query as *const ()),
    (29, end_query as *const ()),
    (30, resolve_queries as *const ()),
    (32, heaps as *const ()),
    (35, compute_table as *const ()),
    (36, graphics_table as *const ()),
    (37, compute_constant as *const ()),
    (38, graphics_constant as *const ()),
    (39, compute_constants as *const ()),
    (40, graphics_constants as *const ()),
    (41, compute_view as *const ()),
    (42, graphics_view as *const ()),
    (43, compute_srv as *const ()),
    (44, graphics_srv as *const ()),
    (45, compute_uav as *const ()),
    (46, graphics_uav as *const ()),
    (47, index_buffer as *const ()),
    (48, vertex_buffers as *const ()),
    (50, targets as *const ()),
    (51, clear_dsv as *const ()),
    (52, clear_rtv as *const ()),
    (59, execute_indirect as *const ()),
    (60, copy_memory as *const ()),
    (68, depth_bounds as *const ()),
    (69, write32 as *const ()),
    (70, write64 as *const ()),
    (71, wait_value as *const ()),
    (72, wait_value64 as *const ()),
    (78, dispatch_x as *const ()),
    (83, copy_texture_region_x as *const ()),
    (84, copy_resource_x as *const ()),
    (98, dispatch_mesh_x as *const ()),
    (127, dispatch_mesh as *const ()),
    (129, sync_cache as *const ()),
    (130, sync_wait as *const ()),
    (137, list_reset_x as *const ()),
    // (Kept as they are, written here so the table says so: they do not
    // touch the list.)
    (33, super::ignored_state as *const ()),
    (34, super::ignored_state as *const ()),
    (73, super::ignored_state as *const ()),
    (124, super::ignored_state as *const ()),
];

#[cfg(test)]
mod pool_tests {
    use super::*;

    #[test]
    fn the_pool_keeps_at_most_its_bytes() {
        let mut pool = Pool::new();
        // 1,024 streams grown to the most a stream may be kept at: 48 MiB
        // without the ceiling.
        for _ in 0..1024 {
            pool.keep(Vec::with_capacity(16 * CHUNK));
        }
        assert!(pool.bytes <= POOL_BYTES, "{} bytes kept", pool.bytes);
        assert_eq!(pool.bytes, pool.streams.iter().map(|s| s.capacity() * 8).sum::<usize>());
        // Bigger than a stream is kept at: freed.
        let before = pool.streams.len();
        let mut pool2 = Pool::new();
        pool2.keep(Vec::with_capacity(16 * CHUNK + 1));
        assert!(pool2.streams.is_empty() && pool2.bytes == 0);
        // Taking gives the bytes back, and room for another.
        let s = pool.take().expect("a stream kept");
        assert!(s.is_empty());
        assert_eq!(pool.streams.len(), before - 1);
        assert_eq!(pool.bytes, pool.streams.iter().map(|s| s.capacity() * 8).sum::<usize>());
        pool.keep(s);
        assert_eq!(pool.streams.len(), before);
        assert!(pool.bytes <= POOL_BYTES);
    }

    #[test]
    fn streams_of_the_usual_size_are_kept_as_before() {
        let mut pool = Pool::new();
        for _ in 0..2000 {
            pool.keep(Vec::with_capacity(chunk() + 256));
        }
        // The count, not the bytes, is what stops them (5 MiB < 8 MiB).
        assert_eq!(pool.streams.len(), 1024);
        assert!(pool.bytes <= POOL_BYTES);
        while pool.take().is_some() {}
        assert_eq!(pool.bytes, 0);
    }
}

#[cfg(test)]
mod table_tests {
    use super::*;

    /// Methods of the list table that a list written down may keep as they
    /// are: they do not touch the list's host side, or only for PIX (a
    /// front list has no host list, so its markers are logged only).
    fn kept_as_is() -> [*const (); 6] {
        [
            super::super::list_query as *const (),
            super::super::list_release as *const (),
            object::parent_device as *const (),
            super::super::list_type as *const (),
            super::super::ignored_state as *const (),
            super::super::driver_hint as *const (),
        ]
    }

    /// Every method the list table implements is written down by a list
    /// whose calls are written down, or is one of [`kept_as_is`]: a method
    /// added to the table later and not written down would reach the front
    /// list, which has no host list, and its call would be lost.
    #[test]
    fn every_implemented_list_method_is_written_down_or_kept_on_purpose() {
        let missing = object::d3d12_object(object::missing_table::<LIST, 160>());
        let kept = kept_as_is();
        for newer in [false, true] {
            let plain = super::super::list_table(newer);
            let thin = table(newer);
            for slot in 0..160 {
                if plain[slot] == missing[slot] {
                    assert_eq!(thin[slot], missing[slot], "slot {slot} (newer {newer}) is new in the thin table only");
                    continue;
                }
                if kept.contains(&plain[slot]) {
                    continue;
                }
                assert_ne!(
                    thin[slot], plain[slot],
                    "slot {slot} (newer {newer}): implemented by the list table but not written down (thin::MINE)"
                );
            }
        }
    }
}

#[cfg(test)]
mod table_lock_tests {
    use super::*;

    /// No lock of table `i` is held for writing.
    fn free(i: usize) -> bool {
        LOCKS[i][..lanes()].iter().all(|s| s.0.try_read().is_ok())
    }

    #[test]
    fn a_rewrite_keeps_draws_from_the_tables_it_writes_and_no_others() {
        // Outside a rewrite nothing is taken.
        table_writing(6);
        assert!(free(6));
        let rewrite = Rewriting::begin();
        assert!(free(6) && free(9));
        table_writing(6);
        table_writing(6);
        assert!(!free(6) && free(9));
        // A second table of the same rewrite (a block's setter binding another).
        table_writing(9);
        assert!(!free(6) && !free(9));
        drop(rewrite);
        assert!(free(6) && free(9) && !rewriting());
    }
}

#[cfg(test)]
mod upload_tests {
    use super::super::*;

    pub(super) fn closed_list() -> Box<List> {
        let mut list = Box::new(List {
            object: Object::new(&NEWER_LIST_FUNCTIONS),
            kind: 0,
            put: [0; 5],
            reserved: [0; 64],
            graphics_root_headers: [0; 128],
            compute_root_headers: [0; 128],
            pipeline_shadow: [0; 8],
            newer: [0; 256],
            uploads: Default::default(),
            host: None,
            earlier: Vec::new(),
            gate: Vec::new(),
            taken: std::sync::atomic::AtomicBool::new(false),
            worked: std::sync::atomic::AtomicBool::new(false),
            syncs: std::sync::atomic::AtomicU32::new(0),
            thin: thin::Front::default(),
        });
        list.thin.closed = true;
        list
    }

    /// A list closed (or never recorded) still gets a block, aligned and
    /// kept until its next reset, as without the deferral: the title reads
    /// through the pointer it is given.
    #[test]
    fn a_closed_list_still_gets_an_upload_block() {
        let list = closed_list();
        let this: This = (&*list as *const List).cast();
        let place = super::allocate_upload(this, 100, 256);
        assert!(!place.is_null());
        assert_eq!(place as usize % 256, 0);
        // SAFETY: 100 bytes were handed out.
        unsafe { std::ptr::write_bytes(place, 0xab, 100) };
        assert_eq!(list.thin.unrecorded.len(), 1);
        assert!(list.thin.words.is_empty(), "nothing is written down on a closed list");
    }

    #[test]
    fn deferred_recording_pins_com_objects_until_drop() {
        use std::sync::atomic::{AtomicBool, Ordering};
        #[repr(C)]
        struct Dummy {
            object: Object,
            dropped: *const AtomicBool,
        }
        impl Drop for Dummy {
            fn drop(&mut self) {
                unsafe { (*self.dropped).store(true, Ordering::SeqCst) };
            }
        }
        extern "system" fn dummy_release(this: This) -> u32 {
            object::release_boxed::<Dummy>(this)
        }
        static DUMMY_TABLE: Table<8> = {
            let mut f = object::missing_table::<{ object::PIPELINE }, 8>();
            f[2] = dummy_release as *const ();
            Table(f)
        };

        let dropped = AtomicBool::new(false);
        let dummy = Box::into_raw(Box::new(Dummy {
            object: Object::new(&DUMMY_TABLE),
            dropped: &dropped,
        }))
        .cast_const()
        .cast::<Object>();
        object::add_ref(dummy); // title's initial ref = 1

        let mut list = closed_list();
        let this: This = (&*list as *const List).cast();
        // Closed list must not retain.
        list.thin.retain(dummy);
        assert!(list.thin.refs.is_empty());

        // Begin a recording and bind `dummy` as pipeline.
        list.thin.begin(0, dummy);
        // Repeated consecutive bind is deduplicated (still 1 retained ref).
        super::set_pipeline(this, dummy);
        assert_eq!(list.thin.refs.len(), 1);

        // Simulate title releasing its own reference while the deferred recording is still live!
        assert_eq!(dummy_release(dummy), 1);
        assert!(!dropped.load(Ordering::SeqCst), "recording must keep COM object alive");

        // Leaving/dropping the recording must release the pinned ref and free `Dummy`.
        list.thin.leave();
        assert!(dropped.load(Ordering::SeqCst), "pinned COM object must be released when recording ends");
    }
}

#[cfg(test)]
mod scheduler_tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    /// One at a time: the tests that use the queue of recordings, the count
    /// of submissions that wait, or threads of ours.
    static ALONE: Mutex<()> = Mutex::new(());

    /// For such a test: alone, with the queue empty and no submission
    /// waiting, whatever a test that failed before left.
    fn alone() -> std::sync::MutexGuard<'static, ()> {
        let guard = held(&ALONE);
        held(&READY).queue.clear();
        SUBMITTING.store(0, Release);
        WORKERS_STOP.store(false, Release);
        guard
    }

    fn job(required: bool) -> Arc<Recording> {
        let r = Arc::new(Recording::new(0));
        r.required.store(required, Release);
        r
    }

    /// A recording with `words` words handed over and none translated.
    fn sized(required: bool, words: u64) -> Arc<Recording> {
        let r = job(required);
        r.handed_words.store(words, Release);
        r
    }

    #[test]
    fn a_waiting_submission_s_recordings_are_taken_first_and_the_others_in_order() {
        let [a, b, c, d] = [job(false), job(true), job(false), job(true)];
        let mut queue = VecDeque::from([a.clone(), b.clone(), c.clone(), d.clone()]);
        let mut in_order = queue.clone();
        // While a submission waits: its recordings (equals in the order they
        // are in), then the others in theirs.
        for expected in [&b, &d, &a, &c] {
            assert!(Arc::ptr_eq(&take_ready(&mut queue, true).unwrap(), expected));
        }
        assert!(take_ready(&mut queue, true).is_none());
        // While none waits: in order, marked or not.
        for expected in [&a, &b, &c, &d] {
            assert!(Arc::ptr_eq(&take_ready(&mut in_order, false).unwrap(), expected));
        }
        assert!(take_ready(&mut in_order, false).is_none());
    }

    #[test]
    fn of_a_submission_s_recordings_the_one_with_the_most_words_left_is_taken_first() {
        let [other, small, even_a, most, even_b] = [job(false), job(true), job(true), job(true), job(true)];
        other.handed_words.store(9999, Release);
        small.handed_words.store(100, Release);
        even_a.handed_words.store(500, Release);
        // What is left counts, not what was handed over: 1100, and 500.
        most.handed_words.store(2000, Release);
        most.translated_words.store(900, Release);
        even_b.handed_words.store(3000, Release);
        even_b.translated_words.store(2500, Release);
        assert_eq!((most.remaining_work(), even_b.remaining_work()), (1100, 500));
        let mut queue =
            VecDeque::from([other.clone(), small.clone(), even_a.clone(), most.clone(), even_b.clone()]);
        for expected in [&most, &even_a, &even_b, &small, &other] {
            assert!(Arc::ptr_eq(&take_ready(&mut queue, true).unwrap(), expected));
        }
        assert!(queue.is_empty());
    }

    #[test]
    fn a_recording_is_left_only_for_one_a_submission_waits_for_and_only_if_nobody_waits_for_it() {
        let active = job(false);
        let other = job(false);
        let small_urgent = sized(true, 120);
        let big_urgent = sized(true, 900);
        let mut queue = VecDeque::from([other.clone()]);
        // Nothing in the queue that a submission waits for.
        assert!(handoff(&mut queue, &active).is_none());
        queue.push_back(small_urgent.clone());
        queue.push_back(big_urgent.clone());
        // A call from outside the stream, or a submission, waits on it.
        active.waiters.store(1, Release);
        assert!(handoff(&mut queue, &active).is_none());
        active.waiters.store(0, Release);
        // A submission waits for it.
        active.required.store(true, Release);
        assert!(handoff(&mut queue, &active).is_none());
        active.required.store(false, Release);
        assert_eq!(queue.len(), 3, "a recording that stays takes nothing out of the queue");
        // Nobody waits for it: the largest one that is waited for is taken,
        // and it goes to the end of the queue.
        assert!(Arc::ptr_eq(&handoff(&mut queue, &active).unwrap(), &big_urgent));
        assert_eq!(queue.len(), 3);
        assert!(Arc::ptr_eq(&queue[0], &other));
        assert!(Arc::ptr_eq(&queue[1], &small_urgent));
        assert!(Arc::ptr_eq(&queue[2], &active));
    }

    #[test]
    fn promotion_orders_only_what_waits_in_the_queue_and_claims_each_recording_once() {
        let [small, big, even, running, other] = std::array::from_fn(|_| job(false));
        small.handed_words.store(10, Release);
        small.translated_words.store(9, Release);
        big.handed_words.store(5, Release);
        even.handed_words.store(7, Release);
        even.translated_words.store(2, Release);
        running.handed_words.store(20, Release);
        // A submission of five lists, one of them twice; `running` is with a
        // thread, not in the queue; `other` is no list of the submission.
        let mut pending = [small.clone(), big.clone(), running.clone(), even.clone(), big.clone()];
        let queue = Mutex::new(ReadyQueue {
            queue: VecDeque::from([other.clone(), even.clone(), small.clone(), big.clone()]),
            idle: 4,
        });
        let (first, wake) = promote_pending(&mut pending, &queue);
        // The largest that waits in the queue is the caller's; the two others
        // go to the front, larger first (equals in the submission's order).
        assert!(Arc::ptr_eq(&first.unwrap(), &big));
        assert_eq!(wake, 2);
        let ready = held(&queue);
        assert_eq!(ready.queue.len(), 3);
        assert!(Arc::ptr_eq(&ready.queue[0], &even));
        assert!(Arc::ptr_eq(&ready.queue[1], &small));
        assert!(Arc::ptr_eq(&ready.queue[2], &other));
        // What the submission waits on first is its largest, in the queue or not.
        assert!(Arc::ptr_eq(&pending[0], &running));
        assert!(Arc::ptr_eq(&pending[4], &small));
    }

    #[test]
    fn promotion_wakes_no_more_threads_than_sleep_and_leaves_finished_recordings() {
        let [tiny, heavy, long, finished] = std::array::from_fn(|_| job(true));
        tiny.handed_words.store(4, Release);
        heavy.handed_words.store(360, Release);
        long.handed_words.store(1100, Release);
        long.translated_words.store(384, Release);
        finished.done.store(true, Release);
        let all = [tiny.clone(), heavy.clone(), long.clone(), finished.clone()];
        for (idle, woken) in [(0, 0), (1, 1), (2, 2), (9, 2)] {
            let mut pending = all.clone();
            let queue = Mutex::new(ReadyQueue { queue: VecDeque::from(all.clone()), idle });
            let (first, wake) = promote_pending(&mut pending, &queue);
            assert!(Arc::ptr_eq(&first.unwrap(), &long));
            assert_eq!(wake, woken, "{idle} threads sleep, two recordings are left for them");
            let ready = held(&queue);
            assert_eq!(ready.queue.len(), 3);
            assert!(Arc::ptr_eq(&ready.queue[0], &heavy));
            assert!(Arc::ptr_eq(&ready.queue[1], &tiny));
            assert!(Arc::ptr_eq(&ready.queue[2], &finished), "one that is done is not the submission's to move");
        }
        // Nothing waits in the queue: nothing to take, nobody to wake.
        let mut pending = all.clone();
        let queue = Mutex::new(ReadyQueue { queue: VecDeque::new(), idle: 3 });
        let (first, wake) = promote_pending(&mut pending, &queue);
        assert!(first.is_none() && wake == 0);
    }

    #[test]
    fn a_submission_is_told_of_the_close_and_a_call_from_outside_of_each_chunk() {
        let rec = job(false);
        let mut inner = held(&rec.inner);
        // Nobody waits.
        assert!(!inner.needs_wake(false, &rec.waiters));
        assert!(!inner.needs_wake(true, &rec.waiters));
        // A submission waits: for the close.
        rec.waiters.store(1, Release);
        assert!(!inner.needs_wake(false, &rec.waiters));
        assert!(inner.needs_wake(true, &rec.waiters));
        // A call from outside the stream beside it: for each chunk.
        inner.progress_waiters += 1;
        rec.waiters.fetch_add(1, AcqRel);
        assert!(inner.needs_wake(false, &rec.waiters));
        assert!(inner.needs_wake(true, &rec.waiters));
        inner.progress_waiters -= 1;
        rec.waiters.fetch_sub(1, Release);
        assert!(!inner.needs_wake(false, &rec.waiters));
        assert!(inner.needs_wake(true, &rec.waiters));
    }

    #[test]
    #[ignore = "LarpSandwich: closes a list of ours never opened; with a real GPU host the close fails (in the game a stream always opens with its reset)"]
    fn a_call_from_outside_and_a_submission_are_told_before_their_waits_run_out() {
        let rec = job(false);
        for whole in [false, true] {
            {
                let mut inner = held(&rec.inner);
                inner.scheduled = true;
                // A chunk that does not close the list, then one that does.
                inner.chunks.push_back(if whole { vec![CLOSE] } else { vec![] });
                rec.handed.fetch_add(1, Release);
            }
            std::thread::scope(|scope| {
                let (tx, rx) = mpsc::channel();
                let r = &rec;
                let waiter = scope.spawn(move || {
                    let mut inner = held(&r.inner);
                    tx.send(()).unwrap();
                    while if whole { !r.done() } else { r.translated.load(Acquire) == 0 } {
                        assert!(r.wait_for_change(inner, whole, Duration::from_secs(20)), "not told (whole: {whole})");
                        inner = held(&r.inner);
                    }
                });
                rx.recv().unwrap();
                // (It takes the recording's lock only once the waiter is counted.)
                assert!(rec.run(false).is_none());
                waiter.join().unwrap();
            });
            assert_eq!(rec.done(), whole);
            assert_eq!(rec.waiters.load(Acquire), 0);
            assert_eq!(held(&rec.inner).progress_waiters, 0);
        }
    }

    #[test]
    fn a_call_from_outside_is_told_of_a_chunk_while_the_next_one_is_translated() {
        let _watch = watch("a_call_from_outside_is_told_of_a_chunk_while_the_next_one_is_translated", 300);
        // A chunk with no call, then one whose call stands at the lock of
        // the list's blocks, held here.
        let rec = handed(false, vec![vec![], upload(1).to_vec()]);
        let back = gated(&rec);
        std::thread::scope(|scope| {
            // SAFETY: the list lives as long as the recording, which
            // outlives this scope.
            let gate = unsafe { &(*back).uploads }.lock().unwrap();
            let (counted, is_counted) = mpsc::channel();
            let r = &rec;
            let call = scope.spawn(move || {
                let mut inner = held(&r.inner);
                counted.send(()).unwrap();
                while r.translated.load(Acquire) == 0 {
                    assert!(r.wait_for_change(inner, false, Duration::from_secs(20)), "not told of the first chunk");
                    inner = held(&r.inner);
                }
            });
            is_counted.recv().unwrap();
            let translating = scope.spawn(move || r.run(false).is_none());
            // Told while the thread that translates stands in the second chunk.
            call.join().unwrap();
            assert_eq!(rec.translated.load(Acquire), 1);
            drop(gate);
            assert!(translating.join().unwrap());
        });
        assert_eq!(rec.translated.load(Acquire), 2);
        assert_eq!(taken(rec.back()), [1]);
    }

    #[test]
    fn a_thread_that_leaves_does_not_take_its_successor_s_name_off_the_recording() {
        let first = WorkerSlot::new();
        let next = WorkerSlot::new();
        let token = pack_owner(0, first.begin_recording());
        let owner = AtomicU64::new(token);
        let outgoing = OwnerGuard { owner: &owner, worker: &first, token };

        let successor = pack_owner(1, next.begin_recording());
        owner.store(successor, Release);
        let incoming = OwnerGuard { owner: &owner, worker: &next, token: successor };
        drop(outgoing);
        assert_eq!(owner.load(Acquire), successor);
        assert_eq!(first.epoch.load(Acquire), 2);
        assert_eq!(next.epoch.load(Acquire), 1);
        drop(incoming);
        assert_eq!(owner.load(Acquire), 0);
        assert_eq!(next.epoch.load(Acquire), 2);
    }

    #[test]
    fn a_recording_names_its_thread_by_slot_and_epoch() {
        assert_eq!(unpack_owner(0), None, "no thread of ours");
        for slot in [0, 1, 7, MOST_THREADS - 1] {
            for epoch in [1, 3, 0x1234_5677, (1 << 40) + 1] {
                assert_eq!(unpack_owner(pack_owner(slot, epoch)), Some((slot, epoch)));
            }
        }
        // (A word no thread of ours wrote names none.)
        assert_eq!(unpack_owner(MOST_THREADS as u64 + 1), None);
    }

    #[test]
    fn a_thread_is_raised_only_at_the_epoch_it_was_found_at_and_put_back_once() {
        use std::sync::atomic::AtomicI32;

        let slot = WorkerSlot::new();
        held(&slot.ctrl).handle = 0x1234;
        let level = AtomicI32::new(0);
        let calls = AtomicU64::new(0);
        let set = |handle: usize, is_self: bool, above: bool| {
            if handle == 0 && !is_self {
                return false;
            }
            calls.fetch_add(1, Relaxed);
            level.store(i32::from(above), Relaxed);
            true
        };

        // Between recordings (an even epoch): a waiter raises nothing.
        assert!(!slot.boost_if_epoch_with(0, false, set));
        assert!(!slot.is_boosted());
        assert_eq!(calls.load(Relaxed), 0);

        // On a recording (epoch 1): raised once, by one call of the system.
        let first = slot.begin_recording();
        assert_eq!(first, 1);
        assert!(slot.boost_if_epoch_with(first, false, set));
        assert!(slot.is_boosted());
        assert_eq!(level.load(Relaxed), 1);
        assert_eq!(calls.load(Relaxed), 1);
        assert!(!slot.boost_if_epoch_with(first, true, set));
        assert_eq!(calls.load(Relaxed), 1);

        // Off it (epoch 2): put back, once.
        slot.end_recording();
        assert!(slot.ensure_normal_with(set));
        assert!(!slot.is_boosted());
        assert_eq!(level.load(Relaxed), 0);
        assert_eq!(calls.load(Relaxed), 2);
        assert!(!slot.ensure_normal_with(set));
        assert_eq!(calls.load(Relaxed), 2);

        // On its next recording (epoch 3): a waiter that found it at epoch 1
        // raises nothing.
        let third = slot.begin_recording();
        assert_eq!(third, 3);
        assert!(!slot.boost_if_epoch_with(first, false, set));
        assert!(!slot.is_boosted());
        assert_eq!(calls.load(Relaxed), 2);

        // Without a handle only the thread itself raises it.
        held(&slot.ctrl).handle = 0;
        assert!(!slot.boost_if_epoch_with(third, false, set));
        assert!(!slot.is_boosted());
        assert!(slot.boost_if_epoch_with(third, true, set));
        assert!(slot.is_boosted());
        slot.end_recording();
        assert!(slot.ensure_normal_with(set));
        assert_eq!(level.load(Relaxed), 0);
    }

    #[test]
    fn a_thread_puts_itself_back_as_the_calling_thread_if_its_handle_does_not_serve() {
        let slot = WorkerSlot::new();
        held(&slot.ctrl).handle = 0x1234;
        let epoch = slot.begin_recording();
        assert!(slot.boost_if_epoch_with(epoch, false, |_, _, _| true));
        slot.end_recording();

        let mut calls = Vec::new();
        assert!(slot.ensure_normal_with(|handle, is_self, above| {
            calls.push((handle, is_self, above));
            handle == 0 && is_self
        }));
        assert_eq!(calls, [(0x1234, true, false), (0, true, false)]);
        assert!(!slot.is_boosted());
        assert!(!held(&slot.ctrl).boosted);
    }

    #[test]
    fn a_thread_that_could_not_be_put_back_stays_marked_and_tries_again() {
        for handle in [0, 0x1234] {
            let slot = WorkerSlot::new();
            held(&slot.ctrl).handle = handle;
            let epoch = slot.begin_recording();
            assert!(slot.boost_if_epoch_with(epoch, true, |_, _, _| true));
            slot.end_recording();

            let mut calls = 0;
            assert!(!slot.ensure_normal_with(|_, _, _| {
                calls += 1;
                false
            }));
            assert_eq!(calls, if handle == 0 { 1 } else { 2 });
            assert!(slot.is_boosted());
            assert!(held(&slot.ctrl).boosted);
            assert!(slot.ensure_normal_with(|_, _, _| true));
            assert!(!slot.is_boosted());
        }
    }

    #[test]
    fn a_thread_that_could_not_be_raised_is_not_marked() {
        let slot = WorkerSlot::new();
        held(&slot.ctrl).handle = 0x1234;
        let epoch = slot.begin_recording();
        assert!(!slot.boost_if_epoch_with(epoch, false, |_, _, _| false));
        assert!(!slot.is_boosted());
        assert!(!held(&slot.ctrl).boosted);
        // (Nothing to put back, so no call of the system.)
        slot.end_recording();
        assert!(!slot.ensure_normal_with(|_, _, _| panic!("not raised")));
    }

    #[test]
    fn no_thread_stays_raised_that_ends_its_recording_while_a_waiter_raises_it() {
        use std::sync::atomic::AtomicI32;

        struct Stop<'a>(&'a AtomicBool);
        impl Drop for Stop<'_> {
            fn drop(&mut self) {
                self.0.store(true, Release);
            }
        }

        let slot = WorkerSlot::new();
        held(&slot.ctrl).handle = 0x5678;
        let level = AtomicI32::new(0);
        let set = |_handle: usize, _is_self: bool, above: bool| {
            level.store(i32::from(above), Release);
            true
        };
        let owner = AtomicU64::new(0);
        let done = AtomicBool::new(false);
        let raised = AtomicU64::new(0);

        std::thread::scope(|scope| {
            let waiter = scope.spawn(|| {
                while !done.load(Acquire) {
                    if let Some((_, epoch)) = unpack_owner(owner.load(Acquire))
                        && slot.boost_if_epoch_with(epoch, false, set)
                    {
                        raised.fetch_add(1, Relaxed);
                    }
                    std::hint::spin_loop();
                }
            });
            // (Dropped before the scope joins the waiter, also if this fails.)
            let stop = Stop(&done);
            // (Until the waiter came by often enough, however late it started.)
            for round in 0u64.. {
                if round >= 20_000 && (raised.load(Relaxed) >= 50 || round >= 5_000_000) {
                    break;
                }
                let epoch = slot.begin_recording();
                owner.store(pack_owner(0, epoch), Release);
                // (Now and then long enough for the waiter to come by.)
                for _ in 0..round % 64 {
                    std::hint::spin_loop();
                }
                owner.store(0, Release);
                slot.end_recording();
                slot.ensure_normal_with(set);
                // A waiter that came late may say so for a moment before it
                // takes its word back: what counts is under the lock.
                let ctrl = held(&slot.ctrl);
                assert!(!ctrl.boosted);
                assert!(!slot.is_boosted());
                assert_eq!(level.load(Acquire), 0);
            }
            drop(stop);
            waiter.join().unwrap();
        });
        assert!(!slot.is_boosted());
        assert_eq!(level.load(Acquire), 0);
        assert!(raised.load(Relaxed) != 0, "the waiter never raised the thread: nothing was tried");
    }

    #[test]
    fn submitted_keeps_direct_and_duplicate_slots_after_a_missing_back() {
        let direct = super::upload_tests::closed_list();
        let direct_ptr: This = (&raw const *direct).cast();
        let back = super::upload_tests::closed_list();
        let back_ptr: This = (&raw const *back).cast();
        let finished = |ptr: This| {
            let mut list = super::upload_tests::closed_list();
            list.object = Object::new(&THIN_FUNCTIONS);
            let recording = job(false);
            // (Only the pointer: the list is the test's, not the recording's
            // to keep for another.)
            recording.back_ptr.store(ptr as usize, Release);
            recording.done.store(true, Release);
            list.thin.recording = Some(recording);
            list
        };
        let mut missing = finished(std::ptr::null());
        let mut translated = finished(back_ptr);
        let gap: This = (&raw mut *missing).cast_const().cast();
        let front: This = (&raw mut *translated).cast_const().cast();
        assert_eq!(
            submitted(&[gap, direct_ptr, front, gap, std::ptr::null(), front]),
            [direct_ptr, back_ptr, std::ptr::null(), back_ptr]
        );
        assert!(submitted(&[gap]).is_empty());
        // (Translated already: no submission waited, nothing was marked.)
        assert!(!missing.thin.recording.as_ref().unwrap().required.load(Acquire));
        assert!(!translated.thin.recording.as_ref().unwrap().required.load(Acquire));
    }

    // -----------------------------------------------------------------------
    // With the queue itself, and with real threads. The lists have no host
    // device behind them: a call that hands a block over is all that leaves
    // a trace, the block on the list of ours, in the order it was translated.

    /// The words of a call that hands over a block holding `n`.
    fn upload(n: u64) -> [u64; 2] {
        let mut block = vec![0u8; 24];
        let start = block.as_mut_ptr();
        // SAFETY: 8 bytes fit after an offset below 16.
        let place = unsafe { start.add(start.align_offset(16)) };
        // SAFETY: as above.
        unsafe { place.cast::<u64>().write(n) };
        [UPLOAD | 1 << 16, Box::into_raw(Box::new(Upload(block, place as u64, 8))) as u64]
    }

    /// The words of the reset every recording begins with (it empties the
    /// list of ours of the blocks of the recording it served before).
    const BEGIN: [u64; 2] = [RESET | 1 << 16, 0];

    /// A recording as a thread finds it in the queue: `chunks` handed over,
    /// none translated.
    fn handed(required: bool, chunks: Vec<Vec<u64>>) -> Arc<Recording> {
        let rec = job(required);
        let mut inner = held(&rec.inner);
        inner.scheduled = true;
        for chunk in chunks {
            rec.handed_words.fetch_add(chunk.len() as u64, Release);
            rec.handed.fetch_add(1, Release);
            inner.chunks.push_back(chunk);
        }
        drop(inner);
        rec
    }

    /// The numbers of the blocks the list of ours `back` took, in the order
    /// it took them.
    fn taken(back: This) -> Vec<u64> {
        assert!(!back.is_null(), "no list of ours");
        // SAFETY: a list of ours.
        let back = unsafe { &*back.cast::<List>() };
        let uploads = back.uploads.lock().unwrap_or_else(|e| e.into_inner());
        uploads
            .iter()
            .map(|block| {
                let start = block.as_ptr();
                // SAFETY: where `allocate_upload` and `upload` put the number.
                unsafe { start.add(start.align_offset(16)).cast::<u64>().read() }
            })
            .collect()
    }

    /// A title list whose calls are written down.
    fn title_list() -> *mut List {
        let mut list = super::upload_tests::closed_list();
        list.object = Object::new(&THIN_FUNCTIONS);
        Box::into_raw(list)
    }

    fn this_of(list: usize) -> This {
        (list as *const List).cast()
    }

    fn begin(this: This) {
        front(this).begin(0, std::ptr::null());
    }

    /// The title hands `this` the blocks numbered `numbers`, each holding
    /// its number.
    fn record(this: This, numbers: std::ops::Range<u64>) {
        for n in numbers {
            let place = allocate_upload(this, 8, 16);
            assert!(!place.is_null());
            // SAFETY: 8 bytes were handed out, aligned to 16.
            unsafe { place.cast::<u64>().write(n) };
        }
    }

    /// The submission of `lists` gave `backs`: for each list its own list of
    /// ours, in the submission's order, translated to its end, with every
    /// block the title handed it (`counts`), once and in order.
    fn check_submission(lists: &[This], backs: &[This], counts: &[u64]) {
        assert_eq!(backs.len(), lists.len());
        for ((&list, &back), &count) in lists.iter().zip(backs).zip(counts) {
            let recording = front(list).recording.clone().expect("a recording");
            assert!(recording.done(), "a submission returned before a list of its own was translated");
            assert_eq!(back, recording.back(), "not the list's own list of ours, or not in the submission's order");
            let taken = taken(back);
            assert_eq!(taken.len() as u64, count, "calls lost, or made twice");
            assert!(taken.iter().copied().eq(0..count), "calls out of order");
            assert_eq!(recording.remaining_work(), 0);
            assert_eq!(recording.translated.load(Acquire), recording.handed.load(Acquire));
        }
    }

    /// Ends the test run if a test with real threads stands still: a wake
    /// that was lost would hang it for good otherwise.
    struct Watch(#[allow(dead_code)] mpsc::Sender<()>);

    fn watch(test: &'static str, seconds: u64) -> Watch {
        let (alive, over) = mpsc::channel::<()>();
        std::thread::spawn(move || {
            if over.recv_timeout(Duration::from_secs(seconds)) == Err(mpsc::RecvTimeoutError::Timeout) {
                eprintln!("{test}: not over after {seconds} s: a thread waits for a wake that does not come");
                std::process::abort();
            }
        });
        Watch(alive)
    }

    /// Ends the threads of ours a test started, when dropped (also if the
    /// test fails).
    struct Threads;

    impl Drop for Threads {
        fn drop(&mut self) {
            // Under the queue's lock: a thread sees it before it goes to
            // sleep, or sleeps already and is woken.
            {
                let _ready = held(&READY);
                WORKERS_STOP.store(true, Release);
            }
            WORK.notify_all();
        }
    }

    /// Starts `count` threads of ours, as [`start`] does.
    fn threads_of_ours<'scope>(scope: &'scope std::thread::Scope<'scope, '_>, count: usize) -> Threads {
        for slot in 0..count {
            scope.spawn(move || {
                SHARD.set(slot);
                WORKER_SLOTS[slot].register_current_thread();
                work(slot);
            });
        }
        Threads
    }

    /// After the threads of ours of a test have ended: nothing is left of
    /// what they did.
    fn at_rest(threads: usize) {
        WORKERS_STOP.store(false, Release);
        let ready = held(&READY);
        assert!(ready.queue.is_empty(), "recordings left in the queue");
        assert_eq!(ready.idle, 0, "the count of sleeping threads is off");
        assert_eq!(SUBMITTING.load(Acquire), 0, "a submission still counted as waiting");
        for slot in &WORKER_SLOTS[..threads] {
            assert!(!slot.is_boosted() && !held(&slot.ctrl).boosted, "a thread of ours stayed above normal priority");
            assert_eq!(slot.epoch.load(Acquire) & 1, 0, "a thread of ours still on a recording");
        }
    }

    /// Numbers that differ from call to call, the same from run to run.
    struct Dice(u64);

    impl Dice {
        fn roll(&mut self, sides: u64) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 33) % sides
        }
    }

    /// Waits until `holds`, 30 s at most.
    fn until(what: &str, holds: impl Fn() -> bool) {
        let began = std::time::Instant::now();
        while !holds() {
            assert!(began.elapsed() < Duration::from_secs(30), "not within 30 s: {what}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Gives `rec` its list of ours before any thread translates it, and
    /// returns it: while the test holds the lock of that list's blocks, the
    /// thread that translates `rec` stands still at its first call. (The
    /// list is the recording's from here on, as one it made itself.)
    fn gated(rec: &Arc<Recording>) -> *mut List {
        let back = Box::into_raw(super::upload_tests::closed_list());
        held(&rec.inner).back = back as usize;
        rec.back_ptr.store(back as usize, Release);
        back
    }

    #[test]
    fn what_is_handed_over_for_a_waiting_submission_goes_to_the_front_of_the_queue() {
        let _alone = alone();
        let _watch = watch("what_is_handed_over_for_a_waiting_submission_goes_to_the_front_of_the_queue", 300);
        let [mut a, mut b, mut c] = std::array::from_fn(|_| Front::default());
        let rec = |f: &Front| f.recording.clone().unwrap();
        a.begin(0, std::ptr::null());
        a.hand_over();
        c.begin(0, std::ptr::null());
        c.hand_over();
        // (Marked as a submission does, before its close hands the rest over.)
        b.begin(0, std::ptr::null());
        rec(&b).required.store(true, Release);
        b.hand_over();
        {
            let ready = held(&READY);
            assert_eq!(ready.queue.len(), 3);
            assert!(Arc::ptr_eq(&ready.queue[0], &rec(&b)), "the one a submission waits for is not first");
            assert!(Arc::ptr_eq(&ready.queue[1], &rec(&a)));
            assert!(Arc::ptr_eq(&ready.queue[2], &rec(&c)));
        }
        // What is handed over is counted in words (the reset's two) and chunks.
        assert_eq!((rec(&a).handed_words.load(Acquire), rec(&a).handed.load(Acquire)), (2, 1));
        assert_eq!(rec(&a).remaining_work(), 2);
        // More of a recording that waits in the queue: counted, not queued twice.
        a.put(CLOSE, &[]);
        a.hand_over();
        assert_eq!((rec(&a).handed_words.load(Acquire), rec(&a).handed.load(Acquire)), (3, 2));
        assert_eq!(held(&READY).queue.len(), 3);
        for f in [&a, &b, &c] {
            assert!(rec(f).claim());
        }
        assert!(held(&READY).queue.is_empty());
    }

    #[test]
    fn a_thread_of_ours_leaves_a_list_nobody_waits_for_at_the_end_of_a_chunk() {
        let _alone = alone();
        let _watch = watch("a_thread_of_ours_leaves_a_list_nobody_waits_for_at_the_end_of_a_chunk", 300);
        // Three chunks, a block in each.
        let stream = || {
            vec![[BEGIN.as_slice(), &upload(0)].concat(), upload(1).to_vec(), [upload(2).as_slice(), &[CLOSE]].concat()]
        };
        let whole = |rec: &Arc<Recording>| {
            assert!(rec.done());
            assert_eq!(taken(rec.back()), [0, 1, 2]);
            assert!(!held(&rec.inner).scheduled);
        };
        let left = HANDOFFS.load(Relaxed);
        let urgent = handed(true, vec![[BEGIN.as_slice(), &upload(7), &[CLOSE]].concat()]);
        held(&READY).queue.push_back(urgent.clone());

        // No submission waits: a thread of ours stays on its list, whatever
        // is in the queue.
        let list = handed(false, stream());
        assert!(list.run(true).is_none());
        whole(&list);

        let waiting = Submission::begin();
        // One waits, for the recording in the queue. A thread that is not
        // ours stays on its list (the caller waits for that one);
        let list = handed(false, stream());
        assert!(list.run(false).is_none());
        whole(&list);
        // a thread of ours stays on a list a submission waits for,
        let list = handed(true, stream());
        assert!(list.run(true).is_none());
        whole(&list);
        // on one a call from outside the stream waits for,
        let list = handed(false, stream());
        held(&list.inner).progress_waiters = 1;
        list.waiters.store(1, Release);
        assert!(list.run(true).is_none());
        held(&list.inner).progress_waiters = 0;
        list.waiters.store(0, Release);
        whole(&list);
        // and on one a submission waits on.
        let list = handed(false, stream());
        list.waiters.store(1, Release);
        assert!(list.run(true).is_none());
        list.waiters.store(0, Release);
        whole(&list);
        // A list with nothing left after this chunk is not put back either.
        let short = handed(false, vec![[BEGIN.as_slice(), &upload(0)].concat()]);
        assert!(short.run(true).is_none());
        assert!(!held(&short.inner).scheduled);
        assert_eq!(HANDOFFS.load(Relaxed), left);
        assert_eq!(held(&READY).queue.len(), 1);

        // Nobody waits for this one: it is left after its first chunk for
        // the recording the submission waits for.
        let list = handed(false, stream());
        let next = list.run(true).expect("the list is not left for the one that is waited for");
        assert!(Arc::ptr_eq(&next, &urgent));
        assert_eq!(HANDOFFS.load(Relaxed), left + 1);
        assert_eq!(list.translated.load(Acquire), 1);
        assert_eq!(list.remaining_work(), 5);
        assert!(!list.done());
        assert_eq!(taken(list.back()), [0]);
        {
            let inner = held(&list.inner);
            assert!(inner.scheduled, "in the queue, so scheduled still");
            assert_eq!(inner.chunks.len(), 2);
        }
        {
            let ready = held(&READY);
            assert_eq!(ready.queue.len(), 1);
            assert!(Arc::ptr_eq(&ready.queue[0], &list));
        }
        // The thread translates what it took,
        assert!(next.run(true).is_none());
        assert!(urgent.done());
        assert_eq!(taken(urgent.back()), [7]);
        // and the thread that takes the list from the queue goes on where
        // the first stopped, on the same list of ours.
        let back = list.back();
        let again = take_ready(&mut held(&READY).queue, true).unwrap();
        assert!(Arc::ptr_eq(&again, &list));
        assert!(again.run(true).is_none());
        assert_eq!(list.back(), back);
        whole(&list);
        drop(waiting);
        assert!(held(&READY).queue.is_empty());
        assert_eq!(SUBMITTING.load(Acquire), 0);
    }

    #[test]
    fn a_submission_translates_what_waits_in_the_queue_itself_and_leaves_the_other_lists_there() {
        let _alone = alone();
        let _watch = watch("a_submission_translates_what_waits_in_the_queue_itself_and_leaves_the_other_lists_there", 300);
        let lists: Vec<usize> = (0..4).map(|_| title_list() as usize).collect();
        let this = |i: usize| this_of(lists[i]);
        let recording = |i: usize| front(this(i)).recording.clone().unwrap();
        // The next frame's list (0) is handed over first; the submission's
        // three follow it in the queue, the middle one the longest. No
        // thread of ours runs.
        let counts = [400u64, 250, 900, 3];
        for i in 0..4 {
            begin(this(i));
            record(this(i), 0..counts[i]);
            if i == 0 {
                front(this(i)).hand_over();
            }
        }
        list_close(this(1));
        let batch = [this(1), this(2), this(3)];
        let backs = submitted(&batch);
        check_submission(&batch, &backs, &counts[1..]);
        assert!((1..4).all(|i| recording(i).required.load(Acquire)), "the submission's recordings are marked");
        assert_eq!(SUBMITTING.load(Acquire), 0, "the submission is over");
        // The list of the next frame: not marked, not translated, in the queue still.
        let next = recording(0);
        assert!(!next.required.load(Acquire));
        assert_eq!(next.translated.load(Acquire), 0);
        {
            let ready = held(&READY);
            assert_eq!(ready.queue.len(), 1);
            assert!(Arc::ptr_eq(&ready.queue[0], &next));
        }
        // A list alone is submitted the same way.
        let backs = submitted(&[this(0)]);
        check_submission(&[this(0)], &backs, &counts[..1]);
        assert!(next.required.load(Acquire));
        // One translated before it is submitted is not marked, and no
        // submission waits for it.
        begin(this(3));
        list_close(this(3));
        assert!(recording(3).claim());
        recording(3).run_guarded();
        assert!(recording(3).done());
        let backs = submitted(&[this(3)]);
        check_submission(&[this(3)], &backs, &[0]);
        assert!(!recording(3).required.load(Acquire));
        assert!(held(&READY).queue.is_empty());
        assert_eq!(SUBMITTING.load(Acquire), 0);
        for &list in &lists {
            // SAFETY: made by `title_list`; nothing uses it any more.
            unsafe { drop(Box::from_raw(list as *mut List)) };
        }
    }

    /// A thread of ours can put a list back in the queue just as a submission
    /// marks it ([`handoff`] looked at the mark a moment before). The
    /// submission, asleep for that list by then, finds it in the queue when
    /// its wait runs out, and translates it itself.
    #[test]
    fn a_submission_finds_a_list_put_back_in_the_queue_while_it_waits_for_it() {
        let _alone = alone();
        let _watch = watch("a_submission_finds_a_list_put_back_in_the_queue_while_it_waits_for_it", 300);
        let lists: [usize; 2] = std::array::from_fn(|_| title_list() as usize);
        for &list in &lists {
            begin(this_of(list));
            record(this_of(list), 0..3);
            front(this_of(list)).hand_over();
        }
        let recs = lists.map(|list| front(this_of(list)).recording.clone().unwrap());
        // The first is with a thread of ours, as far as the queue knows:
        // scheduled, and not in the queue. No thread of ours runs.
        assert!(recs[0].claim());
        std::thread::scope(|scope| {
            let submission = scope.spawn(move || {
                let these = lists.map(this_of);
                let backs = submitted(&these);
                check_submission(&these, &backs, &[3, 3]);
            });
            // It translates the second itself and sleeps for the first.
            until("the submission waits for the list that is not in the queue", || {
                recs[1].done() && recs[0].waiters.load(Acquire) == 1
            });
            assert_eq!(recs[0].translated.load(Acquire), 0);
            // The thread of ours puts it back, as at the end of a chunk.
            held(&READY).queue.push_back(recs[0].clone());
            submission.join().unwrap();
        });
        assert!(held(&READY).queue.is_empty());
        assert_eq!(SUBMITTING.load(Acquire), 0);
        for &list in &lists {
            // SAFETY: made by `title_list`; nothing uses it any more.
            unsafe { drop(Box::from_raw(list as *mut List)) };
        }
    }

    #[test]
    fn a_submission_marks_its_last_list_before_it_closes_its_first() {
        let _alone = alone();
        let _watch = watch("a_submission_marks_its_last_list_before_it_closes_its_first", 300);
        let lists = [title_list() as usize, title_list() as usize];
        for &list in &lists {
            begin(this_of(list));
            record(this_of(list), 0..2);
        }
        let [first, last] = lists.map(|list| front(this_of(list)).recording.clone().unwrap());
        // The submission stands still where it closes its first list (the
        // close hands the rest over, under the recording's lock, held here).
        let stall = held(&first.inner);
        std::thread::scope(|scope| {
            let submission = scope.spawn(move || {
                let these = lists.map(this_of);
                let backs = submitted(&these);
                check_submission(&these, &backs, &[2, 2]);
            });
            until("the last list is marked while the first is being closed", || last.required.load(Acquire));
            assert_eq!(last.handed.load(Acquire), 0, "the last list is closed already");
            assert!(first.required.load(Acquire));
            assert_eq!(SUBMITTING.load(Acquire), 1);
            drop(stall);
            submission.join().unwrap();
        });
        assert_eq!(SUBMITTING.load(Acquire), 0);
        assert!(held(&READY).queue.is_empty());
        for &list in &lists {
            // SAFETY: made by `title_list`; nothing uses it any more.
            unsafe { drop(Box::from_raw(list as *mut List)) };
        }
    }

    #[test]
    fn a_sleeping_thread_of_ours_is_woken_for_what_is_handed_over() {
        let _alone = alone();
        let _watch = watch("a_sleeping_thread_of_ours_is_woken_for_what_is_handed_over", 300);
        let list = title_list() as usize;
        let this = this_of(list);
        std::thread::scope(|scope| {
            let _threads = threads_of_ours(scope, 2);
            until("both threads of ours sleep", || held(&READY).idle == 2);
            begin(this);
            record(this, 0..5);
            front(this).hand_over();
            let rec = front(this).recording.clone().unwrap();
            until("a thread of ours translated what was handed over", || rec.translated.load(Acquire) == 1);
            assert_eq!(taken(rec.back()), [0, 1, 2, 3, 4]);
            until("both sleep again", || held(&READY).idle == 2);
        });
        at_rest(2);
        // SAFETY: made by `title_list`; the threads have ended.
        unsafe { drop(Box::from_raw(list as *mut List)) };
    }

    #[test]
    fn a_thread_of_ours_runs_above_normal_for_a_waiting_submission_s_list_and_for_no_other() {
        let _alone = alone();
        let _watch = watch("a_thread_of_ours_runs_above_normal_for_a_waiting_submission_s_list_and_for_no_other", 300);
        let slot = &WORKER_SLOTS[0];
        let (raised, put_back) = (RAISED.load(Relaxed), PUT_BACK.load(Relaxed));
        let since = || (RAISED.load(Relaxed) - raised, PUT_BACK.load(Relaxed) - put_back);
        // For a while after the thread took a list: never above normal.
        let stays_normal = |why: &str| {
            for _ in 0..50 {
                assert!(!slot.is_boosted(), "above normal {why}");
                std::thread::sleep(Duration::from_millis(1));
            }
        };
        let short = || vec![[BEGIN.as_slice(), &upload(0), &[CLOSE]].concat()];
        // Two recordings a submission waits for, one nobody waits for (two
        // chunks), one marked whose submission is over, and two of a second
        // submission that is over before the thread takes the last.
        let urgent = handed(true, short());
        let urgent_too = handed(true, short());
        let other =
            handed(false, vec![[BEGIN.as_slice(), &upload(0)].concat(), [upload(1).as_slice(), &[CLOSE]].concat()]);
        let late = handed(true, short());
        let again = handed(true, short());
        let stale = handed(true, short());
        let backs = [gated(&urgent), gated(&urgent_too), gated(&other), gated(&late), gated(&again), gated(&stale)];
        std::thread::scope(|scope| {
            // SAFETY: the lists live as long as their recordings, which
            // outlive this scope.
            let blocks = backs.map(|back| unsafe { &(*back).uploads });
            let waiting = Submission::begin();
            let [urgent_gate, urgent_too_gate, other_gate, late_gate, again_gate, stale_gate] =
                blocks.map(|b| b.lock().unwrap());
            held(&READY).queue.push_back(urgent.clone());
            let _threads = threads_of_ours(scope, 1);
            // On the recording the submission waits for it raises itself
            // (nobody else does here), and stands at its first call.
            // (The count follows the mark by a moment: waited for too.)
            until("the thread raised itself for the submission's recording", || {
                urgent.owner.load(Acquire) != 0 && slot.is_boosted() && since().0 == 1
            });
            assert_eq!(since(), (1, 0));
            // Two more are in the queue before it is done with that one (it
            // does not sleep in between): the list nobody waits for first,
            // the submission's other one behind it.
            {
                let mut ready = held(&READY);
                ready.queue.push_back(other.clone());
                ready.queue.push_back(urgent_too.clone());
            }
            drop(urgent_gate);
            // The submission's is taken first, and from one of the
            // submission's to the next it stays above normal.
            until("the thread is on the submission's other recording", || urgent_too.owner.load(Acquire) != 0);
            assert!(urgent.done());
            assert_eq!((other.owner.load(Acquire), other.translated.load(Acquire)), (0, 0));
            assert!(slot.is_boosted());
            assert_eq!(since(), (1, 0));
            drop(urgent_too_gate);
            // On the list nobody waits for: back to normal, though a
            // submission still waits (for nothing that is left).
            until("the thread is on the list nobody waits for", || other.owner.load(Acquire) != 0);
            assert!(urgent_too.done());
            stays_normal("on a list nobody waits for");
            assert_eq!(since(), (1, 1));
            // The submission comes to wait for that list while the thread
            // is in its first chunk: it raises itself for the next.
            other.required.store(true, Release);
            drop(other_gate);
            until("the list is translated", || other.done());
            // With nothing left to do it puts itself back and sleeps.
            until("the thread is back at normal priority and asleep", || !slot.is_boosted() && held(&READY).idle == 1);
            assert_eq!(since(), (2, 2));
            assert_eq!(taken(other.back()), [0, 1]);
            // The submission is over. A marked recording does not raise the
            // thread by its mark alone.
            drop(waiting);
            held(&READY).queue.push_back(late.clone());
            WORK.notify_all();
            until("the thread is on the recording whose submission is over", || late.owner.load(Acquire) != 0);
            stays_normal("for a recording no submission waits for any more");
            drop(late_gate);
            until("that recording is translated", || late.done());
            until("the thread sleeps", || held(&READY).idle == 1);
            assert_eq!(since(), (2, 2));
            // Another submission: the thread raises itself for its recording.
            // The submission is over while the thread stands in it, with a
            // second marked recording in the queue: the thread goes from one
            // marked recording to the next, and is back at normal priority
            // on that one.
            let second = Submission::begin();
            held(&READY).queue.push_back(again.clone());
            WORK.notify_all();
            until("the thread raised itself for the second submission's recording", || {
                again.owner.load(Acquire) != 0 && slot.is_boosted() && since().0 == 3
            });
            assert_eq!(since(), (3, 2));
            held(&READY).queue.push_back(stale.clone());
            drop(second);
            drop(again_gate);
            until("the thread is on the recording left of a submission that is over", || {
                stale.owner.load(Acquire) != 0
            });
            assert!(again.done());
            stays_normal("on a marked recording whose submission is over, taken while above normal");
            assert_eq!(since(), (3, 3));
            drop(stale_gate);
            until("the last recording is translated", || stale.done());
            until("the thread sleeps again", || held(&READY).idle == 1);
            assert_eq!(since(), (3, 3));
        });
        at_rest(1);
    }

    #[test]
    fn the_thread_a_call_or_a_submission_waits_on_is_raised_by_the_one_that_waits() {
        let _alone = alone();
        let _watch = watch("the_thread_a_call_or_a_submission_waits_on_is_raised_by_the_one_that_waits", 300);
        let slot = &WORKER_SLOTS[0];
        let (raised, put_back) = (RAISED.load(Relaxed), PUT_BACK.load(Relaxed));
        let since = || (RAISED.load(Relaxed) - raised, PUT_BACK.load(Relaxed) - put_back);
        // Three lists of three blocks: the first still recorded into, what
        // there is of it handed over; the others closed by the title.
        let lists: [usize; 3] = std::array::from_fn(|_| title_list() as usize);
        for &list in &lists {
            begin(this_of(list));
            record(this_of(list), 0..3);
        }
        front(this_of(lists[0])).hand_over();
        list_close(this_of(lists[1]));
        let recs = lists.map(|list| front(this_of(list)).recording.clone().unwrap());
        let backs = recs.each_ref().map(gated);
        // Whether a thread waits on `rec` now, and for what: each chunk (a
        // call from outside the stream) or the close only (a submission).
        let waits_for = |rec: &Arc<Recording>, chunks: usize| {
            let inner = held(&rec.inner);
            rec.waiters.load(Acquire) == 1 && inner.progress_waiters == chunks
        };
        std::thread::scope(|scope| {
            // SAFETY: the lists live as long as their recordings, which
            // outlive this scope.
            let blocks = backs.map(|back| unsafe { &(*back).uploads });
            let [first_gate, second_gate, third_gate] = blocks.map(|b| b.lock().unwrap());
            let _threads = threads_of_ours(scope, 1);
            // The thread of ours stands in the first list. Nobody waits for
            // it: normal priority.
            until("the thread is on the first list", || recs[0].owner.load(Acquire) != 0);
            assert!(!slot.is_boosted());
            // A call from outside the stream waits for it: the thread that
            // calls raises the one it waits on.
            let call = scope.spawn(move || for_external(this_of(lists[0])) as usize);
            until("the call from outside raised the thread it waits on", || slot.is_boosted());
            until("the call waits to be told of each chunk", || waits_for(&recs[0], 1));
            assert_eq!(since(), (1, 0));
            drop(first_gate);
            let back = call.join().unwrap();
            assert_eq!(back, backs[0] as usize);
            assert_eq!(taken(this_of(back)), [0, 1, 2]);
            // On the second list, which nobody waits for yet: back to normal.
            until("the thread is on the second list", || recs[1].owner.load(Acquire) != 0);
            assert!(!slot.is_boosted());
            assert_eq!(since(), (1, 1));
            // The title closes the third and submits the two while the
            // thread stands in the second. The submitting thread raises the
            // thread it will wait on before it translates the third itself,
            // where it stands now.
            list_close(this_of(lists[2]));
            let submission = scope.spawn(move || {
                let these = [this_of(lists[1]), this_of(lists[2])];
                let backs = submitted(&these);
                check_submission(&these, &backs, &[3, 3]);
                backs.into_iter().map(|back| back as usize).collect::<Vec<_>>()
            });
            // (The count follows the mark by a moment: waited for too.)
            until("the submission raised the thread on its list", || slot.is_boosted() && since().0 == 2);
            assert_eq!(recs[2].translated.load(Acquire), 0, "the submitting thread is past the list it translates itself");
            assert_eq!(recs[2].owner.load(Acquire), 0, "translated by a thread of ours, not by the submitting thread");
            assert_eq!(since(), (2, 1));
            drop(third_gate);
            until("the submission waits to be told of the close only", || waits_for(&recs[1], 0));
            assert!(recs[2].done());
            drop(second_gate);
            assert_eq!(submission.join().unwrap(), [backs[1] as usize, backs[2] as usize]);
            until("the thread is back at normal priority and asleep", || !slot.is_boosted() && held(&READY).idle == 1);
            assert_eq!(since(), (2, 2));
        });
        at_rest(1);
        for &list in &lists {
            // SAFETY: made by `title_list`; the threads have ended.
            unsafe { drop(Box::from_raw(list as *mut List)) };
        }
    }

    #[test]
    fn a_thread_is_raised_through_its_handle_and_puts_itself_back() {
        use windows_sys::Win32::System::Threading::{
            GetCurrentThread, GetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL, THREAD_PRIORITY_NORMAL,
        };
        let _alone = alone();
        // (A slot no thread of the other tests has.)
        const SLOT: usize = MOST_THREADS - 1;
        let slot = &WORKER_SLOTS[SLOT];
        // SAFETY: the calling thread's pseudo handle.
        let own = || unsafe { GetThreadPriority(GetCurrentThread()) };
        let (raised, put_back) = (RAISED.load(Relaxed), PUT_BACK.load(Relaxed));
        let rec = job(true);
        std::thread::scope(|scope| {
            let (to_thread, from_test) = mpsc::channel::<()>();
            let (to_test, from_thread) = mpsc::channel::<()>();
            let rec = &rec;
            let thread = scope.spawn(move || {
                slot.register_current_thread();
                assert_ne!(held(&slot.ctrl).handle, 0, "no handle of the thread");
                assert_eq!(own(), THREAD_PRIORITY_NORMAL);
                // On a recording: the thread that waits for it raises this one,
                {
                    let epoch = slot.begin_recording();
                    let token = pack_owner(SLOT, epoch);
                    rec.owner.store(token, Release);
                    let _owner = OwnerGuard { owner: &rec.owner, worker: slot, token };
                    to_test.send(()).unwrap();
                    from_test.recv().unwrap();
                    assert_eq!(own(), THREAD_PRIORITY_ABOVE_NORMAL, "not raised by the thread that waits");
                }
                // and off it, it puts itself back.
                assert!(slot.ensure_normal());
                assert_eq!(own(), THREAD_PRIORITY_NORMAL);
                // It raises itself too, by its handle and without one.
                for handle in [true, false] {
                    if !handle {
                        held(&slot.ctrl).handle = 0;
                    }
                    let epoch = slot.begin_recording();
                    assert!(slot.boost_if_epoch(epoch, true));
                    assert_eq!(own(), THREAD_PRIORITY_ABOVE_NORMAL);
                    slot.end_recording();
                    assert!(slot.ensure_normal());
                    assert_eq!(own(), THREAD_PRIORITY_NORMAL);
                }
            });
            from_thread.recv().unwrap();
            boost_owner(rec);
            assert!(slot.is_boosted());
            to_thread.send(()).unwrap();
            thread.join().unwrap();
        });
        // Off the recording, it names no thread: a waiter raises none.
        assert_eq!(rec.owner.load(Acquire), 0);
        boost_owner(&rec);
        assert!(!slot.is_boosted());
        assert_eq!(RAISED.load(Relaxed) - raised, 3);
        assert_eq!(PUT_BACK.load(Relaxed) - put_back, 3);
    }

    #[test]
    fn threads_of_ours_leave_the_next_frame_s_lists_for_a_submission_that_waits() {
        const THREADS: usize = 3;
        const NEXT_FRAME: usize = 4;
        const BATCH: usize = 6;
        let _alone = alone();
        let _watch = watch("threads_of_ours_leave_the_next_frame_s_lists_for_a_submission_that_waits", 600);
        let lists: Vec<usize> = (0..NEXT_FRAME + BATCH).map(|_| title_list() as usize).collect();
        let this = |i: usize| this_of(lists[i]);
        let recording = |i: usize| front(this(i)).recording.clone().expect("a recording");
        let (left, raised, put_back) = (HANDOFFS.load(Relaxed), RAISED.load(Relaxed), PUT_BACK.load(Relaxed));
        let mut rounds = 0;
        while rounds < 8 || (HANDOFFS.load(Relaxed) == left && rounds < 60) {
            rounds += 1;
            // The next frame's lists, long, and then the submission's: all
            // handed over before a thread of ours runs.
            let mut counts = [0u64; NEXT_FRAME + BATCH];
            for i in 0..NEXT_FRAME + BATCH {
                counts[i] = if i < NEXT_FRAME { 192 * 60 } else { 192 * (1 + i as u64) + 7 };
                begin(this(i));
                record(this(i), 0..counts[i]);
                // (Half of the submission's are closed by the title, half by
                // the submission.)
                if i >= NEXT_FRAME && i % 2 == 0 {
                    list_close(this(i));
                }
            }
            std::thread::scope(|scope| {
                let _threads = threads_of_ours(scope, THREADS);
                // Until a thread of ours is in the middle of a list of the
                // next frame.
                while !(0..NEXT_FRAME).any(|i| recording(i).translated.load(Acquire) != 0) {
                    std::thread::yield_now();
                }
                let batch: Vec<This> = (NEXT_FRAME..NEXT_FRAME + BATCH).map(this).collect();
                let backs = submitted(&batch);
                check_submission(&batch, &backs, &counts[NEXT_FRAME..]);
                // The next frame's lists, recorded a little further, are
                // submitted in their turn.
                for i in 0..NEXT_FRAME {
                    record(this(i), counts[i]..counts[i] + 500);
                    counts[i] += 500;
                }
                let next: Vec<This> = (0..NEXT_FRAME).map(this).collect();
                let backs = submitted(&next);
                check_submission(&next, &backs, &counts[..NEXT_FRAME]);
            });
            at_rest(THREADS);
        }
        assert!(
            HANDOFFS.load(Relaxed) > left,
            "in {rounds} rounds no thread of ours left a list of the next frame for one the submission waited for"
        );
        let (raised, put_back) = (RAISED.load(Relaxed) - raised, PUT_BACK.load(Relaxed) - put_back);
        assert!(raised != 0, "no thread of ours ran above normal for a submission that waited");
        assert_eq!(raised, put_back, "raised and put back");
        for &list in &lists {
            // SAFETY: made by `title_list`; the threads have ended.
            unsafe { drop(Box::from_raw(list as *mut List)) };
        }
    }

    #[test]
    fn lists_recorded_called_from_outside_and_submitted_at_once_keep_every_call_in_order() {
        let _alone = alone();
        let _watch = watch("lists_recorded_called_from_outside_and_submitted_at_once_keep_every_call_in_order", 900);
        // As many threads of ours as threads that record, and fewer: with
        // fewer, chunks wait behind the one being translated.
        mill(3, 3, 100);
        mill(2, 5, 100);
    }

    /// `recorders` threads each make `rounds` recordings on lists of their
    /// own, call them from outside the stream now and then, and submit some
    /// themselves; the calling thread submits the others, some at a time;
    /// `threads` threads of ours translate.
    fn mill(threads: usize, recorders: usize, rounds: usize) {
        /// Lists a recording thread has.
        const LISTS: usize = 5;
        /// Blocks a recording hands over (a chunk is 192 of them).
        const SIZES: [u64; 8] = [1, 3, 60, 191, 192, 400, 1500, 4000];
        let lists: Vec<Vec<usize>> =
            (0..recorders).map(|_| (0..LISTS).map(|_| title_list() as usize).collect()).collect();
        let (raised, put_back) = (RAISED.load(Relaxed), PUT_BACK.load(Relaxed));
        let submissions = AtomicU64::new(0);
        let calls_outside = AtomicU64::new(0);
        std::thread::scope(|scope| {
            let _threads = threads_of_ours(scope, threads);
            // What a recording thread gives the submitting thread: its own
            // number, the list, and the blocks it handed the list.
            let (finished, to_submit) = mpsc::channel::<(usize, usize, u64)>();
            let mut give_back = Vec::new();
            for (id, own) in lists.iter().enumerate() {
                let (back, came_back) = mpsc::channel::<usize>();
                give_back.push(back);
                let finished = finished.clone();
                let mut free = own.clone();
                let (submissions, calls_outside) = (&submissions, &calls_outside);
                scope.spawn(move || {
                    let mut dice = Dice(0x9e37_79b9_7f4a_7c15 ^ (id as u64 + 1));
                    for _ in 0..rounds {
                        while let Ok(list) = came_back.try_recv() {
                            free.push(list);
                        }
                        let list = match free.pop() {
                            Some(list) => list,
                            // All are with the submitting thread: until one
                            // comes back (none will if that thread failed).
                            None => match came_back.recv() {
                                Ok(list) => list,
                                Err(_) => return,
                            },
                        };
                        let this = this_of(list);
                        let count = SIZES[dice.roll(SIZES.len() as u64) as usize];
                        begin(this);
                        let mut handed = 0;
                        while handed < count {
                            let step = (1 + dice.roll(count)).min(count - handed);
                            record(this, handed..handed + step);
                            handed += step;
                            // A call from outside the stream: all the title
                            // handed the list before it is on the list of
                            // ours, in order.
                            if dice.roll(3) == 0 {
                                let back = for_external(this);
                                assert!(taken(back).into_iter().eq(0..handed), "a call from outside ran before its turn");
                                calls_outside.fetch_add(1, Relaxed);
                            }
                        }
                        if dice.roll(2) == 0 {
                            list_close(this);
                        }
                        if dice.roll(6) == 0 {
                            // Submitted by the thread that recorded it,
                            // beside the other thread's submissions.
                            let backs = submitted(&[this]);
                            check_submission(&[this], &backs, &[count]);
                            submissions.fetch_add(1, Relaxed);
                            free.push(list);
                        } else if finished.send((id, list, count)).is_err() {
                            return;
                        }
                    }
                });
            }
            drop(finished);
            let mut dice = Dice(7);
            while let Ok(first) = to_submit.recv() {
                let mut batch = vec![first];
                let most = 1 + dice.roll(5) as usize;
                while batch.len() < most
                    && let Ok(more) = to_submit.try_recv()
                {
                    batch.push(more);
                }
                let these: Vec<This> = batch.iter().map(|&(_, list, _)| this_of(list)).collect();
                let counts: Vec<u64> = batch.iter().map(|&(_, _, count)| count).collect();
                let backs = submitted(&these);
                check_submission(&these, &backs, &counts);
                submissions.fetch_add(1, Relaxed);
                for (id, list, _) in batch {
                    let _ = give_back[id].send(list);
                }
            }
        });
        at_rest(threads);
        assert!(submissions.load(Relaxed) >= (recorders * rounds / 5) as u64);
        assert!(calls_outside.load(Relaxed) != 0);
        assert_eq!(RAISED.load(Relaxed) - raised, PUT_BACK.load(Relaxed) - put_back, "raised and put back");
        for &list in lists.iter().flatten() {
            // SAFETY: made by `title_list`; the threads have ended.
            unsafe { drop(Box::from_raw(list as *mut List)) };
        }
    }
}
