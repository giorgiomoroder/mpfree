//! The Sound section beside the wave: how the pad plays its sound, four
//! controls at a time (the one Sample page, Jay 18 Nov 2026: "a single
//! page for recording inputs, chopping them up, and placing the chopped
//! samples somewhere else"; mockup https://claude.ai/artifact/NSGLzNnVy5zTA3ykWmpGzU).
//!
//! - In Trim, the first row follows the physical Q-Link banks: Trim
//!   (markers), Pitch, Amp and Filter. Movement and Grain are separate
//!   shortcuts alongside the numbered banks. The other tools retain their own Q-Links.
//! - **Its parts** are buttons along its top: **Amp** (the amp envelope),
//!   **Filter** (its type, cutoff, resonance and envelope depth),
//!   **Pitch** (tune, wow and flutter, velocity to pitch, Vintage) and
//!   **Movement** (what the LFO moves, its rate and depth, the pitch
//!   envelope). A tap opens one; what it shows is the Play page's own
//!   rows ([`crate::play_tab`]), so the two never disagree. **Grain**
//!   (the one Sample page's step 5) turns the cloud's four main settings
//!   on the layer shown: Position, Size, Density and Pitch, the Grain
//!   page's own rows ([`crate::grain_tab`]); faint, saying why, while the
//!   sound doesn't play as grains.
//! - **Its four controls** turn, step and switch as the Play page's do,
//!   and each change is a [`PlayAction::Pad`]: the app applies it as the
//!   Play page's, a drag or a run of steps one undo step. The Grain
//!   part's are the layer's region's, which a pad edit keeps as it is:
//!   the page makes a region edit of them ([`SoundPanel::grain_step`]).
//! - A control that does nothing now (the filter's while it is off) is
//!   faint and says why when tapped.
//!
//! The section is a [`SettingList`] drawn as a one-section panel, so the
//! hold-and-turn of the wheel works on it as on every panel.

use mpfree_ui::{
    Align, Color, EventKind, FontId, PaintCx, Rect, Target, Touch, Ui, UiEvent, Widget,
};

use mpfree_sampler::model::{PlayMode, Region};

use crate::grain_tab;
use crate::panel::{Control, Item, Look, Panel, Section};
use crate::play_tab::{self, PlayAction, PlayState, Row};
use crate::wave_tab::QLINKS;
use crate::widgets::{KnobCard, Setting, SettingList};

/// The section's widget.
pub const SOUND: &str = "smp-sound";
/// Its width on the page, as the mockup has it.
pub const WIDTH: i32 = 340;
/// Width of the expanded Sample page's Sound section.
pub const ROOMIER_WIDTH: i32 = 256;

/// A direct-touch bank switch or a row of six soft keys. Keep both in
/// the normal widget path for keyboard navigation and control audits.
pub struct ScopeKeys {
    bank: Option<usize>,
}

impl ScopeKeys {
    pub fn banks() -> Self {
        Self { bank: Some(0) }
    }
    pub fn footer() -> Self {
        Self { bank: None }
    }

    fn labels(&self) -> [&'static str; 6] {
        if self.bank.is_some() {
            ["Trim", "Pitch", "Amp", "Filter", "Movement", "Grain"]
        } else {
            ["‹ Field", "Field ›", "−", "Edit", "+", "Bank ›"]
        }
    }

    fn key(&self, r: Rect, k: usize) -> Rect {
        let gap = 6;
        let x = |i: usize| r.x + (r.w + gap) * i as i32 / 6;
        Rect::new(x(k), r.y, x(k + 1) - x(k) - gap, r.h)
    }
}

impl Widget for ScopeKeys {
    fn paint(&self, cx: &mut PaintCx, r: Rect) {
        let t = cx.theme.clone();
        for (k, label) in self.labels().into_iter().enumerate() {
            let b = self.key(r, k);
            let on = self.bank == Some(k);
            let ink = t.text;
            let bg = t.surface;
            cx.canvas.fill_rect(b, t.outline);
            cx.canvas.fill_rect(b.inset(1), bg);
            let mut text = b.inset_xy(6, 0);
            if self.bank.is_none() {
                let (key, rest) = text.take_left(42);
                cx.text(
                    FontId::Mono,
                    20.,
                    key,
                    Align::Center,
                    t.text_dim,
                    &format!("F{}", k + 1),
                );
                text = rest;
            } else {
                let (lamp, rest) = text.take_left(26);
                let lens = Rect::new(lamp.x + 2, lamp.y + (lamp.h - 20) / 2, 20, 20);
                cx.canvas.fill_round_rect(
                    lens,
                    10,
                    if on { Color::rgb(0xff372a) } else { t.outline },
                );
                if on {
                    cx.canvas.fill_round_rect(
                        Rect::new(lens.x + 5, lens.y + 4, 6, 6),
                        3,
                        Color::rgb(0xffb094),
                    );
                } else {
                    cx.canvas.fill_round_rect(lens.inset(2), 8, bg);
                }
                text = rest;
            }
            let label = match self.bank {
                Some(_) if k < 4 => format!("{} {}", k + 1, label.to_uppercase()),
                Some(_) => label.to_uppercase(),
                None => label.into(),
            };
            let px = crate::panel::fit(cx, FontId::Mono, 26., 14., &label, text.w - 4);
            cx.text(FontId::Mono, px, text, Align::Center, ink, &label);
        }
    }

    fn targets(&self, r: Rect) -> Vec<Target> {
        let kind = if self.bank.is_some() { "bank" } else { "key" };
        self.labels()
            .into_iter()
            .enumerate()
            .map(|(i, label)| Target::tap(kind, i, label.to_owned(), self.key(r, i)))
            .collect()
    }

    fn touch(&mut self, _: u64, phase: Touch, x: i32, y: i32, r: Rect) -> Option<EventKind> {
        if phase != Touch::Down {
            return None;
        }
        (0..6)
            .find(|&i| self.key(r, i).contains(x, y))
            .map(EventKind::Tab)
    }
}

/// Gesture ids the section hands out start here, clear of other screens'.
const GESTURE_BASE: u64 = 0x534E_4400_0000_0000;

/// The section's parts, as buttons along its top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Amp,
    Filter,
    Pitch,
    Movement,
    Grain,
}

/// The Grain part's four, left to right (the Q-Links' on the Grain tool).
pub const GRAIN_ROWS: [grain_tab::Row; 4] = grain_tab::QLINK_ROWS;

/// Why the Grain part's controls are faint.
pub const NOT_GRAINS: &str = "This sound doesn't play as grains: set Mode to Granular";

/// Why they are faint while the section follows a slice to its pad.
pub const SLICE_GRAINS: &str = "A slice's grains are set on its own pad: hit the pad";

impl Part {
    /// Trim's physical banks first. The last two are unnumbered
    /// touchscreen pages, still reachable with the data wheel.
    pub const TRIM_PAGES: [Option<Part>; 6] = [
        None,
        Some(Part::Pitch),
        Some(Part::Amp),
        Some(Part::Filter),
        Some(Part::Movement),
        Some(Part::Grain),
    ];

    pub const ALL: [Part; 5] = [
        Part::Amp,
        Part::Filter,
        Part::Pitch,
        Part::Movement,
        Part::Grain,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Part::Amp => "Amp",
            Part::Filter => "Filter",
            Part::Pitch => "Pitch",
            Part::Movement => "Movement",
            Part::Grain => "Grain",
        }
    }

    /// Its four controls, left to right, of the Play page's rows. The
    /// Grain part has none of them: its four are [`GRAIN_ROWS`], the
    /// region's.
    pub fn rows(self) -> &'static [Row] {
        match self {
            Part::Amp => &[Row::Attack, Row::Decay, Row::Sustain, Row::Release],
            Part::Filter => &[Row::Filter, Row::Cutoff, Row::Resonance, Row::FilterEnv],
            Part::Pitch => &[Row::Tune, Row::Wow, Row::VelToPitch, Row::Vintage],
            Part::Movement => &[Row::LfoTo, Row::LfoRate, Row::LfoDepth, Row::PitchEnv],
            Part::Grain => &[],
        }
    }

    fn index(self) -> usize {
        Part::ALL.iter().position(|p| *p == self).unwrap_or(0)
    }
}

/// The list's row of the part buttons; the part's controls follow it.
const PARTS_ROW: usize = 0;

pub struct SoundPanel {
    part: Part,
    roomier: bool,
    markers: bool,
    recording: bool,
    /// The layer the Grain part turns (the page's).
    pub layer: usize,
    /// The pad shown, as the app last gave it.
    shown: Option<PlayState>,
    gesture: Option<(Row, u64)>,
    next_gesture: u64,
}

impl SoundPanel {
    /// Adds the section's widget to `ui`; the page puts [`SOUND`] in its
    /// layout.
    pub fn add(ui: &mut Ui) -> SoundPanel {
        ui.add(SOUND, SettingList::new("Sound"));
        let s = SoundPanel {
            part: Part::Amp,
            roomier: false,
            markers: false,
            recording: false,
            layer: 0,
            shown: None,
            gesture: None,
            next_gesture: GESTURE_BASE,
        };
        s.show(ui);
        s
    }

    /// Entering the larger Trim layout selects the marker bank. Keep
    /// the pad editor's last part for when another tool returns.
    pub fn set_roomier(&mut self, ui: &mut Ui, enabled: bool) {
        if self.roomier != enabled {
            self.roomier = enabled;
            self.markers = enabled;
            self.lift();
            self.show(ui);
        }
    }

    pub(crate) fn set_recording(&mut self, ui: &mut Ui, recording: bool) {
        self.recording = recording;
        self.show(ui);
    }

    pub(crate) fn trim_page(&self) -> usize {
        let part = (!self.markers).then_some(self.part);
        Part::TRIM_PAGES
            .iter()
            .position(|p| *p == part)
            .unwrap_or(0)
    }

    pub(crate) fn open_trim_page(&mut self, ui: &mut Ui, page: usize) {
        if let Some(&part) = Part::TRIM_PAGES.get(page) {
            self.lift();
            self.markers = part.is_none();
            if let Some(p) = part {
                self.part = p;
            }
            self.show(ui);
        }
    }

    /// The underlying pad editor (retained while Trim shows markers).
    pub fn part(&self) -> Part {
        self.part
    }

    /// The pad shown.
    pub fn state(&self) -> Option<&PlayState> {
        self.shown.as_ref()
    }

    /// Shows pad `st` (None: no pad with a sound, every control faint).
    pub fn update(&mut self, ui: &mut Ui, st: Option<PlayState>) {
        let which = |s: &PlayState| (s.pad, s.take.clone());
        if self.shown.as_ref().map(which) != st.as_ref().map(which) {
            self.lift();
        }
        self.shown = st;
        self.show(ui);
    }

    /// Opens part `part`.
    pub fn open(&mut self, ui: &mut Ui, part: Part) {
        if part != self.part || self.markers {
            self.markers = false;
            self.part = part;
            self.lift();
        }
        self.show(ui);
    }

    /// Ends the drag or run of steps being made: the next change is a new
    /// undo step. Call it when a finger lifts and when the wheel rests.
    pub fn lift(&mut self) {
        self.gesture = None;
    }

    /// A step of one of the Grain part's knobs: its row and the step, for
    /// the page to make a region edit of (as its Q-Links do). None for any
    /// other touch.
    pub fn grain_step(&self, ev: &UiEvent) -> Option<(grain_tab::Row, i32)> {
        if ev.widget != SOUND || self.markers || self.part != Part::Grain {
            return None;
        }
        match ev.kind {
            EventKind::Step { index, delta } if index != PARTS_ROW => {
                Some((*GRAIN_ROWS.get(index - 1)?, delta))
            }
            _ => None,
        }
    }

    /// What a touch on the section asks for; None for touches elsewhere,
    /// or that only change what it shows.
    pub fn action(&mut self, ui: &mut Ui, ev: &UiEvent) -> Option<PlayAction> {
        if ev.widget != SOUND {
            return None;
        }
        match &ev.kind {
            EventKind::Step { index, delta } if *index == PARTS_ROW => {
                if self.roomier {
                    if !self.recording {
                        let n = Part::TRIM_PAGES.len() as i32;
                        let to = (self.trim_page() as i32 + delta).rem_euclid(n) as usize;
                        self.open_trim_page(ui, to);
                    }
                } else {
                    let n = Part::ALL.len() as i32;
                    let to = (self.part.index() as i32 + delta).rem_euclid(n) as usize;
                    self.open(ui, Part::ALL[to]);
                }
                None
            }
            EventKind::Step { index, delta } if !self.markers => {
                let row = *self.part.rows().get(index.checked_sub(1)?)?;
                let a = self.step(row, *delta, None);
                self.show(ui);
                a
            }
            _ => None,
        }
    }

    /// Use Edit pad's continuous Q-Link movement (including SHIFT precision)
    /// while sharing the Sound panel's undo gestures and disabled controls.
    pub(crate) fn qlink(
        &mut self,
        ui: &mut Ui,
        knob: usize,
        delta: i32,
        fine: bool,
    ) -> Option<PlayAction> {
        let row = *self.part.rows().get(knob)?;
        let a = self.step(row, delta, Some(fine));
        self.show(ui);
        a
    }

    fn step(&mut self, row: Row, delta: i32, qlink_fine: Option<bool>) -> Option<PlayAction> {
        let st = self.shown.as_ref()?;
        if delta == 0 || play_tab::control_of(st, 0, 0, row).faint {
            return None;
        }
        let after = qlink_fine
            .and_then(|fine| play_tab::turned(&st.settings, 0, row, delta, fine))
            .unwrap_or_else(|| play_tab::stepped(&st.settings, row, delta, st.granular()));
        if after == st.settings {
            return None;
        }
        let pad = st.pad;
        let gesture = match self.gesture {
            Some((r, g)) if r == row => g,
            _ => {
                let g = self.next_gesture;
                self.next_gesture += 1;
                self.gesture = Some((row, g));
                g
            }
        };
        // Shown at once; the app's next update brings the same.
        if let Some(s) = self.shown.as_mut() {
            s.settings = after.clone();
        }
        Some(PlayAction::Pad {
            pad,
            after: Box::new(after),
            gesture,
        })
    }

    /// The layer's region the Grain part turns, if the pad has it.
    fn region(&self) -> Option<&Region> {
        Some(&self.shown.as_ref()?.settings.layers.get(self.layer)?.region)
    }

    /// The Grain part's settings and controls.
    /// Whether the section shows a slice's own pad (the Slice tool's slice
    /// picked, [`PlayState::slice`]) rather than the sound the page edits.
    fn follows_slice(&self) -> bool {
        self.shown.as_ref().is_some_and(|s| s.slice.is_some())
    }

    pub(crate) fn grain_controls(&self) -> Vec<(Setting, Control)> {
        GRAIN_ROWS
            .iter()
            .map(|&row| {
                let Some(r) = self.region() else {
                    return (
                        Setting {
                            name: row.short().into(),
                            value: "—".into(),
                        },
                        Control::new(Look::Chip).faint_because(true, "No sound on the pad"),
                    );
                };
                let g = &r.grain;
                let pos = match row {
                    grain_tab::Row::Position => g.position,
                    grain_tab::Row::Size => grain_tab::size_y(g),
                    grain_tab::Row::Density => {
                        let (lo, hi) = grain_tab::DENSITY_RANGE;
                        (g.density / lo).ln() / (hi / lo).ln()
                    }
                    _ => (g.pitch + grain_tab::PITCH_LIMIT) / (2.0 * grain_tab::PITCH_LIMIT),
                };
                let control = Control::new(Look::Knob {
                    pos: pos.clamp(0.0, 1.0),
                    steps: 100,
                    bipolar: row == grain_tab::Row::Pitch,
                })
                .faint_because(
                    r.mode != PlayMode::Granular || self.follows_slice(),
                    if self.follows_slice() {
                        SLICE_GRAINS
                    } else {
                        NOT_GRAINS
                    },
                );
                (
                    Setting {
                        name: row.short().into(),
                        value: grain_tab::value_text(r, row),
                    },
                    control,
                )
            })
            .collect()
    }

    pub(crate) fn show(&self, ui: &mut Ui) {
        let (labels, on): (Vec<_>, _) = if self.roomier {
            (
                Part::TRIM_PAGES
                    .iter()
                    .map(|p| p.map_or("Trim", Part::label).to_owned())
                    .collect(),
                self.trim_page(),
            )
        } else {
            (
                Part::ALL.iter().map(|p| p.label().to_owned()).collect(),
                self.part.index(),
            )
        };
        let current = labels[on].clone();
        if self.roomier {
            if let Some(keys) = ui.get_mut::<ScopeKeys>(crate::wave_tab::BANKS) {
                keys.bank = Some(on);
            }
        }
        let parts = Control::new(Look::Choice {
            options: labels,
            on,
            off: Vec::new(),
        })
        .faint_because(
            self.roomier && self.recording,
            "The Q-Links control the recorder while recording",
        );
        // Each control, and whether its name goes over it (a selector's;
        // a knob and a switch have theirs already).
        let body: Vec<(Setting, Control, bool)> = if self.markers {
            QLINKS
                .iter()
                .zip(crate::wave_tab::Mark::ALL)
                .filter_map(|(id, marker)| {
                    let card = ui.get::<KnobCard>(id)?;
                    let enabled = card.enabled && !self.recording;
                    let value = if !enabled {
                        "—".to_owned()
                    } else if card.sub.starts_with('+') {
                        format!("{}{}", card.value, card.sub)
                    } else {
                        card.value.clone()
                    };
                    let setting = Setting {
                        name: marker.label().into(),
                        value,
                    };
                    let why = if self.recording {
                        "Stop recording before trimming"
                    } else {
                        &card.why
                    };
                    let control = Control::new(Look::Knob {
                        pos: card.pos,
                        steps: 100,
                        bipolar: false,
                    })
                    .faint_because(!enabled, why);
                    Some((setting, control, false))
                })
                .collect()
        } else if self.part == Part::Grain {
            self.grain_controls()
                .into_iter()
                .map(|(s, c)| (s, c, false))
                .collect()
        } else {
            self.part
                .rows()
                .iter()
                .map(|&row| {
                    let setting = Setting {
                        name: row.label().into(),
                        value: self
                            .shown
                            .as_ref()
                            .map_or_else(|| "—".into(), |st| play_tab::text_of(st, 0, 0, row)),
                    };
                    let control = match self.shown.as_ref() {
                        Some(st) => compact(play_tab::control_of(st, 0, 0, row)),
                        None => Control::new(Look::Chip).faint_because(true, "No sound on the pad"),
                    };
                    (setting, control, matches!(row, Row::Filter | Row::LfoTo))
                })
                .collect()
        };
        let items = (1..=body.len())
            .zip(&body)
            .map(|(k, (_, control, labelled))| {
                let mut item = Item::new(k);
                item.label = *labelled;
                if self.roomier {
                    // A pad without a sound also uses selectors as placeholders.
                    item.beside_knobs = matches!(control.look, Look::Chip | Look::Toggle(_));
                    if !self.markers && self.part.rows().get(k - 1) == Some(&Row::Wow) {
                        item.caption = Some("Wow/flutter");
                    }
                }
                item
            })
            .collect();
        let (settings, controls): (Vec<Setting>, Vec<Control>) = std::iter::once((
            Setting {
                name: "Sound".into(),
                value: current.clone(),
            },
            parts,
        ))
        .chain(body.into_iter().map(|(s, c, _)| (s, c)))
        .unzip();
        let note = self
            .shown
            .as_ref()
            .map_or(String::new(), |st| match (&st.take, st.slice) {
                (Some(name), _) => name.clone(),
                (None, Some(_)) => "what the pad plays".into(),
                (None, None) if self.roomier => String::new(),
                (None, None) => format!("pad {}", crate::wave_tab::pad_label(st.pad)),
            });
        // Following a slice to its pad, as drawn: "Sound · slice 3 → A3".
        let title = match self.shown.as_ref().and_then(|st| Some((st.slice?, st.pad))) {
            Some((k, pad)) => format!(
                "Sound · slice {} → {}",
                k + 1,
                crate::wave_tab::pad_label(pad)
            ),
            None => "Sound".into(),
        };
        let width = if self.roomier { ROOMIER_WIDTH } else { WIDTH };
        let mut selector = Item::new(PARTS_ROW);
        if self.roomier {
            selector.bank_selector = true;
            // Row 0 stays in the data wheel path. A separate strip
            // presents the bank buttons below the waveform.
        }
        let mut section = Section::new(&title, width, vec![vec![selector], items]).note(&note);
        if self.roomier {
            section.set_roomier();
        }
        let panel = Panel {
            sections: vec![section],
        };
        if let Some(list) = ui.get_mut::<SettingList>(SOUND) {
            list.right = current;
            list.rows = settings;
            list.controls = controls;
            list.panel = Some(panel);
        }
    }
}

/// A control as the Sound section draws it: a choice of several options
/// (the LFO's targets) as a selector, so four fit side by side.
fn compact(c: Control) -> Control {
    match c.look {
        Look::Choice { .. } => Control {
            look: Look::Chip,
            ..c
        },
        _ => c,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{panel, sample};
    use mpfree_sampler::model::FilterKind;
    use mpfree_ui::{Fonts, PaintCx, Rect, SoftCanvas, Theme, Touch, Widget};

    #[test]
    fn bank_selection_lights_one_red_lamp_without_inverting_the_key() {
        let mut keys = ScopeKeys::banks();
        let r = Rect::new(0, 0, 988, 72);
        let mut canvas = SoftCanvas::new(r.w, r.h);
        let mut fonts = Fonts::embedded();
        let theme = Theme::dark();
        for selected in 0..6 {
            keys.bank = Some(selected);
            keys.paint(
                &mut PaintCx {
                    canvas: &mut canvas,
                    fonts: &mut fonts,
                    theme: &theme,
                },
                r,
            );
            for k in 0..6 {
                let b = keys.key(r, k);
                assert_eq!(canvas.pixel(b.x + 4, b.y + 4), theme.surface);
                assert_eq!(
                    canvas.pixel(b.x + 18, b.y + b.h / 2 + 3) == Color::rgb(0xff372a),
                    selected == k
                );
            }
        }
    }

    #[test]
    fn roomier_sound_shows_whole_names_and_keeps_selector_values_clear_of_both_buttons() {
        let mut ui = Ui::new(Theme::dark(), Fonts::embedded(), 1280, 800);
        let mut sound = SoundPanel::add(&mut ui);
        let (project, view) = sample::project();
        let mut state = PlayState::from_project(&project, sample::PAD, |_| view.clone()).unwrap();
        state.settings.filter.kind = FilterKind::BandPass;
        sound.set_roomier(&mut ui, true);
        sound.update(&mut ui, Some(state));
        let r = Rect::new(0, 0, ROOMIER_WIDTH, 414);
        let mut fonts = Fonts::embedded();
        fonts.log_text(true);
        for part in Part::ALL {
            sound.open(&mut ui, part);
            let list = ui.get_mut::<SettingList>(SOUND).unwrap();
            list.paint(
                &mut PaintCx {
                    canvas: &mut SoftCanvas::new(r.w, r.h),
                    fonts: &mut fonts,
                    theme: &Theme::dark(),
                },
                r,
            );
            let drawn = fonts.take_text();
            assert!(
                drawn.iter().all(|d| !d.text.contains('…')),
                "{part:?}: {drawn:?}"
            );
            if !matches!(part, Part::Filter | Part::Movement) {
                continue;
            }
            let cell = list.control_rect(r, 1).unwrap();
            let targets = list.targets(r);
            for (id, delta) in [("less", -1), ("more", 1)] {
                let button = targets.iter().find(|t| t.index == 1 && t.id == id).unwrap();
                assert!(button.rect.w >= 48 && button.rect.h >= 60);
                assert_eq!(cell.intersect(button.rect), button.rect);
                let (x, y) = button.centre();
                assert_eq!(
                    list.touch(1, Touch::Down, x, y, r),
                    Some(EventKind::Step { index: 1, delta })
                );
                assert_eq!(list.touch(1, Touch::Up, x, y, r), None);
            }
            let value = drawn
                .iter()
                .find(|d| d.text == list.rows[1].value && cell.intersect(d.rect) == d.rect)
                .unwrap();
            assert!(value.px >= 16.0);
            assert_eq!(
                list.touch(1, Touch::Down, value.rect.x + 1, value.rect.y + 1, r),
                Some(EventKind::Select(1))
            );
        }
    }

    #[test]
    fn pitch_rail_keeps_held_names_and_the_whole_vintage_row_toggles() {
        let mut ui = Ui::new(Theme::dark(), Fonts::embedded(), 1280, 800);
        let mut sound = SoundPanel::add(&mut ui);
        let (project, view) = sample::project();
        let state = PlayState::from_project(&project, sample::PAD, |_| view.clone()).unwrap();
        sound.update(&mut ui, Some(state));
        sound.open(&mut ui, Part::Pitch);
        let original = ui.get::<SettingList>(SOUND).unwrap().panel.clone();
        sound.set_roomier(&mut ui, true);
        sound.open(&mut ui, Part::Pitch);
        let list = ui.get::<SettingList>(SOUND).unwrap();
        let panel = list.panel.as_ref().unwrap();
        let section = &panel.sections[0];
        assert_eq!(section.width, ROOMIER_WIDTH);
        assert!(section.note.is_empty());
        assert_eq!(section.lines[1][1].caption, Some("Wow/flutter"));
        let names: Vec<_> = list.rows.iter().map(|s| s.name.clone()).collect();
        let r = Rect::new(12, 40, ROOMIER_WIDTH, 414);
        let places = panel.place(r, &list.controls);
        assert_eq!(places.len(), 4);
        assert!(places.iter().all(|p| p.rect.h >= 98));
        let wow = places[1].rect;
        let held = panel::held(panel, &list.controls, &names, (wow.x + 4, wow.y + 4), r).unwrap();
        assert_eq!(held.label, "Wow & flutter");
        let vintage = places[3].rect;
        let track = panel::targets(panel, &list.controls, &names, &[], r)
            .into_iter()
            .find(|t| t.id == "switch" && t.index == 4)
            .unwrap()
            .rect;
        let x = vintage.x + vintage.w / 2;
        assert_eq!(vintage.intersect(track), track);
        for y in [vintage.y + 3, track.y + track.h / 2, vintage.bottom() - 3] {
            assert_eq!(
                panel::touch(
                    panel,
                    &list.controls,
                    &[],
                    &mut None,
                    (1, Touch::Down, x, y),
                    r
                ),
                Some(EventKind::Step { index: 4, delta: 1 })
            );
        }
        sound.set_roomier(&mut ui, false);
        assert_eq!(ui.get::<SettingList>(SOUND).unwrap().panel, original);
    }
}
