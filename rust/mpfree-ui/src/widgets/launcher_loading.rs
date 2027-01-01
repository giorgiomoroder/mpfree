//! MPFree launcher only. The wordmark is drawn once, and only the status
//! area changes as the app opens its kits and connects the hardware.
use super::{Align, Color, FontId, Loading, PaintCx, Rect};

const BRIGHT: Color = Color::rgb(0xff0000);
const RED: Color = Color::rgb(0xdc0000);
const DARK: Color = Color::rgb(0x500000);

const M: [u16; 9] = [
    0x183, 0x1c7, 0x1ef, 0x1ff, 0x1bb, 0x193, 0x183, 0x183, 0x183,
];
const P: [u16; 9] = [0x7e, 0x7f, 0x63, 0x63, 0x7f, 0x7e, 0x60, 0x60, 0x60];
const F: [u16; 9] = [0x7f, 0x7f, 0x60, 0x60, 0x7e, 0x7e, 0x60, 0x60, 0x60];
const R: [u16; 9] = [0x7e, 0x7f, 0x63, 0x63, 0x7e, 0x7c, 0x6e, 0x67, 0x63];
const E: [u16; 9] = [0x7f, 0x7f, 0x60, 0x60, 0x7e, 0x60, 0x60, 0x7f, 0x7f];
const WIDTH: i32 = 9 + 5 * (1 + 7);

pub(super) fn status_region(r: Rect) -> Rect {
    r.take_top(r.h / 2).1
}

pub(super) fn paint(w: &Loading, cx: &mut PaintCx, r: Rect) {
    cx.canvas.fill_rect(r, Color::rgb(0));
    let unit = (r.w / 58).min(r.h / 34).max(1);
    let width = WIDTH * unit;
    let left = r.x + (r.w - width) / 2;
    let status = status_region(r);
    if cx.canvas.clip().y < status.y {
        let top = status.y - 11 * unit;
        for (dy, color) in [(unit / 2, DARK), (0, BRIGHT)] {
            let mut x = left;
            for (cols, rows) in [(9, M), (7, P), (7, F), (7, R), (7, E), (7, E)] {
                for (y, bits) in rows.into_iter().enumerate() {
                    for col in 0..cols {
                        if bits & (1 << (cols - col - 1)) != 0 {
                            cx.canvas.fill_rect(
                                Rect::new(x + col * unit, top + y as i32 * unit + dy, unit, unit),
                                color,
                            );
                        }
                    }
                }
                x += (cols + 1) * unit;
            }
        }
    }
    let bar = Rect::new(left, status.y + 4 * unit, width, 2 * unit);
    let value = w.progress.clamp(0., 1.);
    let blocks = 25;
    let lit = (value * blocks as f32).round() as i32;
    for i in 0..blocks {
        let x = left + i * 2 * unit;
        cx.canvas.fill_rect(
            Rect::new(x, bar.y, unit, bar.h),
            if i < lit { BRIGHT } else { DARK },
        );
    }
    cx.fonts.set_sample_bitmap(true);
    let head = Rect::new(left, status.y, width, 3 * unit);
    let px = (unit as f32 * 1.85).max(14.);
    let (pct, msg) = head.take_right(6 * unit);
    cx.text(FontId::Mono, px, msg, Align::Left, BRIGHT, &w.message);
    cx.text(
        FontId::Mono,
        px,
        pct,
        Align::Right,
        BRIGHT,
        &if w.failed {
            "ERR".into()
        } else {
            format!("{}%", (100. * value).floor() as i32)
        },
    );
    let detail = Rect::new(left, bar.bottom() + unit, width, 3 * unit);
    cx.text(
        FontId::Mono,
        (unit as f32 * 1.22).max(14.),
        detail,
        Align::Center,
        if w.failed { BRIGHT } else { RED },
        &w.detail,
    );
    let hint = Rect::new(left, r.bottom() - 4 * unit, width, 3 * unit);
    cx.text(
        FontId::Mono,
        unit.max(14) as f32,
        hint,
        Align::Center,
        RED,
        &w.hint,
    );
    cx.fonts.set_sample_bitmap(false);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Fonts, SoftCanvas, Theme, Widget};

    #[test]
    fn red_launcher_keeps_wordmark_and_reports_failures() {
        let mut w = Loading::new("MPFree", "Pad player");
        w.enable_launcher();
        w.message = "Loading drum kits".into();
        w.detail = "Step 1 of 6   ·   Reading the kits file".into();
        w.hint = "Tap the screen for the console".into();
        w.progress = 0.34;
        let r = Rect::new(0, 0, 1280, 800);
        let mut fb = SoftCanvas::new(r.w, r.h);
        let mut fonts = Fonts::embedded();
        fonts.log_text(true);
        let theme = Theme::dark();
        for failed in [false, true] {
            w.failed = failed;
            if failed {
                w.message = "Could not start".into();
                w.detail = "Sound card unavailable".into();
            }
            w.paint(
                &mut PaintCx {
                    canvas: &mut fb,
                    fonts: &mut fonts,
                    theme: &theme,
                },
                r,
            );
            assert_eq!(w.changed_parts(r), Some(vec![status_region(r)]));
            let lines = fonts.take_text();
            assert_eq!(lines[0].text, w.message);
            assert_eq!(lines[1].text, if failed { "ERR" } else { "34%" });
            assert_eq!(lines[2].text, w.detail);
            let rgb = fb.to_rgb();
            assert!(rgb.chunks_exact(3).all(|p| p[1] == 0 && p[2] == 0));
            assert_eq!(fb.pixel(0, 0), Color::rgb(0));
            assert_eq!(fb.pixel(110, 180), BRIGHT);
            if let Some(dir) = std::env::var_os("MPFREE_ROOMIER_PICTURES") {
                let name = if failed {
                    "loading-failed.png"
                } else {
                    "loading.png"
                };
                std::fs::write(
                    std::path::Path::new(&dir).join(name),
                    crate::png::encode_rgb_small(1280, 800, &rgb),
                )
                .unwrap();
            }
        }
    }
}
