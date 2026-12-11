use super::*;

/// What a plot group tells the app.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlotMessage {
    /// The cursor is over x (or left the plots): moves the synced crosshair.
    Hover(Option<f64>),
    /// The selection band changed while dragging; `None` clears it.
    Band(Option<(f64, f64)>),
    /// Enter: zoom to the band and push a level.
    ZoomIn,
    /// Esc: clear the band, else pop one level.
    Back,
    /// Shift+Esc or double-click: back to the full range.
    Reset,
    /// A breadcrumb was clicked: jump to that level (0 = full range).
    Jump(usize),
    /// Wheel / pan: set the current window without adding a stack level (at the full range this pushes one).
    Window((f64, f64)),
    /// Cmd/Ctrl + scroll (iced delivers no pinch): zoom x about the cursor. The first event of a gesture pushes a level; the
    /// rest edit it, and [`PlotMessage::PinchEnd`] (the modifier released) closes it.
    Pinch((f64, f64)),
    /// The pinch gesture ended: a level equal to the one below (or the full range) is dropped again.
    PinchEnd,
    /// A click on a count chip of folded events: zoom to this range (clamped to the full one) and push a level, so Esc steps
    /// back.
    ZoomTo((f64, f64)),
    /// A click on an editable panel's chrome: the panel's index, what was clicked and the chip's rectangle in the plot canvas.
    Panel(usize, PanelAction, Rectangle),
}

/// The PlotZoom state of one linked group: the stack of x ranges (level 0 is the full range), the selection band and
/// the hover x. Each view keeps its own.
#[derive(Debug, Clone, PartialEq)]
pub struct PlotState {
    full: (f64, f64),
    stack: Vec<(f64, f64)>,
    band: Option<(f64, f64)>,
    hover: Option<f64>,
    /// A Cmd/Ctrl + scroll zoom is in progress: its level is on top of the stack until the modifier is released.
    pinching: bool,
}

impl PlotState {
    /// A state showing the whole of `full`.
    pub fn new(full: (f64, f64)) -> Self {
        PlotState { full, stack: vec![full], band: None, hover: None, pinching: false }
    }

    /// A state for `group`, showing all of it.
    pub fn for_group(group: &PlotGroup) -> Self {
        Self::new(group.x_extent())
    }

    /// New data arrived with a different full range (a re-run): returns to the full view and drops the band.
    pub fn set_full(&mut self, full: (f64, f64)) {
        if full != self.full {
            *self = PlotState { hover: self.hover, ..PlotState::new(full) };
        }
    }

    /// The full x range.
    pub fn full(&self) -> (f64, f64) {
        self.full
    }

    /// The x window the plots show (top of the stack).
    pub fn window(&self) -> (f64, f64) {
        *self.stack.last().unwrap_or(&self.full)
    }

    /// The zoom levels, widest first; the breadcrumb.
    pub fn levels(&self) -> &[(f64, f64)] {
        &self.stack
    }

    /// Number of levels (1 = full range).
    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    /// Whether the window is narrower than the full range.
    pub fn is_zoomed(&self) -> bool {
        self.stack.len() > 1
    }

    /// The selection band, if any.
    pub fn band(&self) -> Option<(f64, f64)> {
        self.band
    }

    /// The x under the (possibly external) crosshair, for "values at cursor" panels and linked views.
    pub fn hover_x(&self) -> Option<f64> {
        self.hover
    }

    /// Moves the crosshair, e.g. when a number in the results panel is clicked ("every number moves the crosshair").
    pub fn set_hover(&mut self, x: Option<f64>) {
        self.hover = x.filter(|x| x.is_finite());
    }

    fn min_span(&self) -> f64 {
        (self.full.1 - self.full.0).abs() * MIN_SPAN_FRAC
    }

    /// Applies a message from the plots, the header or the keyboard.
    pub fn update(&mut self, message: PlotMessage) {
        match message {
            PlotMessage::Hover(x) => self.set_hover(x),
            PlotMessage::Band(band) => {
                let (w0, w1) = self.window();
                self.band = band.map(|(a, b)| (a.min(b).max(w0), a.max(b).min(w1))).filter(|(a, b)| b - a > self.min_span());
            }
            PlotMessage::ZoomIn => {
                if let Some(band) = self.band.take() {
                    self.stack.push(band);
                }
            }
            PlotMessage::Back => {
                if self.band.take().is_none() && self.stack.len() > 1 {
                    self.stack.pop();
                }
            }
            PlotMessage::Reset => {
                self.band = None;
                self.stack.truncate(1);
            }
            PlotMessage::Jump(level) => {
                self.band = None;
                self.stack.truncate(level.saturating_add(1).clamp(1, self.stack.len()));
            }
            PlotMessage::ZoomTo(w) => {
                let w = self.clamp_window(w);
                if (w.1 - w.0) < (self.full.1 - self.full.0) - self.min_span() {
                    self.band = None;
                    self.stack.push(w);
                }
            }
            PlotMessage::Window(w) => {
                let w = self.clamp_window(w);
                if (w.1 - w.0) >= (self.full.1 - self.full.0) - self.min_span() {
                    self.stack.truncate(1);
                } else if self.stack.len() == 1 {
                    self.stack.push(w);
                } else if let Some(top) = self.stack.last_mut() {
                    *top = w;
                }
                self.band = self.band.and_then(|(a, b)| {
                    let (w0, w1) = self.window();
                    let (a, b) = (a.max(w0), b.min(w1));
                    (b > a).then_some((a, b))
                });
            }
            PlotMessage::Pinch(w) => {
                let w = self.clamp_window(w);
                if !self.pinching {
                    self.pinching = true;
                    let current = self.window();
                    self.stack.push(current);
                }
                if let Some(top) = self.stack.last_mut() {
                    *top = w;
                }
                self.band = self.band.and_then(|(a, b)| {
                    let (w0, w1) = self.window();
                    let (a, b) = (a.max(w0), b.min(w1));
                    (b > a).then_some((a, b))
                });
            }
            PlotMessage::PinchEnd => {
                if std::mem::take(&mut self.pinching) {
                    let eps = self.min_span();
                    let (top, below) = (self.window(), self.stack.len().checked_sub(2).and_then(|i| self.stack.get(i)).copied());
                    let full = (top.1 - top.0) >= (self.full.1 - self.full.0) - eps;
                    if full {
                        self.stack.truncate(1);
                    } else if below.is_some_and(|b| (b.0 - top.0).abs() <= eps && (b.1 - top.1).abs() <= eps) {
                        self.stack.pop();
                    }
                }
            }
            // Panel chrome edits the layout, not the view.
            PlotMessage::Panel(..) => {}
        }
    }

    /// `w` sorted, no narrower than the minimum span, and shifted (not squashed) to lie inside the full range.
    pub fn clamp_window(&self, w: (f64, f64)) -> (f64, f64) {
        let (f0, f1) = self.full;
        let span = (w.1 - w.0).abs().clamp(self.min_span(), f1 - f0);
        let lo = w.0.min(w.1).clamp(f0, f1 - span);
        (lo, lo + span)
    }

    /// Whether Enter would zoom now.
    pub fn can_zoom_in(&self) -> bool {
        self.band.is_some()
    }

    /// Whether Esc would do anything now.
    pub fn can_back(&self) -> bool {
        self.band.is_some() || self.stack.len() > 1
    }
}
