//! The MPC launcher shows only startup progress and hardware status.
use super::{Align, FontId, Loading, PaintCx, Rect};
use crate::theme::launcher::{BLACK, BRIGHT, DARK, RED};

pub(super) fn status_region(r: Rect) -> Rect {
    r.take_top(r.h * 5 / 8).1
}

pub(super) fn paint(w: &Loading, cx: &mut PaintCx, r: Rect) {
    cx.canvas.fill_rect(r, BLACK);
    cx.fonts.set_sample_bitmap(true);
    let scale = (r.w as f32 / 1280.).min(r.h as f32 / 800.);
    let frame = r.inset_xy(r.w / 16, 0);
    let line =
        |y: i32, height: i32| Rect::new(frame.x, r.y + r.h * y / 800, frame.w, r.h * height / 800);
    if cx.canvas.clip().y < status_region(r).y {
        let px = 40. * scale;
        let title = format!(" {} ", w.title);
        let n = ((frame.w - cx.measure(FontId::Mono, px, &title))
            / (2 * cx.measure(FontId::Mono, px, "=").max(1)))
        .max(0);
        let flank = "=".repeat(n as usize);
        let heading = format!("{flank}{title}{flank}");
        cx.text(
            FontId::Mono,
            px,
            line(64, 64),
            Align::Center,
            BRIGHT,
            &heading,
        );
        cx.text(
            FontId::Mono,
            64. * scale,
            line(222, 84),
            Align::Center,
            BRIGHT,
            "MPC ONE",
        );
        cx.text(
            FontId::Mono,
            44. * scale,
            line(306, 72),
            Align::Center,
            RED,
            &format!("Version {}", w.subtitle),
        );
        let rule = line(472, 5);
        for dy in [0, r.h / 60] {
            cx.canvas.fill_rect(
                Rect::new(rule.x, rule.y + dy, rule.w, rule.h.max(1)),
                DARK.mix(BRIGHT, 0.78),
            );
        }
    }
    let value = w.progress.clamp(0., 1.);
    let px = 40. * scale;
    let (pct, msg) = line(516, 70).take_right(5 * cx.measure(FontId::Mono, px, "0"));
    cx.text(FontId::Mono, px, msg, Align::Left, BRIGHT, &w.message);
    let label = if w.failed {
        "ERR".into()
    } else {
        format!("{}%", (100. * value).floor() as u32)
    };
    cx.text(FontId::Mono, px, pct, Align::Right, BRIGHT, &label);
    cx.text(
        FontId::Mono,
        28. * scale,
        line(591, 52),
        Align::Left,
        if w.failed { BRIGHT } else { RED },
        &w.detail,
    );
    // A fixed-width row of cells replaces the console prompt.
    let bar = line(684, 48);
    let blocks = 32;
    let lit = (value * blocks as f32).round() as i32;
    let gap = (bar.w / 160).max(1);
    for i in 0..blocks {
        let x = |n| bar.x + n * (bar.w + gap) / blocks;
        cx.canvas.fill_rect(
            Rect::new(x(i), bar.y, x(i + 1) - gap - x(i), bar.h),
            if i < lit { BRIGHT } else { DARK },
        );
    }
    cx.fonts.set_sample_bitmap(false);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Canvas, Fonts, SoftCanvas, Theme, Widget};

    #[test]
    fn red_launcher_repaints_percent_and_reports_failures() {
        let mut w = Loading::new("MPFree", "0.1.0");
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
            if previous.is_empty() {
                assert!(lines[0].text.contains("= MPFree ="));
                assert_eq!(lines[1].text, "MPC ONE");
                assert_eq!(lines[2].text, "Version 0.1.0");
            }
            assert!(lines.iter().all(|line| line.text != w.hint));
            let lines = &lines[lines.len() - 3..];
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
            assert_eq!(fb.pixel(90, 700), if value > 0. { BRIGHT } else { DARK });
            assert_eq!(fb.pixel(1190, 700), if value == 1. { BRIGHT } else { DARK });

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
            let header = rgb[..500 * 1280 * 3].to_vec();
            assert!(header.contains(&255));
            assert!(previous.is_empty() || previous == header);
            previous = header;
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
