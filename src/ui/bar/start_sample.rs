//! The Start button as a bar last laid it out, for a preview: the slice holds
//! its element, its container, the bar's size and the spec it was laid out
//! with, copied from the live bar and never fitted again, so a preview shows
//! the very form that bar shows. A sample is a bar of its own built from that
//! spec, holding the one element, and painted by the bar's own painter at
//! rest, pointed at, or with Start open. It takes no pointer and runs no
//! timer.

// -- Crate Imports --
use super::Bar;
use super::layout::{BarLayout, Container, LayoutModule, PlacedElement, TrayFit, Zone, lay_out_zones};
use super::spec::{BarSpec, ModuleKind, Orientation};
use super::veil::paint_veil;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{DpiScale, Error as RenderError, LogicalRect, LogicalSize, RenderContext};
use crate::ui::start::IconRequest;
use crate::ui::widgets::StartPicture;

/// How far past the button, along the bar, a view shows: an island's shadow
/// and the band around a docked button.
const VIEW_MARGIN: f32 = 12.0;

/// The Start button as a bar's last layout placed it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StartSlice {
    element: PlacedElement,
    container: Container,
    bar_size: LogicalSize,
    spec: BarSpec,
}

impl StartSlice {
    /// The stretch of the bar a view shows, in the bar's own coordinates: the
    /// bar's whole band, and along it the button, an island whole, with
    /// a margin each side, kept on the bar.
    pub fn view(&self) -> LogicalRect {
        let island = self.container.kind.floats();
        let button = if island { self.container.bounds } else { self.element.visual };
        let size = self.bar_size;
        match self.spec.orientation() {
            Orientation::Horizontal => LogicalRect {
                left: (button.left - VIEW_MARGIN).max(0.0),
                top: self.spec.headroom(),
                right: (button.right + VIEW_MARGIN).min(size.width),
                bottom: size.height,
            },
            Orientation::Vertical => LogicalRect {
                left: 0.0,
                top: (button.top - VIEW_MARGIN).max(0.0),
                right: size.width,
                bottom: (button.bottom + VIEW_MARGIN).min(size.height),
            },
        }
    }

    /// Whether the button shows its compact form, with no search field.
    pub fn compact(&self) -> bool {
        self.element.compact
    }

    /// The Start button of a bar of `spec`, `length` long along a 1920 by
    /// 1080 screen, with no window on it.
    #[cfg(test)]
    pub(in crate::ui) fn laid_out(spec: BarSpec, length: f32) -> Option<StartSlice> {
        let mut bar = Bar::new(spec, Catalog::english());
        bar.bar_size = super::layout_tests::bar_size(&spec, length, 1080.0);
        bar.laid_out_start_slice()
    }
}

/// One still view of the button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartView {
    Rest,
    Pointed,
    Open,
}

/// The Start button of `layout`, on a bar of `bar_size` laid out to `spec`.
fn slice_of(layout: &BarLayout, bar_size: LogicalSize, spec: BarSpec) -> Option<StartSlice> {
    if bar_size.width <= 0.0 || bar_size.height <= 0.0 {
        return None;
    }
    let element = *layout.elements.iter().find(|element| element.kind == ModuleKind::StartButton)?;
    let container = *layout.containers.get(element.container)?;
    Some(StartSlice {
        element: PlacedElement { container: 0, ..element },
        container,
        bar_size,
        spec,
    })
}

impl Bar {
    /// The Start button as the last frame laid it out; `None` before the
    /// first frame, or on a bar without one. A spread dock's is the floating
    /// one's, which a sample of its button is cut to.
    pub fn start_slice(&self) -> Option<StartSlice> {
        if self.is_spread() {
            return self.laid_out_start_slice();
        }
        slice_of(&self.layout, self.bar_size, self.spec)
    }

    /// The Start button as this bar lays it out now, painting nothing: for a
    /// bar kept hidden, whose last frame may be old.
    pub fn laid_out_start_slice(&self) -> Option<StartSlice> {
        let zones: [Vec<LayoutModule>; 3] = [Zone::Start, Zone::Center, Zone::End].map(|zone| self.modules_for(zone));
        let tray = {
            let shown = self.status.tray.borrow();
            TrayFit { icons: shown.on_bar.len(), hidden: !shown.hidden.is_empty() }
        };
        let zones = [&zones[0][..], &zones[1][..], &zones[2][..]];
        let layout = lay_out_zones(&self.spec, self.bar_size, zones, &self.window_list_input(), tray);
        slice_of(&layout, self.bar_size, self.spec)
    }
}

/// A bar of its own holding only a slice's Start button.
pub struct StartSample {
    bar: Bar,
}

impl StartSample {
    /// A sample of `slice`, its words in `catalog`'s language.
    pub fn new(slice: &StartSlice, catalog: &'static Catalog) -> StartSample {
        let mut bar = Bar::new(slice.spec, catalog);
        bar.layout = BarLayout {
            containers: vec![slice.container],
            elements: vec![slice.element],
            ..BarLayout::default()
        };
        bar.bar_size = slice.bar_size;
        StartSample { bar }
    }

    /// What the button shows in place of the logo.
    pub fn set_picture(&self, picture: Option<StartPicture>) {
        self.bar.set_start_picture(picture);
    }

    /// The decoded picture the button draws at `scale`, if it draws one.
    pub fn wanted_picture(&self, scale: DpiScale) -> Option<IconRequest> {
        self.bar.wanted_start_picture(scale)
    }

    /// Paint `view` of the button in the bar's own coordinates: the bar's
    /// base where a docked bar's frame clears to it, the bar's own drawing,
    /// then the veil a pointer leaves on it.
    pub fn paint(&mut self, context: &mut RenderContext<'_>, palette: &Palette, view: StartView) -> Result<(), RenderError> {
        let path = self.bar.layout.elements.first().map(|element| element.path);
        self.bar.interaction.hovered = path.filter(|_| view == StartView::Pointed);
        self.bar.start_open = view == StartView::Open;
        if !self.bar.spec.is_islands() {
            let size = self.bar.bar_size;
            let base = LogicalRect { left: 0.0, top: 0.0, right: size.width, bottom: size.height };
            context.fill_rect(base, palette.surface_base)?;
        }
        let layout = &self.bar.layout;
        self.bar.paint_layout_over(context, palette, layout, Some(layout))?;
        match self.bar.hovered_plate(palette) {
            Some((shape, strength)) => paint_veil(context, &shape, strength, palette),
            None => Ok(()),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{StartSample, StartView, VIEW_MARGIN};
    use crate::config::{BarForm, BarStyle, BarWidth, DockEdge, StartButtonSearch};
    use crate::locale::Catalog;
    use crate::ui::bar::layout_tests::{bar_size, spec};
    use crate::ui::bar::{Bar, BarSpec};

    fn bar(spec: BarSpec, length: f32) -> Bar {
        let mut bar = Bar::new(spec, Catalog::english());
        bar.bar_size = bar_size(&spec, length, 1080.0);
        bar
    }

    #[test]
    fn a_slice_is_the_button_as_laid_out_with_the_bar_s_thickness_and_a_margin_along_it() {
        let docked = spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim);
        assert_eq!(Bar::new(docked, Catalog::english()).start_slice(), None, "before the first frame");
        let mut live = bar(docked, 1920.0);
        let slice = live.laid_out_start_slice().expect("a Start button");
        assert!(!slice.compact(), "the field, with room");
        let view = slice.view();
        assert_eq!((view.top, view.bottom), (0.0, live.bar_size.height));
        assert_eq!(view.left, 0.0, "kept on the bar");
        assert_eq!(view.right, slice.element.visual.right + VIEW_MARGIN);
        live.layout = super::BarLayout { containers: vec![slice.container], elements: vec![slice.element], ..Default::default() };
        assert_eq!(live.start_slice(), Some(slice), "the last frame's, copied");
        let off = BarSpec { start_search: StartButtonSearch::Off, ..docked };
        assert!(bar(off, 1920.0).laid_out_start_slice().expect("a Start button").compact(), "the field off");
        let side = spec(DockEdge::Left, BarForm::Islands, BarStyle::Console, 48.0, BarWidth::Slim);
        let side_bar = bar(side, 1080.0);
        let slice = side_bar.laid_out_start_slice().expect("a Start button");
        let (view, island) = (slice.view(), slice.container.bounds);
        assert!(slice.compact(), "a slim side bar");
        assert_eq!((view.left, view.right), (0.0, side_bar.bar_size.width), "the bar's whole width");
        assert!(view.top <= island.top && view.bottom == island.bottom + VIEW_MARGIN, "an island whole: {view:?}");
    }

    #[test]
    fn a_sample_holds_the_one_button_and_shows_the_view_it_paints() {
        let docked = spec(DockEdge::Bottom, BarForm::Islands, BarStyle::Premium, 48.0, BarWidth::Slim);
        let slice = bar(docked, 1366.0).laid_out_start_slice().expect("a Start button");
        let sample = StartSample::new(&slice, Catalog::english());
        assert_eq!(sample.bar.layout.elements.len(), 1);
        assert_eq!(sample.bar.layout.elements[0].container, 0);
        assert_eq!(sample.bar.start_slice(), Some(slice), "a sample is its slice");
        assert_ne!(StartView::Rest, StartView::Open);
    }
}
