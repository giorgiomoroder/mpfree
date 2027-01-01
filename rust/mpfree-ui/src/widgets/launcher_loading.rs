//! The MPC launcher shows only startup progress and hardware status.
use super::{Align, FontId, Loading, PaintCx, Rect};
use crate::theme::launcher::{BLACK, BRIGHT, DARK, RED};

const BLOCKS: i32 = 25;

fn unit(r: Rect) -> i32 {
    (r.w / 58).min(r.h / 34).max(1)
}

pub(super) fn status_region(r: Rect) -> Rect {
    r.take_top(r.h / 2).1
}

pub(super) fn paint(w: &Loading, cx: &mut PaintCx, r: Rect) {
    cx.canvas.fill_rect(r, BLACK);
    let unit = unit(r);
    let width = (2 * BLOCKS - 1) * unit;
    let left = r.x + (r.w - width) / 2;
    let middle = r.y + r.h / 2;
    if cx.canvas.clip().y < middle {
        // Two opposed sets of nested semicircles. Each outer band flows
        // through the midpoint into the other arc’s innermost band.
        let step = (unit / 5).max(1);
        let x = r.x + r.w / 2;
        let y = middle - 8 * unit;
        for side in [-1, 1] {
            let centre = x + side * 20 * step;
            for band in 0..9 {
                let radius = 5 + 4 * band;
                for row in 0..radius {
                    let edge = |rad: i32| {
                        (((rad * rad - row * row - row).max(0) as f32).sqrt()).round() as i32
                    };
                    let outer = edge(radius);
                    let inner = edge(radius - 2);
                    let row_y = if side == -1 {
                        y - (row + 1) * step
                    } else {
                        y + row * step
                    };
                    for x0 in [centre - outer * step, centre + inner * step] {
                        cx.canvas
                            .fill_rect(Rect::new(x0, row_y, (outer - inner) * step, step), BRIGHT);
                    }
                }
            }
        }
    }
    let value = w.progress.clamp(0., 1.);
    let bar = Rect::new(left, middle + 4 * unit, width, 2 * unit);
    let lit = (value * BLOCKS as f32).round() as i32;
    for i in 0..BLOCKS {
        let x = left + i * 2 * unit;
        cx.canvas.fill_rect(
            Rect::new(x, bar.y, unit, bar.h),
            if i < lit { BRIGHT } else { DARK },
        );
    }
    cx.fonts.set_sample_bitmap(true);
    let head = Rect::new(left, middle, width, 3 * unit);
    let px = (unit as f32 * 1.85).max(14.);
    let (pct, msg) = head.take_right(6 * unit);
    cx.text(FontId::Mono, px, msg, Align::Left, BRIGHT, &w.message);
    let label = if w.failed {
        "ERR".into()
    } else {
        format!("{}%", (100. * value).floor() as u32)
    };
    cx.text(FontId::Mono, px, pct, Align::Right, BRIGHT, &label);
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
    use crate::{Canvas, Fonts, SoftCanvas, Theme, Widget};

    #[test]
    fn red_launcher_repaints_percent_and_reports_failures() {
        let mut w = Loading::new("MPFree", "Pad player");
        w.enable_launcher();
        w.message = "Loading drum kits".into();
        w.detail = "Step 1 of 6   ·   Reading the kits file".into();
        w.hint = "Tap the screen for the console".into();

        let r = Rect::new(0, 0, 1280, 800);
        let mut fb = SoftCanvas::new(r.w, r.h);
        let mut fonts = Fonts::embedded();
        fonts.log_text(true);
        let theme = Theme::dark();
        let mut previous = Vec::new();
        for (value, failed) in [
            (0., false),
            (0.34, false),
            (1., false),
            (0.09, false),
            (0.09, true),
        ] {
            w.progress = value;
            if !previous.is_empty() {
                fb.set_clip(w.changed_parts(r).unwrap()[0]);
            }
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
            assert_eq!(
                lines[1].text,
                if failed {
                    "ERR".to_string()
                } else {
                    format!("{}%", (value * 100.) as u32)
                }
            );
            assert_eq!(lines[2].text, w.detail);
            assert_eq!(lines[3].text, w.hint);
            assert_eq!(lines.len(), 4);
            let rgb = fb.to_rgb();
            assert!(rgb.chunks_exact(3).all(|p| p[1] == 0 && p[2] == 0));
            assert_eq!(fb.pixel(0, 0), BLACK);
            let mut clean = SoftCanvas::new(r.w, r.h);
            w.paint(
                &mut PaintCx {
                    canvas: &mut clean,
                    fonts: &mut fonts,
                    theme: &theme,
                },
                r,
            );
            fonts.take_text();
            assert!(clean.to_rgb() == rgb);
            let graphic = rgb[..400 * 1280 * 3].to_vec();
            assert!(graphic.contains(&255));
            assert!(previous.is_empty() || previous == graphic);
            previous = graphic;
            if value != 0.34 && !failed {
                continue;
            }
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
