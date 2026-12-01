//! Cancelling a round (DESIGN_TYPES §8, decided F): a newer event or edit stops the work
//! still running for an older one, which is answered "content modified" (`E-CANCELLED`), as
//! salsa answers a query whose inputs changed under it.
//!
//! A [`Cancel`] is a flag shared between threads: the host (the web REPL's server, a language
//! server) holds one for each request it runs and sets it when a newer request makes the
//! answer worthless. The work is done [`within`](Cancel::within) it: the evaluator looks at
//! the flag at its step counter (`Ev::spend`, the same place the budget is counted), and once
//! it is set every step is the error `E-CANCELLED`, as every step after a spent budget is
//! `E-TOO-BIG`, so that no part of the compiler that tries another way on an error carries on
//! past it.
//!
//! What a cancelled request leaves behind is what it had finished before the flag was seen:
//! a value worked out is never changed afterwards (`vol.rs`), so a memo kept before the
//! cancel is one a finished request would have kept too. Once the request is cancelled
//! nothing more is kept (`Ev::keeps`): no field, name, member or check found after it, since
//! a part of the compiler that caught the error may have tried another way and found
//! something else. The event runtime (`events.rs`) puts its own state back as it was before
//! the event was handed in, so a cancelled round is as if the event had not been handed in.

use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// The error code of a cancelled request.
pub const CANCELLED: &str = "E-CANCELLED";

/// The message of a cancelled request (the language server protocol's `ContentModified`).
pub const CONTENT_MODIFIED: &str = "content modified: a newer edit or request replaced this one";

/// `left` when the flag counts no steps (it is set only by `cancel`).
const NEVER: u64 = u64::MAX;

struct Inner {
    /// Steps left before the work is cancelled: 0 once it is, `NEVER` when it counts none.
    left: AtomicU64,
}

/// A request's cancellation flag, shared by the host and the work (cheap to clone: the
/// clones are one flag).
#[derive(Clone)]
pub struct Cancel(Arc<Inner>);

impl Default for Cancel {
    fn default() -> Cancel {
        Cancel::new()
    }
}

impl std::fmt::Debug for Cancel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Cancel({})", if self.is_cancelled() { "cancelled" } else { "running" })
    }
}

impl Cancel {
    /// A flag not set.
    pub fn new() -> Cancel {
        Cancel(Arc::new(Inner { left: AtomicU64::new(NEVER) }))
    }

    /// A flag that sets itself once `steps` more steps of work have been taken within it:
    /// a cancel at a step count chosen exactly (the tests cut a round at every step).
    pub fn after_steps(steps: u64) -> Cancel {
        Cancel(Arc::new(Inner { left: AtomicU64::new(steps.min(NEVER - 1)) }))
    }

    /// Sets the flag: the work within it stops at its next step.
    pub fn cancel(&self) {
        self.0.left.store(0, Ordering::Relaxed);
    }

    /// Whether the flag is set.
    pub fn is_cancelled(&self) -> bool {
        self.0.left.load(Ordering::Relaxed) == 0
    }

    /// Does `f` with this flag as the thread's: the evaluator's work in `f` stops once the
    /// flag is set. Inside another `within`, this flag is the thread's until `f` ends.
    pub fn within<T>(&self, f: impl FnOnce() -> T) -> T {
        struct Back(*const Inner);
        impl Drop for Back {
            fn drop(&mut self) {
                CURRENT.with(|c| c.set(self.0));
            }
        }
        // (`self` outlives `f`, and the pointer is put back before `within` returns, even
        // when `f` panics: the thread's pointer is always to a flag alive)
        let _back = Back(CURRENT.with(|c| c.replace(Arc::as_ptr(&self.0))));
        f()
    }
}

thread_local! {
    /// The flag of the work this thread does (`Cancel::within`), or none.
    static CURRENT: Cell<*const Inner> = const { Cell::new(std::ptr::null()) };
}

/// One step of work: whether the thread's flag is set (a flag that counts its steps counts
/// this one).
#[inline]
pub(crate) fn step() -> bool {
    CURRENT.with(|c| {
        let p = c.get();
        if p.is_null() {
            return false;
        }
        // SAFETY: `within` sets the pointer to a flag it holds alive, and puts the one before
        // back when it ends
        let inner = unsafe { &*p };
        let left = inner.left.load(Ordering::Relaxed);
        if left == 0 {
            return true;
        }
        if left != NEVER {
            // (a `cancel` between the load and here wins: the next step sees it)
            let _ = inner.left.compare_exchange(left, left - 1, Ordering::Relaxed, Ordering::Relaxed);
        }
        false
    })
}

/// Whether the work this thread does now can be cancelled (it is done within a flag).
pub fn active() -> bool {
    CURRENT.with(|c| !c.get().is_null())
}

/// Whether the work this thread does now has been cancelled (its flag is set).
pub fn cancelled_now() -> bool {
    CURRENT.with(|c| {
        let p = c.get();
        // SAFETY: as in `step`
        !p.is_null() && unsafe { &*p }.left.load(Ordering::Relaxed) == 0
    })
}

/// The error a cancelled request is answered with.
pub fn cancelled_error(span: proc_macro2::Span) -> crate::Error {
    crate::Error::new(CANCELLED, span, CONTENT_MODIFIED.to_string())
}

/// Whether `e` is the answer of a cancelled request.
pub fn is_cancelled(e: &crate::Error) -> bool {
    e.code == CANCELLED
}
