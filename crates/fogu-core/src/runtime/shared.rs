//! `sync.Channel(n)`: a channel several threads hold (FDE M2, `docs/architecture/fde-m2.md`
//! §3.1–§3.4, §3.6). One core ([`SharedChan`]) behind an `Arc` keeps the messages and the
//! tasks waiting on each side; each thread holds one `ChanValue` handle on it, found again
//! through a thread-local table, so `==` and `select` see one channel however it arrived.
//!
//! A task waits behind a gate that is not local to its thread and holds an `IoGuard`
//! meanwhile: whoever changes the channel, on any thread, opens the gate and wakes that
//! thread (`Signal::wake`). No change to the scheduler: a waiting task's gate is looked
//! at in each pass, as for a task waiting on I/O.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::{Rc, Weak};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard};

use super::message::Message;
use super::sched::{self, Gate, Signal};
use super::value::{ChanValue, Value};

/// A task waiting on one side of a shared channel: its gate and its thread.
struct Waiter {
    gate: Gate,
    thread: Arc<Signal>,
}

impl Waiter {
    fn new(gate: &Gate) -> Waiter {
        Waiter { gate: Gate::clone(gate), thread: sched::this_thread() }
    }

    /// Opens the gate and wakes its thread; false if it was open already (its task
    /// went on through another case of a `select`).
    fn open(&self) -> bool {
        if self.gate.swap(true, Ordering::AcqRel) {
            return false;
        }
        self.thread.wake();
        true
    }
}

fn wake_one(list: &mut VecDeque<Waiter>) {
    while let Some(w) = list.pop_front() {
        if w.open() {
            break;
        }
    }
}

fn wake_all(list: &mut VecDeque<Waiter>) {
    for w in list.drain(..) {
        w.open();
    }
}

/// Adds a waiter, first dropping the ones whose gate is already open (a `select` that
/// went on elsewhere): a list never grows past the tasks really waiting.
fn add(list: &mut VecDeque<Waiter>, w: Waiter) {
    if list.len() >= 8 {
        list.retain(|w| !w.gate.load(Ordering::Acquire));
    }
    list.push_back(w);
}

struct State {
    queue: VecDeque<Message>,
    closed: bool,
    /// Values sent and received so far (an unbuffered send waits for its own to be taken).
    sent: u64,
    recvd: u64,
    recv: VecDeque<Waiter>,
    send: VecDeque<Waiter>,
    taken: VecDeque<(u64, Waiter)>,
    /// The threads that have held a handle and have not ended (a thread that let go of
    /// its handle may get the channel again), and the messages carrying the channel.
    threads: Vec<u64>,
    in_transit: usize,
    /// Two threads have held it: from then on, one left alone closes it.
    shared: bool,
}

/// The state of a `sync.Channel`, shared by the threads that hold it.
pub struct SharedChan {
    buffer: usize,
    state: Mutex<State>,
}

impl SharedChan {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn capacity(&self) -> usize {
        self.buffer.max(1)
    }

    /// The other side is gone (FDE M2 §3.6): every thread but one that held it has
    /// ended, and no message carries the channel to another.
    fn check_gone(st: &mut State) {
        if st.shared && st.threads.len() <= 1 && st.in_transit == 0 && !st.closed {
            Self::close_locked(st);
        }
    }

    fn close_locked(st: &mut State) {
        st.closed = true;
        wake_all(&mut st.recv);
        wake_all(&mut st.send);
        for (_, w) in st.taken.drain(..) {
            w.open();
        }
    }
}

/// A shared channel inside a message: counted as in transit until it becomes a handle
/// on the thread that receives it, or is dropped.
pub struct InTransit(Option<Arc<SharedChan>>);

impl InTransit {
    fn new(core: &Arc<SharedChan>) -> InTransit {
        core.lock().in_transit += 1;
        InTransit(Some(Arc::clone(core)))
    }

    /// The handle of this thread on the channel.
    pub fn into_value(mut self) -> Value {
        let core = self.0.take().expect("taken once");
        let ch = handle(&core);
        let mut st = core.lock();
        st.in_transit -= 1;
        SharedChan::check_gone(&mut st);
        drop(st);
        Value::Chan(ch)
    }
}

impl Clone for InTransit {
    fn clone(&self) -> Self {
        match &self.0 {
            Some(core) => InTransit::new(core),
            None => InTransit(None),
        }
    }
}

impl Drop for InTransit {
    fn drop(&mut self) {
        if let Some(core) = self.0.take() {
            let mut st = core.lock();
            st.in_transit -= 1;
            SharedChan::check_gone(&mut st);
        }
    }
}

impl std::fmt::Debug for InTransit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("sync.Channel")
    }
}

thread_local! {
    /// This thread's handle on each shared channel it holds.
    static HANDLES: RefCell<ahash::AHashMap<usize, Weak<ChanValue>>> = RefCell::new(ahash::AHashMap::new());
    /// The channels this thread has held, to leave when it ends; and its number.
    static HELD: Held = Held(RefCell::new(Vec::new()), next_thread_number());
}

fn next_thread_number() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

struct Held(RefCell<Vec<std::sync::Weak<SharedChan>>>, u64);

impl Held {
    fn leave(&self) {
        for core in self.0.borrow_mut().drain(..) {
            if let Some(core) = core.upgrade() {
                let mut st = core.lock();
                st.threads.retain(|t| *t != self.1);
                SharedChan::check_gone(&mut st);
            }
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.leave();
    }
}

/// This thread is ending (a worker, FDE M3): it no longer counts as a side of the
/// channels it held. Called before the worker's reason is written, so a creator that
/// sees `w.done` sees those channels closed when it was their last other side.
pub fn thread_ended() {
    let _ = HELD.try_with(|h| h.leave());
}

/// `sync.Channel(n)`: a new shared channel, held by this thread.
pub fn new_channel(buffer: usize) -> Value {
    let core = Arc::new(SharedChan {
        buffer,
        state: Mutex::new(State {
            queue: VecDeque::new(),
            closed: false,
            sent: 0,
            recvd: 0,
            recv: VecDeque::new(),
            send: VecDeque::new(),
            taken: VecDeque::new(),
            threads: Vec::new(),
            in_transit: 0,
            shared: false,
        }),
    });
    Value::Chan(handle(&core))
}

/// This thread's handle on `core`, made if it has none.
fn handle(core: &Arc<SharedChan>) -> Rc<ChanValue> {
    let key = Arc::as_ptr(core) as usize;
    if let Some(ch) = HANDLES.with(|h| h.borrow().get(&key).and_then(Weak::upgrade)) {
        return ch;
    }
    let mut ch = ChanValue::new(core.buffer);
    ch.name = "sync.Channel".into();
    ch.shared = Some(Arc::clone(core));
    let ch = Rc::new(ch);
    HANDLES.with(|h| h.borrow_mut().insert(key, Rc::downgrade(&ch)));
    let me = HELD.with(|h| h.1);
    let mut st = core.lock();
    if !st.threads.contains(&me) {
        st.threads.push(me);
        HELD.with(|h| h.0.borrow_mut().push(Arc::downgrade(core)));
    }
    if st.threads.len() >= 2 {
        st.shared = true;
    }
    ch
}

/// A thread's handle went away (`ChanValue`'s drop). The thread still counts as a
/// side of the channel until it ends: it may get the channel again.
pub fn handle_dropped(core: Arc<SharedChan>) {
    let key = Arc::as_ptr(&core) as usize;
    // at a thread's exit the table may be gone already
    let _ = HANDLES.try_with(|h| {
        if let Ok(mut h) = h.try_borrow_mut() {
            if h.get(&key).is_some_and(|w| w.strong_count() == 0) {
                h.remove(&key);
            }
        }
    });
}

/// `ch` inside a message.
pub fn to_message(core: &Arc<SharedChan>) -> InTransit {
    InTransit::new(core)
}

/// Waits behind `gate` for another thread, which is not a deadlock while it lasts.
fn park(gate: &Gate) -> Result<(), String> {
    let _in_flight = sched::IoGuard::new();
    sched::wait_until_on(Some(gate), || gate.load(Ordering::Acquire))
}

pub const CLOSED: &str = "send on a closed channel";

/// `ch <- v`: waits for room, then (unbuffered) for the value to be taken.
pub fn send(core: &Arc<SharedChan>, v: &Value) -> Result<(), String> {
    let mut msg = Some(Message::from_value(v)?);
    let seq = loop {
        let gate = {
            let mut st = core.lock();
            if st.closed {
                return Err(CLOSED.into());
            }
            if st.queue.len() < core.capacity() {
                st.queue.push_back(msg.take().expect("sent once"));
                st.sent += 1;
                let seq = st.sent;
                wake_one(&mut st.recv);
                if st.queue.len() < core.capacity() {
                    wake_one(&mut st.send);
                }
                break seq;
            }
            let gate = Gate::default();
            add(&mut st.send, Waiter::new(&gate));
            gate
        };
        park(&gate)?;
    };
    sched::note_progress();
    if core.buffer == 0 {
        loop {
            let gate = {
                let mut st = core.lock();
                if st.recvd >= seq || st.closed {
                    return Ok(());
                }
                let gate = Gate::default();
                st.taken.push_back((seq, Waiter::new(&gate)));
                gate
            };
            park(&gate)?;
        }
    }
    Ok(())
}

/// Takes a value if there is one: `Some(None)` when the channel is closed and empty,
/// `None` when it is open and empty.
pub fn try_recv(core: &Arc<SharedChan>) -> Option<Option<Value>> {
    let mut st = core.lock();
    match st.queue.pop_front() {
        Some(m) => {
            st.recvd += 1;
            let recvd = st.recvd;
            while st.taken.front().is_some_and(|(seq, _)| *seq <= recvd) {
                if let Some((_, w)) = st.taken.pop_front() {
                    w.open();
                }
            }
            wake_one(&mut st.send);
            if !st.queue.is_empty() || st.closed {
                wake_one(&mut st.recv);
            }
            drop(st);
            sched::note_progress();
            Some(Some(m.into_value()))
        }
        None if st.closed => Some(None),
        None => None,
    }
}

/// `<-ch`: the next value, or `None` once the channel is closed and empty.
pub fn recv(core: &Arc<SharedChan>) -> Result<Option<Value>, String> {
    loop {
        if let Some(v) = try_recv(core) {
            return Ok(v);
        }
        let gate = {
            let mut st = core.lock();
            if !st.queue.is_empty() || st.closed {
                continue;
            }
            let gate = Gate::default();
            add(&mut st.recv, Waiter::new(&gate));
            gate
        };
        park(&gate)?;
    }
}

/// Queues `v` if there is room (a `select`'s send case): false when full.
pub fn try_send(core: &Arc<SharedChan>, v: &Value) -> Result<bool, String> {
    let msg = Message::from_value(v)?;
    let mut st = core.lock();
    if st.closed {
        return Err(CLOSED.into());
    }
    if st.queue.len() >= core.capacity() {
        return Ok(false);
    }
    st.queue.push_back(msg);
    st.sent += 1;
    wake_one(&mut st.recv);
    drop(st);
    sched::note_progress();
    Ok(true)
}

pub fn ready_recv(core: &Arc<SharedChan>) -> bool {
    let st = core.lock();
    !st.queue.is_empty() || st.closed
}

pub fn ready_send(core: &Arc<SharedChan>) -> bool {
    let st = core.lock();
    st.closed || st.queue.len() < core.capacity()
}

/// A `select` about to park: its gate goes on this side of the channel.
pub fn wait_recv(core: &Arc<SharedChan>, gate: &Gate) {
    add(&mut core.lock().recv, Waiter::new(gate));
}

pub fn wait_send(core: &Arc<SharedChan>, gate: &Gate) {
    add(&mut core.lock().send, Waiter::new(gate));
}

/// A `select` woken for a case it did not take hands the wake-up on.
pub fn pass_on(core: &Arc<SharedChan>, recv_side: bool) {
    let mut st = core.lock();
    if recv_side {
        if !st.queue.is_empty() || st.closed {
            wake_one(&mut st.recv);
        }
    } else if st.closed || st.queue.len() < core.capacity() {
        wake_one(&mut st.send);
    }
}

pub fn len(core: &Arc<SharedChan>) -> usize {
    core.lock().queue.len()
}

pub fn close(core: &Arc<SharedChan>) {
    SharedChan::close_locked(&mut core.lock());
    sched::note_progress();
}

pub fn is_closed(core: &Arc<SharedChan>) -> bool {
    core.lock().closed
}
