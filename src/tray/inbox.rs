//! What the tray thread makes of one payload it received, before anything
//! is forwarded: an icon message goes to the model and the app hears the
//! model's verdict at once; a rect request is answered from the bar's
//! layout; an appbar message waits for Explorer's own answer; anything else
//! is answered with nothing. How each then travels is `routing`.

// -- Crate Imports --
use super::forward::{Routing, routing};
use super::identity::TrayFacts;
use super::model::TrayModel;
use super::rect_answer::{RectBook, answer_rect};
use super::rect_request::decode_rect_request;
use super::wire::PayloadKind;

/// What a payload got: the reply, when Hexway gives it, and how it travels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Taken {
    /// `None` when the reply is Explorer's.
    pub(crate) reply: Option<isize>,
    pub(crate) routing: Routing,
    /// The message named an icon the tray never heard added: its add went
    /// to Explorer's tray while that was first.
    pub(crate) missed: bool,
}

/// Take a payload of `kind`.
pub(crate) fn take_payload<P: Clone>(
    kind: Option<PayloadKind>,
    bytes: &[u8],
    (model, book): (&mut TrayModel<P>, &RectBook),
    facts: &dyn TrayFacts,
    copy_picture: &mut dyn FnMut(u32) -> Option<P>,
) -> Taken {
    let mut missed = false;
    let reply = match kind {
        Some(PayloadKind::Icon) => {
            let received = model.receive(bytes, facts, copy_picture);
            missed = received == Err(super::admission::Refusal::Unknown);
            Some(isize::from(received.is_ok()))
        }
        Some(PayloadKind::IconRect) => Some(
            decode_rect_request(bytes)
                .ok()
                .and_then(|request| answer_rect(model, book, &request))
                .map_or(0, |reply| reply as isize),
        ),
        Some(PayloadKind::Appbar) => None,
        None => Some(0),
    };
    Taken { reply, routing: routing(kind), missed }
}
