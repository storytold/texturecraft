use std::sync::MutexGuard;

use super::{AtomicBool, Mutex, Ordering, PoisonError, SceneSync};

/// Dropped updates kept for the next drawn view; one more releases them all and the next sync sends everything again
const MAX_DROPPED: usize = 4;

/// Scene updates whose view callback egui dropped unpainted, as it drops the shapes of a pass it discards
/// (`Context::request_discard`). The link already counts each one's work as sent, so the next prepared view applies
/// them, oldest first, before its own: sending everything again instead would restart the layer compositor on every
/// frame whose first pass is discarded, and it would never finish.
#[derive(Default)]
pub(crate) struct DroppedSyncs {
    kept: Mutex<Kept>,
    /// The window to wake when an update is kept: an idle window draws no view to apply it, so the edit would not show
    /// until something else (a pointer move over a control, a dialog) drew a frame.
    wake: Option<egui::Context>,
}

#[derive(Default)]
struct Kept {
    syncs: Vec<SceneSync>,
    /// The window was asked for a frame since the queue was last empty
    woken: bool,
    /// The latest update handed to a view callback ([`DroppedSyncs::hand_over`]), while that callback is neither
    /// drawn nor dropped: it applies the kept updates when it is drawn, or keeps its own and wakes the window
    waiting: Option<u64>,
    handed_over: u64,
}

impl DroppedSyncs {
    /// Kept updates that wake `ctx`'s window, so a view drawn in its next frame applies them.
    pub(crate) fn waking(ctx: egui::Context) -> Self {
        DroppedSyncs { kept: Mutex::default(), wake: Some(ctx) }
    }

    /// Asks the window for another frame, in which a drawn view applies the kept updates or, once they were released,
    /// the sync sends everything again.
    fn wake(&self) {
        if let Some(ctx) = &self.wake {
            ctx.request_repaint();
        }
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `sync` as a view callback carries it, now the latest one a drawn view can apply.
    pub(crate) fn hand_over(&self, sync: SceneSync) -> SceneSync {
        let mut kept = self.kept();
        kept.handed_over += 1;
        kept.waiting = Some(kept.handed_over);

        SceneSync { handed_over: kept.handed_over, ..sync }
    }

    /// Keeps `sync` for the next drawn view. With too many waiting (no view is drawn) it releases them all and raises
    /// `lost` ([`super::GpuLink::lost`]), so the next sync sends everything again.
    ///
    /// The window is woken once while updates wait, and not while a later view callback is still to be drawn: egui
    /// drops a discarded pass's callback before it draws the next pass, so waking there would run a frame, discard a
    /// pass and wake again for as long as the window is open. Draining the queue or overflowing it resets the wake, and
    /// an overflow always wakes the window, for that next sync.
    pub(super) fn keep(&self, sync: SceneSync, lost: &AtomicBool) {
        let (wake, released) = {
            let mut kept = self.kept();
            if kept.waiting == Some(sync.handed_over) {
                kept.waiting = None;
            }

            if kept.syncs.len() < MAX_DROPPED {
                let wake = !kept.woken && kept.waiting.is_none();
                kept.syncs.push(sync);
                kept.woken |= wake;
                (wake, None)
            } else {
                // No view still to be drawn carries the released updates: only the next frame's sync sends them again
                kept.woken = false;
                (true, Some((std::mem::take(&mut kept.syncs), sync)))
            }
        };

        if let Some(released) = released {
            lost.store(true, Ordering::Release);
            drop(released);
        }

        if wake {
            self.wake();
        }
    }

    /// The updates a drawn view applies: the kept ones, oldest first, leaving none, then the one it `carried`.
    pub(super) fn take(&self, carried: Option<SceneSync>) -> Vec<SceneSync> {
        let mut kept = self.kept();
        kept.woken = false;
        let mut syncs = std::mem::take(&mut kept.syncs);
        if let Some(sync) = carried {
            if kept.waiting == Some(sync.handed_over) {
                kept.waiting = None;
            }
            syncs.push(sync);
        }

        syncs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs passes of `ctx` until it asks for no further frame, as an idle window does.
    fn settle(ctx: &egui::Context) {
        for _ in 0..8 {
            // The output's texture changes have no renderer to go to
            ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        }
    }

    /// Guards #1340: an update dropped with a discarded pass is applied only by a drawn view, so the first one kept
    /// wakes an idle window; more kept before a view takes them do not, so views never drawn cannot keep it drawing
    #[test]
    fn the_first_dropped_update_wakes_an_idle_window_and_later_ones_do_not() {
        let ctx = egui::Context::default();
        let dropped = DroppedSyncs::waking(ctx.clone());
        let lost = AtomicBool::new(false);
        settle(&ctx);
        assert!(!ctx.has_requested_repaint(), "the window is idle before the drop");

        dropped.keep(SceneSync::default(), &lost);
        assert!(ctx.has_requested_repaint(), "a kept update wakes the idle window");

        settle(&ctx);
        dropped.keep(SceneSync::default(), &lost);
        assert!(!ctx.has_requested_repaint(), "updates kept while others wait do not wake it again");

        assert!(!dropped.take(None).is_empty());
        settle(&ctx);
        dropped.keep(SceneSync::default(), &lost);
        assert!(ctx.has_requested_repaint(), "once a view took them, the next kept update wakes it again");
    }

    /// egui drops a discarded pass's view before it draws the next pass's, which applies both updates: the window has
    /// nothing left to draw and stays idle
    #[test]
    fn a_dropped_update_does_not_wake_the_window_while_a_later_view_is_still_to_be_drawn() {
        let ctx = egui::Context::default();
        let dropped = DroppedSyncs::waking(ctx.clone());
        let lost = AtomicBool::new(false);
        settle(&ctx);

        let discarded = dropped.hand_over(SceneSync::default());
        let drawn = dropped.hand_over(SceneSync::default());
        dropped.keep(discarded, &lost);
        assert!(!ctx.has_requested_repaint(), "the later view applies the dropped update");
        assert_eq!(dropped.take(Some(drawn)).len(), 2);

        // A callback something else retained is dropped only now: no view is left to apply its update
        dropped.keep(dropped.hand_over(SceneSync::default()), &lost);
        assert!(ctx.has_requested_repaint(), "with no later view, the kept update wakes the idle window");
    }

    /// A later view that is dropped too wakes the window for both, in the order the passes made them
    #[test]
    fn updates_of_two_discarded_passes_wake_the_window_when_the_last_is_dropped() {
        let ctx = egui::Context::default();
        let dropped = DroppedSyncs::waking(ctx.clone());
        let lost = AtomicBool::new(false);
        settle(&ctx);

        let first = dropped.hand_over(SceneSync::default());
        let second = dropped.hand_over(SceneSync::default());
        dropped.keep(first, &lost);
        assert!(!ctx.has_requested_repaint());
        dropped.keep(second, &lost);
        assert!(ctx.has_requested_repaint(), "no view is left to apply them");
        assert_eq!(dropped.take(None).iter().map(|sync| sync.handed_over).collect::<Vec<_>>(), [1, 2]);
    }

    /// The last of more dropped updates than are kept releases them all, and still wakes the window to send everything
    /// again
    #[test]
    fn an_overflow_wakes_the_window_when_no_drop_before_it_did() {
        let ctx = egui::Context::default();
        let dropped = DroppedSyncs::waking(ctx.clone());
        let lost = AtomicBool::new(false);
        settle(&ctx);

        let updates: Vec<_> = (0..=MAX_DROPPED).map(|_| dropped.hand_over(SceneSync::default())).collect();
        for update in updates {
            assert!(!ctx.has_requested_repaint(), "a later view is still to be drawn");
            dropped.keep(update, &lost);
        }

        assert!(lost.load(Ordering::Acquire));
        assert!(ctx.has_requested_repaint(), "no view is left, and the next sync has to send everything");
    }

    /// The view still to be drawn carries only its own update, not the released ones: they need one more frame, whose
    /// sync sends everything again
    #[test]
    fn an_overflow_wakes_the_window_while_a_later_view_is_still_to_be_drawn() {
        let ctx = egui::Context::default();
        let dropped = DroppedSyncs::waking(ctx.clone());
        let lost = AtomicBool::new(false);
        // Frames of a window that draws no view
        for _ in 0..MAX_DROPPED {
            dropped.keep(dropped.hand_over(SceneSync::default()), &lost);
        }
        settle(&ctx);

        let discarded = dropped.hand_over(SceneSync::default());
        let drawn = dropped.hand_over(SceneSync::default());
        dropped.keep(discarded, &lost);

        assert!(lost.load(Ordering::Acquire));
        assert!(ctx.has_requested_repaint(), "the drawn view cannot apply what the overflow released");
        assert_eq!(dropped.take(Some(drawn)).len(), 1);
    }

    #[test]
    fn overflowing_then_draining_the_queue_releases_every_mesh() {
        let dropped = DroppedSyncs::default();
        let lost = AtomicBool::new(false);
        let mut meshes = Vec::new();

        for id in 0..=MAX_DROPPED {
            let mesh = std::sync::Arc::new(texturecraft_engine::geom::primitives::plane(1.0, 1));
            meshes.push(std::sync::Arc::downgrade(&mesh));
            dropped.keep(SceneSync { mesh: Some((mesh, id as u64)), ..SceneSync::default() }, &lost);
        }

        assert!(lost.load(Ordering::Acquire), "overflow asks the link to send the scene again");
        assert!(dropped.take(None).is_empty());
        assert!(meshes.iter().all(|mesh| mesh.upgrade().is_none()), "overflow releases all pending meshes");

        for id in 0..MAX_DROPPED {
            let mesh = std::sync::Arc::new(texturecraft_engine::geom::primitives::plane(1.0, 1));
            meshes.push(std::sync::Arc::downgrade(&mesh));
            dropped.keep(SceneSync { mesh: Some((mesh, id as u64)), ..SceneSync::default() }, &lost);
        }

        let kept = dropped.take(None);
        assert!(kept.iter().enumerate().all(|(id, sync)| sync.mesh.as_ref().is_some_and(|(_, mesh_id)| *mesh_id == id as u64)));
        assert_eq!(kept.len(), MAX_DROPPED);
        drop(kept);

        assert!(dropped.take(None).is_empty());
        assert!(meshes.iter().all(|mesh| mesh.upgrade().is_none()), "applying and releasing the batch releases each mesh");
    }
}
