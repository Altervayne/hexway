//! The hover's rules for previews, apart from any window: what a hover over a
//! bar's buttons asks (wait out the rest, swap the preview up for another
//! button's, start the hide once the pointer leaves the buttons, or nothing
//! at all while a surface holds the focus, Start is open or a button is being
//! dragged), and when a preview's thumbnails may show: once it has arrived,
//! or at once when it is held, never while it fades.

/// What is up off the bar the hover is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Surface {
    Nothing,
    /// A preview, for the slot with this key, on this bar.
    Preview(u64),
    /// A preview on another bar, or one fading out.
    Elsewhere,
    /// A picker, menu or list holding the focus.
    Held,
}

/// What the hover sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct Hover {
    pub(in crate::app) surface: Surface,
    /// Start is open, or a button is being dragged: no preview comes up.
    pub(in crate::app) blocked: bool,
    /// The slot whose rest is being waited out.
    pub(in crate::app) pending: Option<u64>,
    /// The slot with a window the pointer rests on, if any.
    pub(in crate::app) over: Option<u64>,
    /// The hide is already counting.
    pub(in crate::app) hide_armed: bool,
}

/// What a hover asks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct HoverAct {
    /// Stop waiting out a rest.
    pub(in crate::app) stop_wait: bool,
    /// Wait out a rest on this slot.
    pub(in crate::app) wait: Option<u64>,
    /// Put this slot's preview up in place of the one up now.
    pub(in crate::app) swap: Option<u64>,
    pub(in crate::app) stop_hide: bool,
    pub(in crate::app) start_hide: bool,
}

/// What `hover` asks.
pub(in crate::app) fn hover_act(hover: Hover) -> HoverAct {
    let mut act = HoverAct::default();
    if hover.surface == Surface::Held {
        return act;
    }
    let over = hover.over.filter(|_| !hover.blocked);
    match (over, hover.surface) {
        (Some(slot), Surface::Preview(shown)) => {
            act.stop_hide = hover.hide_armed;
            act.swap = (slot != shown).then_some(slot);
        }
        (Some(slot), _) => {
            if hover.pending != Some(slot) {
                act.wait = Some(slot);
            }
        }
        (None, surface) => {
            act.stop_wait = hover.pending.is_some();
            act.start_hide = matches!(surface, Surface::Preview(_)) && !hover.hide_armed;
        }
    }
    act
}

/// Where a preview's motion stands, which decides whether its thumbnails
/// may show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct PreviewMotion {
    arrived: bool,
    closing: bool,
    /// It arrives with a step of its glass, and no timer tells when.
    stepped: bool,
}

impl PreviewMotion {
    /// The surface opened: rising, or at once.
    pub(in crate::app) fn opened(rises: bool) -> PreviewMotion {
        PreviewMotion {
            arrived: !rises,
            closing: false,
            stepped: false,
        }
    }

    /// Rising until the step that ends its arrival.
    pub(in crate::app) fn stepped() -> PreviewMotion {
        PreviewMotion { stepped: true, ..PreviewMotion::opened(true) }
    }

    /// Whether a step of its glass has to end the rise.
    pub(in crate::app) fn waits_for_step(self) -> bool {
        self.stepped && self.is_rising()
    }

    /// The rise ended.
    pub(in crate::app) fn arrive(&mut self) {
        self.arrived = true;
    }

    /// Held as the picker, perhaps mid-rise: it rests where it is now.
    pub(in crate::app) fn hold(&mut self) {
        self.arrived = true;
        self.closing = false;
    }

    /// The fade began.
    pub(in crate::app) fn fade(&mut self) {
        self.closing = true;
    }

    pub(in crate::app) fn is_closing(self) -> bool {
        self.closing
    }

    pub(in crate::app) fn is_rising(self) -> bool {
        !self.arrived && !self.closing
    }

    /// Whether thumbnails show now.
    pub(in crate::app) fn thumbnails_show(self) -> bool {
        self.arrived && !self.closing
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Hover, HoverAct, PreviewMotion, Surface, hover_act};

    fn hover(surface: Surface, over: Option<u64>) -> Hover {
        Hover {
            surface,
            blocked: false,
            pending: None,
            over,
            hide_armed: false,
        }
    }

    #[test]
    fn a_held_surface_is_never_swapped_or_hidden_by_a_hover() {
        assert_eq!(
            hover_act(hover(Surface::Held, Some(2))),
            HoverAct::default()
        );
        assert_eq!(hover_act(hover(Surface::Held, None)), HoverAct::default());
    }

    #[test]
    fn a_rest_is_waited_out_once_and_a_preview_up_swaps_at_once() {
        assert_eq!(hover_act(hover(Surface::Nothing, Some(2))).wait, Some(2));
        let waiting = Hover {
            pending: Some(2),
            ..hover(Surface::Nothing, Some(2))
        };
        assert_eq!(hover_act(waiting), HoverAct::default());
        assert_eq!(hover_act(hover(Surface::Preview(1), Some(2))).swap, Some(2));
        assert_eq!(hover_act(hover(Surface::Preview(2), Some(2))).swap, None);
    }

    #[test]
    fn leaving_the_buttons_starts_the_hide_once() {
        let left = hover_act(hover(Surface::Preview(1), None));
        assert!(left.start_hide);
        let again = Hover {
            hide_armed: true,
            ..hover(Surface::Preview(1), None)
        };
        assert!(
            !hover_act(again).start_hide,
            "the hide is not restarted on every move"
        );
        let back = Hover {
            hide_armed: true,
            ..hover(Surface::Preview(1), Some(1))
        };
        assert!(hover_act(back).stop_hide);
    }

    #[test]
    fn start_or_a_drag_stops_a_rest_and_brings_nothing_up() {
        let blocked = Hover {
            blocked: true,
            pending: Some(3),
            ..hover(Surface::Nothing, Some(3))
        };
        let act = hover_act(blocked);
        assert!(act.stop_wait);
        assert_eq!(act.wait, None);
    }

    #[test]
    fn a_hold_mid_rise_shows_the_thumbnails_and_a_fade_hides_them() {
        let mut motion = PreviewMotion::opened(true);
        assert!(!motion.thumbnails_show());
        motion.hold();
        assert!(
            motion.thumbnails_show(),
            "held mid-rise, the thumbnails show"
        );
        motion.fade();
        assert!(!motion.thumbnails_show());
        let mut stepped = PreviewMotion::stepped();
        assert!(stepped.waits_for_step() && !stepped.thumbnails_show());
        stepped.arrive();
        assert!(!stepped.waits_for_step() && stepped.thumbnails_show());
        let mut rising = PreviewMotion::opened(true);
        assert!(!rising.waits_for_step(), "its timer ends it");
        rising.arrive();
        assert!(rising.thumbnails_show());
        assert!(PreviewMotion::opened(false).thumbnails_show());
    }
}
