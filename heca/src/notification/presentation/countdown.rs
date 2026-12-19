//! A private, backwards-compatible extension of the visible notification message.
use super::{NotificationView, entry_view, toast_spec};
use crate::notification::{AppNotification, NotificationId};
use heca_grid_ui::{ToastClock, ToastSpec};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct WireNotification {
    #[serde(flatten)]
    pub view: NotificationView,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    countdown: Option<CountdownSample>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct CountdownSample {
    repeats: u32,
    remaining: Duration,
    paused: bool,
    // A hold may begin and end between two coalesced snapshots.
    extended: Duration,
}

impl WireNotification {
    pub(crate) fn sample(n: &AppNotification, now: Instant, hold: Option<Instant>) -> Self {
        let view = entry_view(n);
        let countdown = view
            .auto_dismiss
            .zip(n.expires_at())
            .zip(n.visible_since())
            .map(|((total, deadline), since)| CountdownSample {
                repeats: n.repeats,
                remaining: deadline
                    .saturating_duration_since(hold.unwrap_or(now).max(since))
                    .min(total),
                paused: hold.is_some(),
                extended: deadline
                    .saturating_duration_since(since)
                    .saturating_sub(total),
            });
        Self { view, countdown }
    }
}

/// One window's copy. The wire never carries a process-local `Instant`.
#[derive(Debug)]
pub(crate) struct ReceivedNotification {
    wire: WireNotification,
    clock: Option<ToastClock>,
}

impl std::ops::Deref for ReceivedNotification {
    type Target = NotificationView;
    fn deref(&self) -> &NotificationView {
        &self.wire.view
    }
}

impl ReceivedNotification {
    pub(crate) fn update(visible: &mut Vec<Self>, incoming: Vec<WireNotification>, now: Instant) {
        let mut previous: std::collections::HashMap<NotificationId, Self> =
            visible.drain(..).map(|n| (n.id, n)).collect();
        visible.extend(incoming.into_iter().map(|wire| {
            let old = match previous.remove(&wire.view.id) {
                Some(old)
                    if old
                        .wire
                        .countdown
                        .zip(wire.countdown)
                        .is_some_and(|(old, new)| old.repeats > new.repeats) =>
                {
                    return old;
                }
                old => old,
            };
            let clock = match (wire.countdown, old.as_ref()) {
                (Some(new), Some(old))
                    if old.wire.countdown.is_some_and(|s| {
                        (s.repeats, s.paused, s.extended) == (new.repeats, new.paused, new.extended)
                    }) && old.auto_dismiss == wire.view.auto_dismiss =>
                {
                    old.clock
                }
                (Some(s), _) if s.paused => Some(ToastClock::Paused(s.remaining)),
                (Some(s), _) => Some(ToastClock::Running {
                    sampled_at: now,
                    remaining: s.remaining,
                }),
                (None, _) => None,
            };
            Self { wire, clock }
        }));
    }

    pub(crate) fn toast(&self) -> (ToastSpec, Option<ToastClock>) {
        (toast_spec(self), self.clock)
    }
}
