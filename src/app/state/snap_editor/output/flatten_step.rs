//! Drawing an editor's document flat: an output's flatten one part per
//! turn, asking for the next.

// -- Crate Imports --
use super::super::super::AppState;
use super::super::EditorInstance;
use super::drive::Effect;
use super::line::Why;
use crate::platform::SystemEvent;
use crate::ui::BaseStill;

impl EditorInstance {
    /// The still the document is drawn over.
    pub(super) fn base_still(&self) -> BaseStill<'_> {
        BaseStill {
            key: EditorInstance::key_of(self.serial),
            size: (self.base.width(), self.base.height()),
            bgra: self.base.bytes(),
            scale: self.view.capture_scale(),
        }
    }
}

impl AppState {
    /// Draw the next part of editor `editor`'s flatten; with the picture
    /// whole, hand its job on, else ask for the next turn.
    pub(super) fn step_flatten(&mut self, editor: u32) {
        let lost = self.render_device_lost;
        let Some(instance) = self.snap_editors.open.iter().find(|instance| instance.serial == editor) else {
            return;
        };
        let Some(output) = self.snap_editors.outputs.each.iter_mut().find(|output| output.editor == editor) else {
            return;
        };
        let stepped = match output.flatten_mut() {
            Some(_) if lost => {
                eprintln!("hexway: the render device is lost, so the edited image was not drawn; nothing was output");
                let effect = output.fail(Why::NotDrawn);
                return self.carry_out(editor, effect);
            }
            Some(flatten) => flatten.step(&self.render_device, &instance.document, instance.base_still()).map_err(|error| error.to_string()),
            None => return,
        };
        let effect = match stepped {
            Ok(Some(image)) => output.flattened(image).map_or(Effect::Quiet, Effect::Job),
            Ok(None) => match self.host.handle().worker_poster().post_signal(SystemEvent::WorkResultsReady) {
                Ok(()) => Effect::Quiet,
                Err(error) => {
                    eprintln!("hexway: the edited image's next part could not be asked for: {error}");
                    output.fail(Why::NotDrawn)
                }
            },
            Err(reason) => {
                eprintln!("hexway: the edited image could not be drawn ({reason}); nothing was output");
                output.fail(Why::NotDrawn)
            }
        };
        self.carry_out(editor, effect);
    }
}
