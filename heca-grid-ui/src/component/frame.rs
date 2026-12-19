//! One coalesced frame requester, shared by widgets and their background jobs.

use std::{
    cell::RefCell,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

struct Request {
    callback: Box<dyn Fn() + Send + Sync>,
    pending: AtomicBool,
    /// Whether repeated requests fold into one until the host serves it. The window's own
    /// requester does; one that also marks a widget ([`FrameWake::marking`]) must run every time.
    coalesce: bool,
}

/// A window's frame requester. Capture on the UI thread and send to background work.
#[derive(Clone, Default)]
pub struct FrameWake(Option<Arc<Request>>);

impl FrameWake {
    /// Ask for one frame. Repeated requests coalesce until the host serves it.
    pub fn request(&self) {
        if let Some(request) = &self.0
            && (!request.coalesce || !request.pending.swap(true, Ordering::AcqRel))
        {
            (request.callback)();
        }
    }

    /// **This requester, which also raises `arrived`** — what background work hands back to a
    /// widget whose result it is: the widget's base sees the flag on the next frame and lays the
    /// widget out again ([`Base::layout_wake`](crate::Base::layout_wake)).
    pub(crate) fn marking(&self, arrived: Arc<AtomicBool>) -> Self {
        let window = self.clone();
        Self(Some(Arc::new(Request {
            callback: Box::new(move || {
                arrived.store(true, Ordering::Release);
                window.request();
            }),
            pending: AtomicBool::new(false),
            coalesce: false,
        })))
    }
    pub(crate) fn same(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}

thread_local! { static FRAME: RefCell<FrameWake> = RefCell::new(FrameWake::default()); }

/// Install this window's redraw callback. It must be safe for a background job to call.
pub fn install_frame_request(f: impl Fn() + Send + Sync + 'static) {
    FRAME.with(|frame| {
        *frame.borrow_mut() = FrameWake(Some(Arc::new(Request {
            callback: Box::new(f),
            pending: AtomicBool::new(false),
            coalesce: true,
        })))
    });
}
/// Put a captured requester back — what a [`WindowContext`](crate::WindowContext) does when its
/// window's turn comes.
pub(crate) fn set_frame_waker(wake: FrameWake) {
    FRAME.with(|frame| *frame.borrow_mut() = wake);
}

/// Capture this window's requester. A no-op before installation, including headless tests.
pub fn frame_waker() -> FrameWake {
    FRAME.with(|frame| frame.borrow().clone())
}

/// A UI effect requests frames from its observing window, even if another window writes the
/// signal. The observer doesn't keep a closed window alive or change the current host context.
pub(crate) fn observe_frame<T: 'static>(observe: impl Fn(Option<T>, &FrameWake) -> T + 'static) {
    let owner = observing_window();
    heca_reactive::create_effect(move |previous| observe(previous, &owner()));
}

fn observing_window() -> impl Fn() -> FrameWake {
    let owner = FRAME.with_borrow(|wake| wake.0.as_ref().map(Arc::downgrade).unwrap_or_default());
    move || FrameWake(owner.upgrade())
}

pub(super) fn observe_changes<T: PartialEq + 'static>(
    initial: heca_reactive::Initial,
    read: impl Fn() -> T + 'static,
    changed: impl Fn(Option<&T>, &T, &FrameWake) + 'static,
) {
    let owner = observing_window();
    heca_reactive::create_effect_with(initial, read, move |old, value| {
        changed(old, value, &owner())
    });
}

/// Request a redraw through the same mechanism background jobs use.
pub fn request_frame() {
    frame_waker().request();
}
/// Re-arm the requester. [`super::PaintCx::new`] does this for every paint pass;
/// a host may also call it when serving a request without painting.
pub fn frame_served() {
    if let Some(request) = frame_waker().0 {
        request.pending.store(false, Ordering::Release);
    }
}
