//! The Sample tab's control panel (Jay, 17 Nov 2026: the sampler should
//! feel like an instrument, not a menu). A page's settings sit in a band
//! under the full-width wave as labelled sections of knobs, buttons,
//! selectors, steppers and switches, drawn in the Synth tab's style.
//!
//! The panel is a way of drawing a [`SettingList`](crate::widgets::SettingList):
//! the page keeps its rows (name and value as text) and adds a [`Control`]
//! for each row, saying how it looks, and a [`Panel`] saying which rows go
//! in which section. Touches come back as the list's own events, so a page
//! handles them as it handled the list:
//!
//! - **A knob** dragged up or down: [`EventKind::Step`] by the detents
//!   passed, a step every [`step_px`] pixels (a knob of few steps moves
//!   further for each).
//! - **A choice's button** tapped: a step from the option on to the one
//!   tapped (`delta` is the distance, so `on + delta` is the tapped one).
//! - **A selector's or a stepper's arrows**: a step down or up; the value
//!   of a typed one, [`EventKind::Type`] when the finger lifts.
//! - **A switch**: a step up (the page flips it).
//! - **A button**: [`EventKind::Tab`] with the row.
//! - **A slider** (the Play page's crossfader) touched or dragged:
//!   [`EventKind::Value`] with the place under the finger, 0 to 1 (so a
//!   panel has one slider at most).
//!
//! A finger on any control picks its row ([`EventKind::Select`] when the
//! touch changes nothing else), so the data wheel and - / + work on the
//! control last touched, as they did on the row. The control picked is
//! outlined; when the wheel's push opened it, the outline is lit.
//!
//! The approved mockups are the design canvas "Sample tab as an
//! instrument" (`sampler/sample-tab-panel/` in the project files).

use mpfree_ui::{
    Align, Color, EventKind, FontId, Fonts, PaintCx, Rect, Role, Shape, Target, Tone, Touch,
};
use std::f32::consts::PI;

/// How one row looks in the panel.
#[derive(Clone, Debug, PartialEq)]
pub enum Look {
    /// A few named options as buttons side by side, the one `on` lit. The
    /// options in `off` can't be picked now (drawn faint).
    Choice {
        options: Vec<String>,
        on: usize,
        off: Vec<usize>,
    },
    /// The value between arrows: ‹ value ›.
    Chip,
    /// A knob lit `pos` (0 to 1) round its arc, from the middle when
    /// `bipolar`. `steps` is how many steps take it from one end to the
    /// other, which sets how far a finger drags for each.
    Knob { pos: f32, steps: u32, bipolar: bool },
    /// A switch, on or off.
    Toggle(bool),
    /// − value +.
    Stepper,
    /// A button with this text.
    Button(String),
    /// The page's main button, big and lit (Chop to pads).
    Primary(String),
    /// A slider with its handle at `pos` (0 to 1): a crossfader.
    Slider { pos: f32 },
    /// As [`Look::Choice`], the buttons in a grid `cols` wide, row by row
    /// (Put on's places, as the mockup draws them).
    Grid {
        options: Vec<String>,
        on: usize,
        off: Vec<usize>,
        cols: usize,
    },
    /// A bank's sixteen pads, pad 1 first, drawn four by four from the
    /// bottom row (pads 1 to 4) up, as the MPC's pads are: Put on's pad
    /// map. A tap on a pad is [`EventKind::Cell`] with the row and the
    /// pad's place in the bank.
    Pads(Vec<PadCell>),
}

/// One pad of a [`Look::Pads`] map.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PadCell {
    /// What it says (a slice's number), drawn on its colour.
    pub text: String,
    /// The colour of the slice landing on it: the theme's series colour
    /// this many along ([`mpfree_ui::Theme::track`]); None: no slice.
    pub tint: Option<usize>,
    /// It has a sound already (drawn raised when no slice lands on it).
    pub used: bool,
    /// The slice picked lands on it (outlined).
    pub picked: bool,
}

/// One row's control: its look, and whether it does anything now (a faint
/// control is drawn grey and changes nothing). A faint control with a
/// reason in `why` answers a tap with [`EventKind::Select`] of its row,
/// without picking it, for the page to say why
/// ([`crate::widgets::SettingList::why_faint`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Control {
    pub look: Look,
    pub faint: bool,
    pub why: String,
    /// A knob lit in this colour, and its name too, in place of the
    /// accent: the Q-Link that turns it (the Pads tab's Level, Pan, Tune
    /// and Voices in Q1 to Q4's colours).
    pub tint: Option<Color>,
    /// Outlined while another row is picked: the Grain tool's route its
    /// pickers edit (sampler step 17c).
    pub outlined: bool,
    /// A button that is on, filled in this tone with words that read on
    /// it: the Grain tool's Original (sampler step 21, amber).
    pub lit: Option<Tone>,
}

impl Control {
    pub fn new(look: Look) -> Control {
        Control {
            look,
            faint: false,
            why: String::new(),
            tint: None,
            outlined: false,
            lit: None,
        }
    }

    /// Filled in `tone` while on ([`Control::lit`]).
    pub fn lit_if(mut self, on: bool, tone: Tone) -> Control {
        self.lit = on.then_some(tone);
        self
    }

    /// Outlined when `on` ([`Control::outlined`]).
    pub fn outlined(mut self, on: bool) -> Control {
        self.outlined = on;
        self
    }

    pub fn faint_if(mut self, faint: bool) -> Control {
        self.faint = faint;
        self
    }

    /// A knob lit in `color` ([`Control::tint`]).
    pub fn tinted(mut self, color: Color) -> Control {
        self.tint = Some(color);
        self
    }

    /// Faint when `faint`, saying `why` when tapped.
    pub fn faint_because(mut self, faint: bool, why: &str) -> Control {
        self.faint = faint;
        self.why = if faint {
            why.to_string()
        } else {
            String::new()
        };
        self
    }
}

/// A row placed in a section's line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item {
    /// The row (its place in the list's rows).
    pub row: usize,
    /// Optional short label for painting only. The wheel and touch targets
    /// continue to announce the row's full name.
    pub caption: Option<&'static str>,
    /// Its width in pixels; 0 shares what the line's fixed items leave.
    pub width: i32,
    /// The row's name over a choice, selector, stepper or button (a knob
    /// always has it).
    pub label: bool,
    /// In Roomier Sound, align a switch or selector with the knobs. The
    /// value gets the full column width below the switch or arrow buttons.
    pub(crate) beside_knobs: bool,
    /// The Sound bank selector is on a separate control strip. Keep its
    /// row addressable by wheel while drawing rows 1–4 as the Q-Link rail.
    pub(crate) bank_selector: bool,
    /// A knob's name on two lines where one is too narrow for it ("Size /
    /// spray"), so every name reads whole; the knob sits a line lower. A
    /// button with it stands among such knobs (Grains' Spray shape): as
    /// high as they are, its name on two lines where theirs are and the
    /// button where their dials are.
    pub tall: bool,
    /// Under the item before it in the line, in the same slot: a column of
    /// controls side by side with the line's others (the Slice section's
    /// Method over Snap to zero, beside its knob).
    pub under: bool,
    /// The control's height in pixels in place of its look's own (a main
    /// button that leaves room for the lines over it); 0: its look's.
    pub height: i32,
}

impl Item {
    pub fn new(row: usize) -> Item {
        Item {
            row,
            caption: None,
            width: 0,
            label: false,
            beside_knobs: false,
            bank_selector: false,
            tall: false,
            under: false,
            height: 0,
        }
    }

    pub fn wide(mut self, width: i32) -> Item {
        self.width = width;
        self
    }

    pub fn labelled(mut self) -> Item {
        self.label = true;
        self
    }

    /// A knob, or a button among such knobs, with room for its name on
    /// two lines ([`Item::tall`]).
    pub fn two_lines(mut self) -> Item {
        self.tall = true;
        self
    }

    /// Under the item before it, in its slot ([`Item::under`]).
    pub fn under(mut self) -> Item {
        self.under = true;
        self
    }

    /// The control `h` pixels high ([`Item::height`]).
    pub fn high(mut self, h: i32) -> Item {
        self.height = h;
        self
    }
}

/// A labelled section: a title (and a note on its right), and lines of
/// controls side by side.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub title: String,
    pub note: String,
    /// A small line at the section's foot, under its controls (the Edit
    /// pad's "keys, notes and 16 Levels follow; hits don't").
    pub foot: String,
    /// Its share of the panel's width (the mockup's pixels; the panel
    /// scales them to the width it has).
    pub width: i32,
    pub lines: Vec<Vec<Item>>,
    /// The lines from the top rather than centred.
    pub from_top: bool,
    /// Outlined in the accent: the section picked (the FX page's effect
    /// on the Q-Links).
    pub lit: bool,
    /// The note's tone: dim, or the Grain tool's amber while Original
    /// plays (sampler step 21).
    pub note_tone: Tone,
    /// Use larger controls and type in the expanded Sample panel.
    roomier: bool,
}

impl Section {
    pub fn new(title: &str, width: i32, lines: Vec<Vec<Item>>) -> Section {
        Section {
            title: title.to_string(),
            note: String::new(),
            foot: String::new(),
            width,
            lines,
            from_top: false,
            lit: false,
            note_tone: Tone::Dim,
            roomier: false,
        }
    }

    pub(crate) fn set_roomier(&mut self) {
        self.roomier = true;
    }

    fn bank_selector(&self) -> bool {
        self.lines
            .first()
            .and_then(|line| line.first())
            .is_some_and(|it| it.bank_selector)
    }

    fn heading_h(&self) -> i32 {
        if self.roomier {
            20
        } else {
            HEAD_H
        }
    }

    pub fn note(mut self, note: &str) -> Section {
        self.note = note.to_string();
        self
    }

    /// The note in `tone` ([`Section::note_tone`]).
    pub fn note_in(mut self, tone: Tone) -> Section {
        self.note_tone = tone;
        self
    }

    /// The line at its foot ([`Section::foot`]).
    pub fn foot(mut self, foot: &str) -> Section {
        self.foot = foot.to_string();
        self
    }

    pub fn from_top(mut self) -> Section {
        self.from_top = true;
        self
    }

    pub fn lit(mut self, lit: bool) -> Section {
        self.lit = lit;
        self
    }
}

/// The panel: its sections, left to right.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Panel {
    pub sections: Vec<Section>,
}

/// Between sections.
const GAP: i32 = 10;
/// Inside a section.
const PAD: i32 = 12;
/// A section's title line, and the space under it.
const HEAD_H: i32 = 16;
const HEAD_GAP: i32 = 10;
const LINE_GAP: i32 = 12;
/// A section's foot line ([`Section::foot`]).
const FOOT_H: i32 = 16;
/// The least the lines close up to when a section is full.
const MIN_LINE_GAP: i32 = 4;
/// Between the items of one slot ([`Item::under`]).
const STACK_GAP: i32 = 6;
const ITEM_GAP: i32 = 12;
/// A row's name over its control.
const LABEL_H: i32 = 16;
const LABEL_GAP: i32 = 6;
/// Buttons, selectors and steppers.
const CTRL_H: i32 = 38;
const OPTION_GAP: i32 = 5;
const ARROW_W: i32 = 30;
const STEP_W: i32 = 40;
/// A knob: its name, the knob, its value.
const KNOB_D: i32 = 52;
const KNOB_VALUE_H: i32 = 20;
const KNOB_H: i32 = LABEL_H + 5 + KNOB_D + 5 + KNOB_VALUE_H;
/// The taller Trim and Sound sections on Sample only.
const ROOMIER_LABEL_H: i32 = 20;
const ROOMIER_KNOB_D: i32 = 72;
const ROOMIER_VALUE_H: i32 = 26;
const ROOMIER_KNOB_H: i32 = ROOMIER_LABEL_H + 6 + ROOMIER_KNOB_D + 6 + ROOMIER_VALUE_H;
const ROOMIER_CTRL_H: i32 = 60;
/// The page's main button.
const PRIMARY_H: i32 = 84;
/// A slider's handle.
const HANDLE_D: i32 = 22;
/// A grid's buttons, and between them.
const GRID_H: i32 = 32;
const GRID_GAP: i32 = 6;
/// A pad map's pads, and between them.
const CELL_H: i32 = 28;
const CELL_GAP: i32 = 4;
/// A switch.
const SWITCH_W: i32 = 46;
const SWITCH_H: i32 = 27;
/// How far a finger drags a knob from one end to the other.
const KNOB_TRAVEL: i32 = 200;
/// The knob's arc, as the Synth tab's: from the bottom left round to the
/// bottom right.
const A0: f32 = 0.75 * PI;
const A1: f32 = 2.25 * PI;

/// Pixels of drag for one step of a knob with `steps` steps.
pub fn step_px(steps: u32) -> i32 {
    (KNOB_TRAVEL / steps.max(1) as i32).clamp(2, 24)
}

/// Where a placed control's parts are.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub row: usize,
    /// The whole item, with its name.
    pub rect: Rect,
    /// A knob's or a button's name has two lines ([`Item::tall`]).
    pub tall: bool,
    /// The control itself (under the name).
    pub control: Rect,
    /// A choice's buttons.
    pub options: Vec<Rect>,
    caption: Option<&'static str>,
    roomier: bool,
    beside_knobs: bool,
}

impl Placed {
    /// Arrows and value, shared by paint, touch and the control audit.
    /// Narrow Sound selectors pair two 48px buttons above their value.
    fn arrows(&self, look: &Look) -> (Rect, Rect, Rect) {
        if self.beside_knobs {
            let c = self.control;
            let buttons = Rect::new(c.x, c.y + (c.h - ROOMIER_CTRL_H) / 2, c.w, ROOMIER_CTRL_H);
            let w = (buttons.w - 4) / 2;
            return (
                buttons.take_left(w).0,
                c.take_bottom(ROOMIER_VALUE_H).0,
                buttons.take_right(w).0,
            );
        }
        let w = if matches!(look, Look::Stepper) {
            STEP_W
        } else if self.roomier {
            48
        } else {
            ARROW_W
        };
        let (less, mid) = self.control.take_left(w);
        let (more, mid) = mid.take_right(w);
        (less, mid, more)
    }

    /// Where a slider's handle is at `pos`: its centre's x.
    fn handle_x(&self, pos: f32) -> i32 {
        let (x0, x1) = self.slide();
        x0 + ((x1 - x0) as f32 * pos.clamp(0.0, 1.0)).round() as i32
    }

    /// The x a slider's handle centre moves between.
    fn slide(&self) -> (i32, i32) {
        let c = self.control;
        (c.x + HANDLE_D / 2, c.right() - HANDLE_D / 2)
    }

    /// The place on a slider under `x`, 0 to 1.
    fn slide_at(&self, x: i32) -> f32 {
        let (x0, x1) = self.slide();
        ((x - x0) as f32 / (x1 - x0).max(1) as f32).clamp(0.0, 1.0)
    }

    /// The same track position for drawing and touch targets.
    fn switch(&self) -> Rect {
        let c = self.control;
        let (w, h) = if self.roomier {
            (60, 34)
        } else {
            (SWITCH_W, SWITCH_H)
        };
        Rect::new(
            if self.beside_knobs {
                c.x + (c.w - w) / 2
            } else {
                c.right() - w
            },
            c.y + (c.h - h) / 2,
            w,
            h,
        )
    }
}

fn item_h(look: &Look, it: &Item, roomier: bool) -> i32 {
    let label_h = if roomier { ROOMIER_LABEL_H } else { LABEL_H };
    let name = if it.label { label_h + LABEL_GAP } else { 0 };
    let knob_h = if roomier { ROOMIER_KNOB_H } else { KNOB_H };
    match look {
        Look::Knob { .. } => knob_h + if it.tall { LABEL_H } else { 0 },
        Look::Button(_) if it.tall => KNOB_H + LABEL_H,
        Look::Toggle(_) | Look::Chip if roomier && it.beside_knobs => knob_h,
        Look::Toggle(_) if roomier => 48,
        Look::Toggle(_) => SWITCH_H,
        _ if it.height > 0 => it.height + name,
        Look::Primary(_) => PRIMARY_H + name,
        Look::Grid { options, cols, .. } => {
            let rows = options.len().div_ceil((*cols).max(1)).max(1) as i32;
            rows * GRID_H + (rows - 1) * GRID_GAP + name
        }
        Look::Pads(_) => 4 * CELL_H + 3 * CELL_GAP + name,
        _ if roomier => ROOMIER_CTRL_H + name,
        _ => CTRL_H + name,
    }
}

/// A line's items in slots: each item with those [`Item::under`] it.
fn slots(line: &[Item]) -> Vec<Vec<Item>> {
    let mut out: Vec<Vec<Item>> = Vec::new();
    for it in line {
        match out.last_mut() {
            Some(slot) if it.under => slot.push(*it),
            _ => out.push(vec![*it]),
        }
    }
    out
}

/// About how wide `s` is on a choice's button, without the fonts: wide
/// enough that the paint's fitting rarely has to shrink it.
fn est_w(s: &str) -> i32 {
    (s.chars().count() as f32 * 7.6).round() as i32 + 14
}

/// The buttons of a grid of `n` options `cols` wide in `r`, row by row.
fn grid_rects(r: Rect, n: usize, cols: usize) -> Vec<Rect> {
    let cols = cols.max(1) as i32;
    let w = (r.w - GRID_GAP * (cols - 1)) / cols;
    (0..n as i32)
        .map(|i| {
            let (row, col) = (i / cols, i % cols);
            Rect::new(
                r.x + col * (w + GRID_GAP),
                r.y + row * (GRID_H + GRID_GAP),
                w,
                GRID_H,
            )
        })
        .collect()
}

/// A pad map's pads in `r`, pad 1 first: the bottom row is pads 1 to 4.
pub fn cell_rects(r: Rect) -> Vec<Rect> {
    let w = (r.w - 3 * CELL_GAP) / 4;
    (0..16)
        .map(|i| {
            let (row, col) = (3 - i / 4, i % 4);
            Rect::new(
                r.x + col * (w + CELL_GAP),
                r.y + row * (CELL_H + CELL_GAP),
                w,
                CELL_H,
            )
        })
        .collect()
}

/// The buttons of a choice of `options` across `r`: each as wide as its
/// name needs, sharing what is left; squeezed alike when they don't fit.
fn option_rects(r: Rect, options: &[String]) -> Vec<Rect> {
    let n = options.len() as i32;
    if n == 0 {
        return Vec::new();
    }
    let room = (r.w - OPTION_GAP * (n - 1)).max(n);
    let want: Vec<i32> = options.iter().map(|o| est_w(o)).collect();
    let total: i32 = want.iter().sum();
    let widths: Vec<i32> = if total <= room {
        let extra = room - total;
        want.iter()
            .enumerate()
            .map(|(i, w)| w + extra / n + i32::from((i as i32) < extra % n))
            .collect()
    } else {
        let mut ws: Vec<i32> = want.iter().map(|w| w * room / total).collect();
        let short = room - ws.iter().sum::<i32>();
        if let Some(last) = ws.last_mut() {
            *last += short;
        }
        ws
    };
    let mut x = r.x;
    widths
        .iter()
        .map(|w| {
            let b = Rect::new(x, r.y, *w, r.h);
            x += w + OPTION_GAP;
            b
        })
        .collect()
}

impl Panel {
    fn knob_target(&self, p: &Placed) -> Rect {
        if self.sections.first().is_some_and(Section::bank_selector) {
            p.rect
        } else {
            p.rect.inset(-5)
        }
    }

    /// Whether the wheel can land on this row in the current layout.
    /// A panel can leave a control out while retaining its row number.
    pub fn has_row(&self, row: usize) -> bool {
        self.sections
            .iter()
            .flat_map(|s| s.lines.iter().flatten())
            .any(|item| item.row == row)
    }

    /// The sections' rectangles across `r`.
    pub fn section_rects(&self, r: Rect) -> Vec<Rect> {
        let n = self.sections.len() as i32;
        if n == 0 {
            return Vec::new();
        }
        let room = r.w - GAP * (n - 1);
        let total: i32 = self.sections.iter().map(|s| s.width.max(1)).sum();
        let mut x = r.x;
        let mut out = Vec::new();
        for (i, s) in self.sections.iter().enumerate() {
            let w = if i as i32 == n - 1 {
                r.right() - x
            } else {
                room * s.width.max(1) / total
            };
            out.push(Rect::new(x, r.y, w, r.h));
            x += w + GAP;
        }
        out
    }

    /// Where row `row`'s control is (under its name), if it is on the panel.
    pub fn control_rect(&self, r: Rect, controls: &[Control], row: usize) -> Option<Rect> {
        self.place(r, controls)
            .into_iter()
            .find(|p| p.row == row)
            .map(|p| p.control)
    }

    /// Where every row in the panel is drawn and answers a finger.
    pub fn place(&self, r: Rect, controls: &[Control]) -> Vec<Placed> {
        let mut out = Vec::new();
        for (s, sr) in self.sections.iter().zip(self.section_rects(r)) {
            let inner = sr.inset(PAD);
            if s.bank_selector() {
                for k in 0..4 {
                    if controls.get(k + 1).is_none() {
                        break;
                    }
                    let y = |i: usize| sr.y + (sr.h + 6) * i as i32 / 4;
                    let control = Rect::new(sr.x, y(k), sr.w, y(k + 1) - y(k) - 6);
                    out.push(Placed {
                        row: k + 1,
                        rect: control,
                        control,
                        options: Vec::new(),
                        tall: false,
                        roomier: true,
                        beside_knobs: false,
                        caption: None,
                    });
                }
                continue;
            }
            let mut body = inner.take_top(s.heading_h() + HEAD_GAP).1;
            let label_h = if s.roomier { ROOMIER_LABEL_H } else { LABEL_H };
            if !s.foot.is_empty() {
                body = body.take_bottom(FOOT_H + MIN_LINE_GAP).1;
            }
            let look = |row: usize| controls.get(row).map(|c| &c.look);
            // Each line's slots, with the items that have a control.
            let lines: Vec<Vec<Vec<(Item, &Look)>>> = s
                .lines
                .iter()
                .map(|line| {
                    slots(line)
                        .into_iter()
                        .map(|slot| {
                            slot.into_iter()
                                .filter_map(|it| look(it.row).map(|l| (it, l)))
                                .collect::<Vec<_>>()
                        })
                        .filter(|slot| !slot.is_empty())
                        .collect()
                })
                .collect();
            let slot_h = |slot: &[(Item, &Look)]| {
                slot.iter()
                    .map(|(it, l)| item_h(l, it, s.roomier))
                    .sum::<i32>()
                    + STACK_GAP * (slot.len() as i32 - 1).max(0)
            };
            let heights: Vec<i32> = lines
                .iter()
                .map(|line| line.iter().map(|slot| slot_h(slot)).max().unwrap_or(0))
                .collect();
            // A full section closes its lines up, down to MIN_LINE_GAP.
            let n_gaps = (heights.len() as i32 - 1).max(0);
            let sum = heights.iter().sum::<i32>();
            let gap = if n_gaps > 0 && sum + LINE_GAP * n_gaps > body.h {
                ((body.h - sum) / n_gaps).clamp(MIN_LINE_GAP, LINE_GAP)
            } else {
                LINE_GAP
            };
            let total = sum + gap * n_gaps;
            let mut y = if s.from_top {
                body.y
            } else {
                body.y + ((body.h - total) / 2).max(0)
            };
            for (line, h) in lines.iter().zip(&heights) {
                let k = line.len() as i32;
                let fixed: i32 = line.iter().map(|slot| slot[0].0.width).sum();
                let shared = line.iter().filter(|slot| slot[0].0.width == 0).count() as i32;
                let gaps = ITEM_GAP * (k - 1).max(0);
                let left = (body.w - fixed - gaps).max(0);
                // Fixed items alone spread out evenly across the line.
                let (each, mut x, spread) = if shared > 0 {
                    (left / shared, body.x, ITEM_GAP)
                } else {
                    (
                        0,
                        body.x + left / (2 * k.max(1)),
                        ITEM_GAP + left / k.max(1),
                    )
                };
                for slot in line {
                    let w = match slot[0].0.width {
                        0 => each,
                        w => w,
                    };
                    let mut iy = y + (h - slot_h(slot)) / 2;
                    for &(it, l) in slot {
                        let ih = item_h(l, &it, s.roomier);
                        let rect = Rect::new(x, iy, w, ih);
                        iy += ih + STACK_GAP;
                        let beside_knobs = s.roomier && it.beside_knobs;
                        let control = match l {
                            Look::Knob { .. } | Look::Toggle(_) => rect,
                            Look::Chip if beside_knobs => rect,
                            // Level with a tall knob's dial beside it.
                            Look::Button(_) if it.tall => Rect::new(
                                rect.x,
                                rect.y + 2 * LABEL_H + 5 + (KNOB_D - CTRL_H) / 2,
                                rect.w,
                                CTRL_H,
                            ),
                            _ if it.label => rect.take_top(label_h + LABEL_GAP).1,
                            _ => rect,
                        };
                        let options = match l {
                            Look::Choice { options, .. } => option_rects(control, options),
                            Look::Grid { options, cols, .. } => {
                                grid_rects(control, options.len(), *cols)
                            }
                            Look::Pads(_) => cell_rects(control),
                            _ => Vec::new(),
                        };
                        out.push(Placed {
                            row: it.row,
                            caption: it.caption,
                            roomier: s.roomier,
                            beside_knobs,
                            rect,
                            tall: it.tall && matches!(l, Look::Knob { .. } | Look::Button(_)),
                            control,
                            options,
                        });
                    }
                    x += w + spread;
                }
                y += h + gap;
            }
        }
        out
    }

    /// The row whose control is under (x, y), and where it is.
    pub fn at(&self, r: Rect, controls: &[Control], x: i32, y: i32) -> Option<Placed> {
        self.place(r, controls)
            .into_iter()
            .find(|p| p.rect.contains(x, y))
    }
}

/// What a finger on a panel is doing: dragging the knob of `row` (from
/// `from`, the last step's place), dragging a slider (`from`: how far
/// right of the handle the finger landed, so the handle follows the finger
/// from there and landing moves nothing, layout spec 1a), or resting on a
/// typed value, whose number pad opens when it lifts (`from` unused).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drag {
    pub finger: u64,
    pub row: usize,
    pub from: i32,
    pub typing: bool,
}

/// The event a touch on the panel gives, and the knob drag it starts,
/// moves or ends. The list picks the row the event names.
pub fn touch(
    panel: &Panel,
    controls: &[Control],
    typed: &[usize],
    drag: &mut Option<Drag>,
    (finger, phase, x, y): (u64, Touch, i32, i32),
    r: Rect,
) -> Option<EventKind> {
    // A second finger can switch sections while the first is still down.
    // Rows remain in the data even when their controls are no longer drawn.
    drag.take_if(|d| !panel.has_row(d.row));
    match phase {
        Touch::Down => {}
        Touch::Move => {
            let d = drag.as_mut().filter(|d| d.finger == finger && !d.typing)?;
            let steps = match controls.get(d.row).map(|c| &c.look) {
                Some(Look::Knob { steps, .. }) => *steps,
                Some(Look::Slider { .. }) => {
                    let row = d.row;
                    let p = panel
                        .place(r, controls)
                        .into_iter()
                        .find(|p| p.row == row)?;
                    return Some(EventKind::Value(p.slide_at(x - d.from)));
                }
                _ => return None,
            };
            let px = step_px(steps);
            let steps = (d.from - y) / px;
            if steps == 0 {
                return None;
            }
            d.from -= steps * px;
            return Some(EventKind::Step {
                index: d.row,
                delta: steps,
            });
        }
        Touch::Up => {
            let d = drag.take_if(|d| d.finger == finger)?;
            // A typed value opens the number pad on the lift.
            return (d.typing && d.row < controls.len()).then_some(EventKind::Type(d.row));
        }
        _ => {
            drag.take_if(|d| d.finger == finger);
            return None;
        }
    }
    let p = panel.at(r, controls, x, y)?;
    let c = controls.get(p.row)?;
    if c.faint {
        return (!c.why.is_empty()).then_some(EventKind::Select(p.row));
    }
    let k = p.row;
    match &c.look {
        Look::Knob { .. } => {
            *drag = Some(Drag {
                finger,
                row: k,
                from: y,
                typing: false,
            });
            Some(EventKind::Select(k))
        }
        Look::Choice { on, off, .. } | Look::Grid { on, off, .. } => {
            let i = p.options.iter().position(|o| o.contains(x, y));
            match i {
                Some(i) if i != *on && !off.contains(&i) => Some(EventKind::Step {
                    index: k,
                    delta: i as i32 - *on as i32,
                }),
                _ => Some(EventKind::Select(k)),
            }
        }
        Look::Pads(_) => match p.options.iter().position(|o| o.contains(x, y)) {
            Some(col) => Some(EventKind::Cell { row: k, col }),
            None => Some(EventKind::Select(k)),
        },
        Look::Chip | Look::Stepper => {
            let (less, mid, more) = p.arrows(&c.look);
            if less.contains(x, y) {
                Some(EventKind::Step {
                    index: k,
                    delta: -1,
                })
            } else if more.contains(x, y) {
                Some(EventKind::Step { index: k, delta: 1 })
            } else if mid.contains(x, y) && typed.contains(&k) {
                *drag = Some(Drag {
                    finger,
                    row: k,
                    from: y,
                    typing: true,
                });
                Some(EventKind::Select(k))
            } else {
                Some(EventKind::Select(k))
            }
        }
        Look::Toggle(_) => Some(EventKind::Step { index: k, delta: 1 }),
        Look::Slider { pos } => {
            if !p.control.contains(x, y) {
                return Some(EventKind::Select(k));
            }
            *drag = Some(Drag {
                finger,
                row: k,
                from: x - p.handle_x(*pos),
                typing: false,
            });
            Some(EventKind::Select(k))
        }
        Look::Button(_) | Look::Primary(_) => {
            if p.control.contains(x, y) {
                Some(EventKind::Tab(k))
            } else {
                Some(EventKind::Select(k))
            }
        }
    }
}

/// The controls a finger can use, for the control audit and the smoke
/// tests. Labels are the row's name, with the option or arrow.
pub fn targets(
    panel: &Panel,
    controls: &[Control],
    names: &[String],
    typed: &[usize],
    r: Rect,
) -> Vec<Target> {
    let mut out = Vec::new();
    for p in panel.place(r, controls) {
        let (Some(c), Some(name)) = (controls.get(p.row), names.get(p.row)) else {
            continue;
        };
        let k = p.row;
        match &c.look {
            Look::Knob { pos, .. } => {
                // Fit the held outline outside the label and value, as
                // for the selected knob. A knob at the top cannot go up.
                out.push(
                    Target::drag("knob", k, name.clone(), panel.knob_target(&p))
                        .disabled_if(c.faint || *pos >= 1.0),
                );
            }
            Look::Choice { options, on, off }
            | Look::Grid {
                options, on, off, ..
            } => {
                for (i, (o, rect)) in options.iter().zip(&p.options).enumerate() {
                    out.push(
                        Target::tap("choice", k * 16 + i, format!("{name}: {o}"), *rect)
                            .disabled_if(c.faint || i == *on || off.contains(&i)),
                    );
                }
            }
            Look::Chip | Look::Stepper => {
                let (less, mid, more) = p.arrows(&c.look);
                out.push(Target::tap("less", k, format!("{name} ‹"), less).disabled_if(c.faint));
                out.push(Target::tap("more", k, format!("{name} ›"), more).disabled_if(c.faint));
                if typed.contains(&k) {
                    out.push(Target::tap("value", k, name.clone(), mid).disabled_if(c.faint));
                }
            }
            Look::Toggle(_) => {
                out.push(Target::tap("switch", k, name.clone(), p.switch()).disabled_if(c.faint));
            }
            Look::Button(text) | Look::Primary(text) => {
                out.push(Target::tap("button", k, text.clone(), p.control).disabled_if(c.faint));
            }
            Look::Pads(_) => {
                for (i, rect) in p.options.iter().enumerate() {
                    out.push(
                        Target::tap("pad", k * 16 + i, format!("{name}: pad {}", i + 1), *rect)
                            .disabled_if(c.faint),
                    );
                }
            }
            Look::Slider { pos } => {
                // Dragged right from the middle; a handle at the right
                // end has nowhere to go.
                out.push(
                    Target::drag("slider", k, name.clone(), p.control)
                        .towards(p.control.w / 3, 0)
                        .disabled_if(c.faint || *pos >= 1.0),
                );
            }
        }
    }
    out
}

/// The control a finger resting at (`x`, `y`) puts under the data wheel
/// (Jay, 17 Nov: hold a control and turn the wheel): one with a value, not
/// a button or a faint control. The wheel then steps its row as its arrows
/// do (a slider moves a hundredth of its travel a detent,
/// [`EventKind::Value`]). A knob's and a slider's are drags, so the finger
/// may move on them and keep the wheel.
pub fn held(
    panel: &Panel,
    controls: &[Control],
    names: &[String],
    (x, y): (i32, i32),
    r: Rect,
) -> Option<Target> {
    let p = panel.at(r, controls, x, y)?;
    let c = controls.get(p.row).filter(|c| !c.faint)?;
    let name = names.get(p.row).cloned().unwrap_or_default();
    match c.look {
        Look::Button(_) | Look::Primary(_) => None,
        Look::Knob { .. } => Some(Target::drag("knob", p.row, name, panel.knob_target(&p))),
        Look::Slider { .. } => Some(Target::drag("slider", p.row, name, p.control)),
        _ => Some(Target::tap("control", p.row, name, p.control)),
    }
}

/// The largest size from `px` down to `min` at which `s` fits in `w`.
/// A knob's name as drawn over it, `w` pixels wide: whole on one line if
/// it fits; with `two` lines, split at the space that leaves the longer
/// half shortest; cut with "…" (the last line) only if it still doesn't
/// fit.
pub fn knob_name_lines(fonts: &mut Fonts, name: &str, w: i32, two: bool) -> Vec<String> {
    const PX: f32 = 13.0;
    if fonts.measure(FontId::Sans, PX, name) <= w || !two {
        return vec![fit_text(fonts, name, w)];
    }
    let split = name
        .char_indices()
        .filter(|(_, c)| *c == ' ')
        .map(|(i, _)| (&name[..i], &name[i + 1..]))
        .min_by_key(|(a, b)| {
            fonts
                .measure(FontId::Sans, PX, a)
                .max(fonts.measure(FontId::Sans, PX, b))
        });
    match split {
        Some((a, b)) => vec![fit_text(fonts, a, w), fit_text(fonts, b, w)],
        None => vec![fit_text(fonts, name, w)],
    }
}

/// `s` cut with "…" to `w` pixels at the knob names' size.
fn fit_text(fonts: &mut Fonts, s: &str, w: i32) -> String {
    fonts.face(FontId::Sans).fit(13.0, s, w)
}

pub(crate) fn fit(cx: &mut PaintCx, font: FontId, px: f32, min: f32, s: &str, w: i32) -> f32 {
    let mut size = px;
    while size > min && cx.measure(font, size, s) > w {
        size -= 1.0;
    }
    size
}

/// A knob in the Synth tab's style: the track, the lit arc and the
/// pointer (`colors`: track, arc, pointer).
pub(crate) fn knob(
    cx: &mut PaintCx,
    centre: (f32, f32),
    d: f32,
    pos: f32,
    bipolar: bool,
    colors: [Color; 3],
) {
    draw_knob(
        cx,
        centre,
        d,
        pos,
        bipolar,
        colors,
        (d / 9.0).clamp(3.0, 5.0),
    );
}

fn draw_knob(
    cx: &mut PaintCx,
    (x, y): (f32, f32),
    d: f32,
    pos: f32,
    bipolar: bool,
    colors: [Color; 3],
    width: f32,
) {
    let [track, lit, pointer] = colors;
    let rad = d * 0.5 - (width * 0.5 + 0.5).max(3.0);
    let bbox = Rect::new(
        (x - d * 0.5) as i32 - 2,
        (y - d * 0.5) as i32 - 2,
        d as i32 + 5,
        d as i32 + 5,
    );
    let mut m = Shape::new(bbox);
    m.arc(x, y, rad, A0, A1, width);
    m.draw(cx.canvas, track);
    let at = A0 + (A1 - A0) * pos.clamp(0.0, 1.0);
    let from = if bipolar { 1.5 * PI } else { A0 };
    let (a, b) = if at < from { (at, from) } else { (from, at) };
    if b - a > 0.01 {
        let mut m = Shape::new(bbox);
        m.arc(x, y, rad, a, b, width);
        m.draw(cx.canvas, lit);
    }
    let mut m = Shape::new(bbox);
    m.disc(x + rad * at.cos(), y + rad * at.sin(), width * 0.8);
    m.draw(cx.canvas, pointer);
}

/// Draws the panel in `r`: `values` are the rows' values as text, `names`
/// their names; `selected` is outlined, lit when `editing`.
#[allow(clippy::too_many_arguments)]
pub fn paint(
    cx: &mut PaintCx,
    r: Rect,
    panel: &Panel,
    controls: &[Control],
    names: &[String],
    values: &[String],
    typed: &[usize],
    selected: usize,
    editing: bool,
) {
    let t = cx.theme.clone();
    if panel.sections.first().is_some_and(Section::bank_selector) {
        for p in panel.place(r, controls) {
            let row = p.row;
            let c = &controls[row];
            let active = selected == row && !c.faint;
            let bg = if active { t.accent } else { t.surface };
            let ink = if c.faint {
                t.text_faint
            } else if active {
                t.on_accent
            } else {
                t.text
            };
            let b = p.control;
            cx.canvas.fill_rect(b, t.outline);
            cx.canvas.fill_rect(b.inset(1), bg);
            if active && editing {
                cx.canvas.stroke_round_rect(b.inset(4), 0, 2, ink);
            }
            let (head, body) = b.inset_xy(12, 7).take_top(30);
            let name = match names[row].as_str() {
                "Wow & flutter" => "Wow",
                "Filter envelope" => "Env",
                other => other,
            };
            let label = format!("Q{row}  {name}");
            let px = fit(cx, FontId::Mono, 24., 14., &label, head.w);
            cx.text(FontId::Mono, px, head, Align::Left, ink, &label);
            let value = &values[row];
            let (body, align) = if matches!(c.look, Look::Chip) {
                let (less, mid, more) = p.arrows(&c.look);
                cx.text(
                    FontId::Mono,
                    32.,
                    less.intersect(body),
                    Align::Center,
                    ink,
                    "‹",
                );
                cx.text(
                    FontId::Mono,
                    32.,
                    more.intersect(body),
                    Align::Center,
                    ink,
                    "›",
                );
                (mid.intersect(body), Align::Center)
            } else {
                (body, Align::Right)
            };
            let px = fit(cx, FontId::Mono, 37., 14., value, body.w);
            cx.text(FontId::Mono, px, body, align, ink, value);
        }
        return;
    }
    for (s, sr) in panel.sections.iter().zip(panel.section_rects(r)) {
        cx.canvas.fill_round_rect(sr, t.round(12), t.surface);
        if s.lit {
            cx.canvas.stroke_round_rect(sr, t.round(12), 2, t.accent);
        } else {
            cx.canvas.stroke_round_rect(sr, t.round(12), 1, t.outline);
        }
        let head = sr.inset(PAD).take_top(s.heading_h()).0;
        let title_px = if s.roomier { 18.0 } else { 12.0 };
        cx.text(
            FontId::Bold,
            title_px,
            head,
            Align::Left,
            t.accent,
            &s.title.to_uppercase(),
        );
        if !s.note.is_empty() {
            let tw = cx.measure(FontId::Bold, title_px, &s.title.to_uppercase());
            let note = Rect::new(head.x + tw + 8, head.y, (head.w - tw - 8).max(0), head.h);
            let ink = match s.note_tone {
                Tone::Dim => t.text_dim,
                tone => t.readable(t.tone(tone), t.surface),
            };
            let px = if s.roomier {
                fit(cx, FontId::Sans, 16.0, 12.0, &s.note, note.w)
            } else {
                12.0
            };
            cx.text(FontId::Sans, px, note, Align::Right, ink, &s.note);
        }
        if !s.foot.is_empty() {
            let foot = sr.inset(PAD).take_bottom(FOOT_H).0;
            cx.text(FontId::Sans, 12.0, foot, Align::Center, t.text_dim, &s.foot);
        }
    }
    let ctrl = t.raised;
    for p in panel.place(r, controls) {
        let (Some(c), Some(name), Some(value)) =
            (controls.get(p.row), names.get(p.row), values.get(p.row))
        else {
            continue;
        };
        let faint = if p.roomier {
            t.text_faint.mix(t.text_dim, 0.35)
        } else {
            t.text_faint
        };
        let ink = if c.faint { faint } else { t.text };
        let dim = if c.faint {
            faint
        } else if p.roomier {
            t.text_dim.mix(t.text, 0.65)
        } else {
            t.text_dim
        };
        let lit = match (c.faint, c.tint) {
            (true, _) => faint,
            (false, Some(tint)) => tint,
            (false, None) => t.accent,
        };
        let on = p.row == selected;
        let name = p.caption.unwrap_or(name);
        let (label_font, label_px, label_h, value_px, value_h) = if p.roomier {
            (FontId::Bold, 18.0, ROOMIER_LABEL_H, 24.0, ROOMIER_VALUE_H)
        } else {
            (FontId::Sans, 13.0, LABEL_H, 17.0, KNOB_VALUE_H)
        };
        let (label, _) = p.rect.take_top(label_h);
        match &c.look {
            Look::Knob { pos, bipolar, .. } => {
                let lines = knob_name_lines(cx.fonts, name, p.rect.w, p.tall);
                // One line sits on the lower of two, by the knob.
                let first = if p.tall { 2 - lines.len() as i32 } else { 0 };
                for (i, line) in lines.iter().enumerate() {
                    let at = Rect::new(
                        label.x,
                        label.y + (first + i as i32) * label_h,
                        label.w,
                        label_h,
                    );
                    let px = fit(cx, label_font, label_px, 13.0, line, at.w);
                    cx.text(
                        label_font,
                        px,
                        at,
                        Align::Center,
                        c.tint
                            .filter(|_| !c.faint)
                            .map_or(dim, |tint| t.readable(tint, t.surface)),
                        line,
                    );
                }
                let name_h = if p.tall { 2 * label_h } else { label_h };
                let mid_x = p.rect.x as f32 + p.rect.w as f32 / 2.0;
                let (diameter, gap) = if p.roomier {
                    (ROOMIER_KNOB_D, 6)
                } else {
                    (KNOB_D, 5)
                };
                let mid_y = (p.rect.y + name_h + gap) as f32 + diameter as f32 / 2.0;
                let colors = [t.raised.mix(t.outline, 0.5), lit, ink];
                if p.roomier {
                    draw_knob(
                        cx,
                        (mid_x, mid_y),
                        diameter as f32,
                        *pos,
                        *bipolar,
                        colors,
                        7.0,
                    );
                } else {
                    knob(cx, (mid_x, mid_y), diameter as f32, *pos, *bipolar, colors);
                }
                let vr = p.rect.take_bottom(value_h).0;
                let px = fit(cx, FontId::Bold, value_px, 12.0, value, vr.w);
                cx.text(
                    FontId::Bold,
                    px,
                    vr,
                    Align::Center,
                    if on && editing { t.accent } else { ink },
                    value,
                );
            }
            Look::Choice {
                options,
                on: k,
                off,
            }
            | Look::Grid {
                options,
                on: k,
                off,
                ..
            } => {
                if p.control != p.rect {
                    cx.text(label_font, label_px, label, Align::Left, dim, name);
                }
                let option_px = if p.roomier { 19.0 } else { 14.0 };
                for (i, (o, b)) in options.iter().zip(&p.options).enumerate() {
                    let lit_one = i == *k && !c.faint;
                    cx.canvas.fill_round_rect(
                        *b,
                        t.round(8),
                        if lit_one { t.picked() } else { ctrl },
                    );
                    let fg = if lit_one {
                        t.on_picked()
                    } else if c.faint || off.contains(&i) {
                        faint
                    } else {
                        t.text
                    };
                    let px = fit(cx, FontId::Bold, option_px, 11.0, o, b.w - 8);
                    cx.text(FontId::Bold, px, b.inset_xy(4, 0), Align::Center, fg, o);
                }
            }
            Look::Chip | Look::Stepper => {
                if p.beside_knobs {
                    let px = fit(cx, label_font, label_px, 12.0, name, label.w);
                    cx.text(label_font, px, label, Align::Center, dim, name);
                } else if p.control != p.rect {
                    cx.text(label_font, label_px, label, Align::Left, dim, name);
                }
                let (less, mid, more) = p.arrows(&c.look);
                let arrows = if on && editing { t.accent } else { dim };
                if matches!(c.look, Look::Stepper) {
                    cx.canvas.fill_round_rect(less, t.round(8), ctrl);
                    cx.canvas.fill_round_rect(more, t.round(8), ctrl);
                    cx.text(FontId::Bold, 20.0, less, Align::Center, ink, "−");
                    cx.text(FontId::Bold, 20.0, more, Align::Center, ink, "+");
                } else {
                    if p.beside_knobs {
                        cx.canvas.fill_round_rect(less, t.round(8), ctrl);
                        cx.canvas.fill_round_rect(more, t.round(8), ctrl);
                    } else {
                        cx.canvas.fill_round_rect(p.control, t.round(8), ctrl);
                    }
                    let px = if p.roomier { 28.0 } else { 18.0 };
                    cx.text(FontId::Bold, px, less, Align::Center, arrows, "‹");
                    cx.text(FontId::Bold, px, more, Align::Center, arrows, "›");
                }
                let px = fit(
                    cx,
                    FontId::Bold,
                    if p.roomier { value_px } else { 15.0 },
                    11.0,
                    value,
                    mid.w - 4,
                );
                cx.text(
                    FontId::Bold,
                    px,
                    mid,
                    Align::Center,
                    if on && editing { t.accent } else { ink },
                    value,
                );
                if typed.contains(&p.row) && !c.faint {
                    // A dotted line under the value: it can be typed.
                    let y = mid.bottom() - 6;
                    let mut x = mid.x + 8;
                    while x + 4 <= mid.right() - 8 {
                        cx.canvas.fill_rect(Rect::new(x, y, 4, 2), t.text_dim);
                        x += 8;
                    }
                }
            }
            Look::Toggle(state) => {
                let sw = p.switch();
                if p.beside_knobs {
                    let px = fit(cx, label_font, label_px, 12.0, name, label.w);
                    cx.text(label_font, px, label, Align::Center, dim, name);
                    cx.text(
                        FontId::Bold,
                        value_px,
                        p.rect.take_bottom(value_h).0,
                        Align::Center,
                        if on && editing { t.accent } else { ink },
                        if *state { "On" } else { "Off" },
                    );
                } else {
                    let text = Rect::new(p.rect.x, p.rect.y, sw.x - p.rect.x - 8, p.rect.h);
                    let px = if p.roomier { 19.0 } else { 14.0 };
                    cx.text(FontId::Bold, px, text, Align::Left, ink, name);
                }
                let on_now = *state && !c.faint;
                cx.canvas
                    .fill_round_rect(sw, sw.h / 2, if on_now { t.picked() } else { ctrl });
                let d = sw.h - 6;
                let kx = if *state { sw.right() - d - 3 } else { sw.x + 3 };
                cx.canvas.fill_round_rect(
                    Rect::new(kx, sw.y + 3, d, d),
                    d / 2,
                    if c.faint { faint } else { t.role(Role::Handle) },
                );
            }
            Look::Button(text) | Look::Primary(text) => {
                if p.tall {
                    // Its name centred on two lines, as the knobs' beside it.
                    let lines = knob_name_lines(cx.fonts, name, p.rect.w, true);
                    let first = 2 - lines.len() as i32;
                    for (i, line) in lines.iter().enumerate() {
                        let at = Rect::new(
                            label.x,
                            label.y + (first + i as i32) * LABEL_H,
                            label.w,
                            LABEL_H,
                        );
                        cx.text(FontId::Sans, 13.0, at, Align::Center, dim, line);
                    }
                } else if p.control != p.rect {
                    cx.text(label_font, label_px, label, Align::Left, dim, name);
                }
                let primary = matches!(c.look, Look::Primary(_));
                let (fill, fg, px) = match (primary, c.faint, c.lit) {
                    (true, false, _) => (t.accent, t.on_accent, 17.0),
                    (true, true, _) => (ctrl, ink, 17.0),
                    // On: filled in its tone.
                    (false, false, Some(tone)) => {
                        let fill = t.tone(tone);
                        (fill, t.ink_on(fill), 14.0)
                    }
                    _ => (ctrl, ink, 14.0),
                };
                cx.canvas.fill_round_rect(p.control, t.round(10), fill);
                // A button among knobs is narrow: its word closer to the edge.
                let inset = if p.tall { 3 } else { 8 };
                let px = if p.roomier { 20.0 } else { px };
                let px = fit(cx, FontId::Bold, px, 11.0, text, p.control.w - 2 * inset);
                cx.text(
                    FontId::Bold,
                    px,
                    p.control.inset_xy(inset, 0),
                    Align::Center,
                    fg,
                    text,
                );
            }
            Look::Pads(cells) => {
                if p.control != p.rect {
                    cx.text(FontId::Sans, label_px, label, Align::Left, dim, name);
                }
                for (cell, b) in cells.iter().zip(&p.options) {
                    match cell.tint {
                        Some(k) => {
                            let tint = t.track[k % t.track.len()];
                            let tint = if c.faint {
                                tint.mix(t.surface, 0.6)
                            } else {
                                tint
                            };
                            cx.canvas.fill_round_rect(*b, 5, tint);
                            let px = fit(cx, FontId::Bold, 11.0, 9.0, &cell.text, b.w - 4);
                            let ink = t.ink_on(tint);
                            cx.text(FontId::Bold, px, *b, Align::Center, ink, &cell.text);
                        }
                        None => {
                            let fill = if cell.used {
                                ctrl
                            } else {
                                t.bg.mix(t.surface, 0.5)
                            };
                            cx.canvas.fill_round_rect(*b, 5, fill);
                            cx.canvas.stroke_round_rect(*b, 5, 1, t.outline);
                        }
                    }
                    if cell.picked && !c.faint {
                        cx.canvas.stroke_round_rect(
                            b.inset(-2),
                            t.round(6),
                            2,
                            t.role(Role::Highlight),
                        );
                    }
                }
            }
            Look::Slider { pos } => {
                if p.control != p.rect {
                    let (name_r, value_r) = (
                        label.take_left(label.w / 2).0,
                        label.take_right(label.w / 2).0,
                    );
                    cx.text(FontId::Sans, 13.0, name_r, Align::Left, dim, name);
                    cx.text(FontId::Bold, 13.0, value_r, Align::Right, ink, value);
                }
                let (x0, x1) = p.slide();
                let cy = p.control.y + p.control.h / 2;
                cx.canvas
                    .fill_round_rect(Rect::new(x0 - 3, cy - 3, x1 - x0 + 6, 6), 3, ctrl);
                let hx = p.handle_x(*pos);
                if hx > x0 {
                    cx.canvas
                        .fill_round_rect(Rect::new(x0 - 3, cy - 3, hx - x0 + 3, 6), 3, lit);
                }
                cx.canvas.fill_round_rect(
                    Rect::new(hx - HANDLE_D / 2, cy - HANDLE_D / 2, HANDLE_D, HANDLE_D),
                    HANDLE_D / 2,
                    if c.faint {
                        t.text_faint
                    } else {
                        t.role(Role::Handle)
                    },
                );
            }
        }
        if on {
            let ring = match c.look {
                Look::Knob { .. } => p.rect.inset(-5),
                _ => p.control.inset(-4),
            };
            let color = if editing {
                t.accent
            } else {
                t.outline.mix(t.accent, 0.6)
            };
            cx.canvas.stroke_round_rect(ring, t.round(12), 2, color);
        } else if c.outlined {
            let ring = match c.look {
                Look::Knob { .. } => p.rect.inset(-5),
                _ => p.control.inset(-4),
            };
            cx.canvas.stroke_round_rect(ring, t.round(12), 1, t.accent);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roomier_sizing_is_local_to_the_section_and_keeps_plain_switches_inline() {
        let section = Section::new(
            "Trim",
            1,
            vec![vec![Item::new(0)], vec![Item::new(1)], vec![Item::new(2)]],
        );
        let controls = [
            Control::new(Look::Knob {
                pos: 0.0,
                steps: 100,
                bipolar: false,
            }),
            Control::new(Look::Button("Normalize".into())),
            Control::new(Look::Toggle(false)),
        ];
        let mut expanded = section.clone();
        expanded.set_roomier();
        let panel = Panel {
            sections: vec![expanded, section],
        };
        let placed = panel.place(Rect::new(0, 0, 644, 300), &controls);
        let heights: Vec<_> = placed.iter().map(|p| p.control.h).collect();
        assert_eq!(heights, [130, 60, 48, KNOB_H, CTRL_H, SWITCH_H]);
        for p in [&placed[2], &placed[5]] {
            assert_eq!(p.switch().right(), p.rect.right());
        }
    }

    #[test]
    fn roomier_options_fit_and_keep_wide_values_between_the_arrows() {
        let mut options = Section::new(
            "Options",
            260,
            vec![
                vec![Item::new(0)],
                vec![Item::new(1).labelled()],
                vec![Item::new(2).labelled()],
            ],
        )
        .from_top();
        options.set_roomier();
        let panel = Panel {
            sections: vec![options],
        };
        let controls = [
            Control::new(Look::Toggle(false)),
            Control::new(Look::Chip),
            Control::new(Look::Chip),
        ];
        let r = Rect::new(0, 0, 260, 300);
        let places = panel.place(r, &controls);
        assert!(places[2].rect.bottom() <= r.bottom() - PAD);
        let mut fonts = Fonts::embedded();
        for p in &places[1..] {
            let (less, value, more) = p.arrows(&Look::Chip);
            assert_eq!((less.w, more.w, value.h), (48, 48, 60));
            assert!(fonts.measure(FontId::Bold, 18.0, "Zero crossing") <= value.w - 4);
            for (button, delta) in [(less, -1), (more, 1)] {
                let finger = (
                    0,
                    Touch::Down,
                    button.x + button.w / 2,
                    button.y + button.h / 2,
                );
                assert_eq!(
                    touch(&panel, &controls, &[], &mut None, finger, r),
                    Some(EventKind::Step {
                        index: p.row,
                        delta
                    })
                );
            }
        }
    }

    /// A slider follows the finger from where it lands (layout spec 1a):
    /// landing anywhere on it moves nothing, and a drag moves the handle
    /// as far as the finger goes.
    #[test]
    fn a_slider_follows_the_finger_from_where_it_lands() {
        let panel = Panel {
            sections: vec![Section::new("Scenes", 1, vec![vec![Item::new(0)]])],
        };
        let controls = vec![Control::new(Look::Slider { pos: 0.5 })];
        let r = Rect::new(0, 0, 400, 200);
        let p = panel.place(r, &controls).remove(0);
        let (x0, x1) = p.slide();
        let y = p.control.y + p.control.h / 2;
        let mut drag = None;
        let mut touch = |phase, x| touch(&panel, &controls, &[], &mut drag, (1, phase, x, y), r);
        // Landing near the left end: no jump, only the row picked.
        assert_eq!(touch(Touch::Down, x0 + 2), Some(EventKind::Select(0)));
        let quarter = (x1 - x0) / 4;
        let Some(EventKind::Value(v)) = touch(Touch::Move, x0 + 2 + quarter) else {
            panic!("a value");
        };
        assert!((v - 0.75).abs() < 0.01, "{v}");
        assert_eq!(touch(Touch::Move, x1 + 400), Some(EventKind::Value(1.0)));
        assert_eq!(touch(Touch::Up, x1), None);
    }
}
