//! Main strip for the sampler. The app owns the values and the cursor.
//! The field order is shared by the wheel, the drawing and the touch map.
use mpfree_ui::{Align, EventKind, FontId, PaintCx, Rect, Role, Target, Touch, Widget};

pub const CLASSIC: &str = "smp-classic";
pub const FIELDS: usize = 12;
const KEYS: [&str; FIELDS] = [
    "Sq:", "Project:", "Now:", "BPM:", "Timing:", "Tsig:", "Tr:", "On:", "Bars:", "Pgm:", "Loop:",
    "Count:",
];

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Classic {
    pub project: String,
    pub sequence: String,
    pub now: String,
    pub tempo: String,
    pub timing: String,
    pub signature: String,
    pub track: String,
    pub on: String,
    pub destination: String,
    pub bars: String,
    pub loop_state: String,
    pub count: String,
    pub focus: Option<usize>,
    pub editing: bool,
}

impl Classic {
    fn values(&self) -> [&str; FIELDS] {
        [
            &self.sequence,
            &self.project,
            &self.now,
            &self.tempo,
            &self.timing,
            &self.signature,
            &self.track,
            &self.on,
            &self.bars,
            &self.destination,
            &self.loop_state,
            &self.count,
        ]
    }

    fn cells(r: Rect) -> [Rect; FIELDS] {
        // Keep stable field IDs even though Now spans two rows and Tsig
        // shares the third row with Bars.
        let cell = |l: i32, top: i32, right: i32, bottom: i32| {
            let x = |k: i32| r.x + r.w * k / 100;
            let y = |k: i32| r.y + r.h * k / 4;
            Rect::new(x(l), y(top), x(right) - x(l), y(bottom) - y(top))
        };
        [
            cell(0, 0, 36, 1),
            cell(36, 0, 64, 1),
            cell(64, 0, 100, 2),
            cell(0, 1, 31, 2),
            cell(31, 1, 64, 2),
            cell(64, 2, 82, 3),
            cell(0, 2, 49, 3),
            cell(49, 2, 64, 3),
            cell(82, 2, 100, 3),
            cell(0, 3, 64, 4),
            cell(64, 3, 82, 4),
            cell(82, 3, 100, 4),
        ]
    }
}

/// The counter uses the same textual value as the touch map. Allow for
/// signed count-ins and extra digits in long arrangements and odd meters.
fn counter(cx: &mut PaintCx, r: Rect, value: &str) -> bool {
    // Segments clockwise from top, then the middle bar.
    const DIGITS: [u8; 10] = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f];
    let mut units = 0;
    for b in value.bytes() {
        units += match b {
            b'.' => 2,
            b'0'..=b'9' | b'-' => 6,
            _ => return false,
        };
    }
    if units == 0 {
        return false;
    }
    let unit = ((r.w - 8) / units).min((r.h - 6) / 8);
    let row = ((r.h - 10) / 8).min(unit + 2).max(unit);
    if unit < 2 {
        return false;
    }
    let t = cx.theme;
    let lit = t.record();
    let dim = t.bg.mix(lit, 0.16);
    let mut x = r.right() - units * unit - 4;
    let y = r.y + (r.h - 8 * row) / 2;
    cx.canvas
        .fill_rect(Rect::new(x - 4, y - 1, units * unit + 8, 8 * row + 2), t.bg);
    for b in value.bytes() {
        if b == b'.' {
            cx.canvas
                .fill_rect(Rect::new(x, y + 7 * row, unit, unit), lit);
            x += 2 * unit;
            continue;
        }
        let mask = if b == b'-' {
            0x40
        } else {
            DIGITS[(b - b'0') as usize]
        };
        let h = |dy| Rect::new(x + unit, y + dy, unit * 3, unit);
        let v = |dx, dy| Rect::new(x + dx, y + dy, unit, 3 * row - 1);
        let low = 4 * row + 1;
        let right = 4 * unit;
        let strokes = [
            h(0),
            v(right, 1),
            v(right, low),
            h(7 * row),
            v(0, low),
            v(0, 1),
            h((8 * row - unit) / 2),
        ];
        for (i, stroke) in strokes.into_iter().enumerate() {
            cx.canvas.fill_round_rect(
                stroke,
                unit / 2,
                if mask & (1 << i) != 0 { lit } else { dim },
            );
        }
        x += 6 * unit;
    }
    true
}

impl Widget for Classic {
    fn paint(&self, cx: &mut PaintCx, r: Rect) {
        let t = cx.theme;
        let (glass, value, label, line) = (t.bg, t.text, t.text_dim, t.accent);
        let (pick, inverse) = (t.picked(), t.on_picked());
        let cells = Self::cells(r);
        let values = self.values();
        cx.canvas.fill_rect(r, glass);
        cx.canvas.stroke_round_rect(r, 0, 2, line);
        cx.canvas
            .fill_rect(Rect::new(r.x, cells[3].y, cells[2].x - r.x, 1), line);
        let track = Rect::new(
            r.x + 4,
            cells[6].y,
            cells[2].x - r.x - 7,
            r.bottom() - cells[6].y - 4,
        );
        cx.canvas.stroke_round_rect(track, 0, 2, line);
        for x in (track.x + 3..track.right() - 4).step_by(7) {
            cx.canvas.fill_rect(Rect::new(x, cells[9].y, 3, 1), line);
        }

        let px = (r.h as f32 / 4.0 * 0.67).clamp(16., 27.);
        for (i, cell) in cells.into_iter().enumerate() {
            let focused = self.focus == Some(i);
            if focused {
                let fill = cell.inset_xy(7, 4);
                cx.canvas.fill_rect(fill, pick);
                if self.editing {
                    cx.canvas.stroke_round_rect(fill.inset(2), 0, 2, inverse);
                }
            }
            let key = KEYS[i];
            let text = if values[i].is_empty() {
                "—"
            } else {
                values[i]
            };
            let key = if i == 2 { "Now" } else { key };
            let words = cell.inset_xy(if r.w < 900 { 9 } else { 14 }, 0);
            let (label_px, gap) = if i == 2 {
                ((px - 4.).min(19.), 4)
            } else if r.w < 900 {
                (px - 5., 6)
            } else {
                (px - 3., 8)
            };
            let (mut left, right) = words.take_left(cx.measure(FontId::Mono, label_px, key) + gap);
            if i == 2 {
                left.h /= 2;
            }
            cx.text(
                FontId::Mono,
                label_px,
                left,
                Align::Left,
                if focused { inverse } else { label },
                key,
            );
            if i == 2 && t.is_sample_amber() && counter(cx, right, text) {
                continue;
            }
            if t.is_sample_amber() && matches!(i, 7 | 10 | 11) && right.w >= 82 {
                let lit = matches!(text, "YES" | "ON");
                let lamp = Rect::new(right.x, right.y + right.h / 2 - 7, 14, 14);
                cx.canvas
                    .fill_round_rect(lamp, 7, if lit { t.accent2 } else { t.outline });
                cx.canvas.fill_round_rect(
                    lamp.inset(2),
                    5,
                    if lit {
                        t.role(Role::Highlight)
                    } else {
                        t.surface
                    },
                );
            }
            let align = if matches!(i, 0 | 1 | 3 | 4 | 6 | 9) {
                Align::Left
            } else {
                Align::Right
            };
            let value = if matches!(i, 3 | 8) { t.accent } else { value };
            cx.text(
                FontId::Mono,
                px,
                right,
                align,
                if focused { inverse } else { value },
                text,
            );
        }
    }

    fn targets(&self, r: Rect) -> Vec<Target> {
        let values = self.values();
        Self::cells(r)
            .into_iter()
            .enumerate()
            .map(|(i, cell)| Target::tap("field", i, format!("{} {}", KEYS[i], values[i]), cell))
            .collect()
    }

    fn touch(&mut self, _: u64, phase: Touch, x: i32, y: i32, r: Rect) -> Option<EventKind> {
        if phase != Touch::Down {
            return None;
        }
        Self::cells(r)
            .iter()
            .position(|cell| cell.contains(x, y))
            .map(EventKind::Select)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mpfree_ui::{Fonts, SoftCanvas, Theme};

    #[test]
    fn classic_fields_share_touch_and_draw_bounds() {
        let r = Rect::new(7, 62, 1261, 160);
        let mut w = Classic::default();
        let targets = w.targets(r);
        assert_eq!(targets.len(), FIELDS);
        assert_eq!(targets[2].rect.h, r.h / 2);
        assert_eq!(targets[5].rect.y, targets[8].rect.y);
        assert_eq!(targets[2].rect.bottom(), targets[5].rect.y);
        for (i, target) in targets.iter().enumerate() {
            for other in &targets[..i] {
                assert!(target.rect.intersect(other.rect).is_empty());
            }
        }
        for (i, target) in targets.iter().enumerate() {
            assert_eq!(target.index, i);
            let (x, y) = target.centre();
            assert_eq!(w.touch(1, Touch::Down, x, y, r), Some(EventKind::Select(i)));
            assert_eq!(w.touch(1, Touch::Up, x, y, r), None);
        }
        assert_eq!(w.touch(1, Touch::Down, r.right(), r.y, r), None);
    }

    #[test]
    fn classic_counter_handles_count_in_and_falls_back_for_missing_time() {
        let t = Theme::dark().sample_amber();
        let r = Rect::new(0, 0, 200, 40);
        let mut canvas = SoftCanvas::new(r.w, r.h);
        let mut fonts = Fonts::embedded();
        let mut cx = PaintCx {
            canvas: &mut canvas,
            theme: &t,
            fonts: &mut fonts,
        };
        assert!(!counter(&mut cx, r, "—"));
        assert!(counter(&mut cx, r, "-001.01.48"));
        assert!((0..r.w).any(|x| canvas.pixel(x, 20) == t.record()));
    }

    #[test]
    fn classic_amber_has_a_distinct_edit_cursor() {
        let mut w = Classic {
            focus: Some(6),
            track: "01 Drums".into(),
            ..Classic::default()
        };
        let t = Theme::dark().sample_amber();
        let r = Rect::new(0, 0, 1260, 160);
        let mut canvas = SoftCanvas::new(r.w, r.h);
        let mut fonts = Fonts::embedded();
        let cell = Classic::cells(r)[6];
        for editing in [false, true] {
            w.editing = editing;
            w.paint(
                &mut PaintCx {
                    canvas: &mut canvas,
                    theme: &t,
                    fonts: &mut fonts,
                },
                r,
            );
            assert_eq!(
                canvas.pixel(10, cell.y + 6),
                if editing { t.on_picked() } else { t.picked() }
            );
            assert_eq!(canvas.pixel(12, cell.y + 10), t.picked());
        }
    }
}
