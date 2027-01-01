//! Exercise the Sample page through its visible touch targets and the data wheel.
use super::*;
use mpfree_sampler::model::ChannelPick;
use mpfree_sampler_ui::{
    recorder::{Recorder, KEEP, RECORDER},
    sample::{feed_input, PAD},
    send,
    sound_panel::SOUND,
    wave_tab::{Row, Tool, BANKS, OPTIONS, OVERVIEW, QLINKS, RECORD_BUTTON, REGION, TOOLS, WAVE},
    widgets::SettingList,
};
use mpfree_ui::wave::Waveform;

fn picture(p: &mut Player, name: &str) {
    if let Some(dir) = std::env::var_os("MPFREE_ROOMIER_PICTURES") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        p.ui.invalidate();
        std::fs::write(dir.join(format!("{name}.png")), p.screen_picture().unwrap()).unwrap();
    }
}

fn target(p: &Player, widget: &str, id: &str, index: usize) -> mpfree_ui::Target {
    p.ui.targets()
        .into_iter()
        .find(|t| t.widget == widget && t.target.id == id && t.target.index == index)
        .unwrap_or_else(|| panic!("missing {widget} {id} {index} on {}", p.page()))
        .target
}

fn tap(p: &mut Player, widget: &str, id: &str, index: usize) {
    let t = target(p, widget, id, index);
    assert!(t.enabled, "{} is disabled", t.label);
    let (x, y) = t.centre();
    p.touch(1, Touch::Down, x, y);
    p.touch(1, Touch::Up, x, y);
}

fn rows<'a>(p: &'a Player, name: &str) -> &'a SettingList {
    p.ui.get::<SettingList>(name).unwrap()
}

#[test]
fn combined_trim_keeps_stereo_and_drags_start_in_source_frames() {
    let mut p = sample_sampler(Fonts::embedded());
    let kit = p.sample.project(0).unwrap();
    let mut expected = kit.pad(PAD).unwrap().clone();
    let region = &expected.layers[0].region;
    let source = kit.source(region.source).unwrap().clone();
    assert_eq!(source.channels(), 2);
    assert_eq!(region.channels, ChannelPick::Stereo);
    assert_eq!(p.ui.get::<Waveform>(WAVE).unwrap().channel_lanes(), 1);

    // Routing remains an explicit choice. The combined picture alone
    // must never select a mono mix.
    tap(&mut p, OPTIONS, "button", 0);
    for pick in [
        ChannelPick::MonoSum,
        ChannelPick::Left,
        ChannelPick::Right,
        ChannelPick::Stereo,
    ] {
        tap(&mut p, REGION, "more", Row::Channels.index());
        assert_eq!(p.sample.state().unwrap().region.channels, pick);
        assert_eq!(p.ui.get::<Waveform>(WAVE).unwrap().channel_lanes(), 1);
    }
    tap(&mut p, REGION, "less", Row::Snap.index());
    assert_eq!(rows(&p, REGION).rows[Row::Snap.index()].value, "Off");
    tap(&mut p, OPTIONS, "button", 0);
    assert_eq!(p.sample.project(0).unwrap().pad(PAD), Some(&expected));

    // Waveform marker hit boxes come from the painted tabs. Drag START
    // a quarter of the way across the full view with snapping off.
    let (w, h) = p.ui.size();
    p.ui.paint(&mut mpfree_ui::SoftCanvas::new(w, h));
    let (x, y) = target(&p, WAVE, "marker", 0).centre();
    let wave = Waveform::wave_rect(p.ui.rect_of(WAVE).unwrap());
    let dx = wave.w / 4;
    let frame = (source.frames() as f64 * f64::from(dx) / f64::from(wave.w)).round() as u64;
    p.touch(1, Touch::Down, x, y);
    p.touch(1, Touch::Move, wave.x + dx, y);
    p.touch(1, Touch::Up, wave.x + dx, y);
    expected.layers[0].region.start = frame;
    let kit = p.sample.project(0).unwrap();
    assert_eq!(kit.pad(PAD), Some(&expected));
    assert!(kit.source(source.id()).unwrap().same_sound(&source));
    let wave = p.ui.get::<Waveform>(WAVE).unwrap();
    assert_eq!(wave.frames(), source.frames());
    assert_eq!(wave.markers()[0].frame, frame);
}

#[test]
fn trim_sound_tabs_and_tune_work_by_touch_and_wheel_after_a_pad_hit() {
    let mut p = sample_sampler(Fonts::embedded());
    let mut app = sample_app();
    app.open_tab(View::Sample);
    let cents = |p: &Player| p.sample.project(0).unwrap().pad(PAD).unwrap().tune_cents;
    let before = cents(&p);
    let wave = p.ui.rect_of(WAVE).unwrap();
    let rail = p.ui.rect_of(SOUND).unwrap();
    assert!(rail.x >= wave.right());
    assert!(QLINKS.iter().all(|id| p.ui.rect_of(id).is_none()));
    for (k, name) in ["Trim", "Pitch", "Amp", "Filter", "Movement", "Grain"]
        .into_iter()
        .enumerate()
    {
        if k != 0 {
            tap(&mut p, BANKS, "bank", k);
        }
        assert_eq!(rows(&p, SOUND).rows[0].value, name);
        assert_eq!(p.qlink_indicator(), (k < 4).then_some(k as u8));
        // Each bank keeps the four touch controls beside the physical
        // knobs in hardware order, with no duplicate strip under the wave.
        let mut lower = rail.y;
        for index in 1..=4 {
            let r = rows(&p, SOUND).control_rect(rail, index).unwrap();
            assert_eq!(rail.intersect(r), r, "{name} row {index} outside rail");
            assert!(!r.is_empty() && r.y >= lower, "{name} row {index}: {r:?}");
            lower = r.bottom();
        }
        picture(&mut p, &name.to_lowercase());
    }
    tap(&mut p, BANKS, "bank", 1);
    let (x, y) = target(&p, SOUND, "knob", 1).centre();
    p.touch(1, Touch::Down, x, y);
    picture(&mut p, "tune-held");
    p.touch(1, Touch::Up, x, y);
    for a in p.take_actions() {
        match a {
            FromUi::SampleEditing(edit) => app.set_sample_editing(edit),
            FromUi::Held(on) => app.set_held(on),
            _ => {}
        }
    }
    assert!(!p.ui.holding());
    assert_eq!(cents(&p), before);
    p.apply(ToUi::PadDown {
        pad: PAD,
        velocity: 100,
    });
    p.apply(ToUi::PadUp(PAD));
    apply_effects(&mut p, app.wheel(2));
    assert!(cents(&p) > before);
    apply_effects(&mut p, app.wheel_push());
    assert!(!rows(&p, SOUND).editing);
    picture(&mut p, "tune");
    apply_effects(&mut p, app.wheel(-1));
    assert_eq!(rows(&p, SOUND).selected, 0);
    apply_effects(&mut p, app.wheel(1));
    apply_effects(&mut p, app.wheel_push());
    apply_effects(&mut p, app.wheel(-2));
    assert_eq!(cents(&p), before);
}

#[test]
fn trim_options_and_back_keep_the_wheel_on_visible_rows() {
    let mut p = sample_sampler(Fonts::embedded());
    let mut app = sample_app();
    app.open_tab(View::Sample);
    let reverse = p.sample.state().unwrap().region.reverse;
    let wave = p.ui.rect_of(WAVE).unwrap();
    assert!(p.ui.rect_of(REGION).is_none());
    tap(&mut p, OPTIONS, "button", 0);
    assert!(p.ui.rect_of(WAVE).is_none());
    let r = p.ui.rect_of(REGION).unwrap();
    for control in [Row::Gain, Row::Normalize, Row::Reverse, Row::Channels] {
        assert!(rows(&p, REGION).control_rect(r, control.index()).is_some());
    }
    apply_effects(&mut p, app.wheel(100));
    apply_effects(&mut p, app.wheel(-5));
    let list = rows(&p, REGION);
    assert!(list.outlined);
    assert_eq!(list.selected, Row::Channels.index());
    assert!(list.control_rect(r, list.selected).is_some());
    apply_effects(&mut p, app.wheel(1));
    let sound = rows(&p, SOUND);
    assert!(sound.outlined && sound.selected == 0);
    picture(&mut p, "options");
    tap(&mut p, REGION, "switch", Row::Reverse.index());
    tap(&mut p, OPTIONS, "button", 0);
    assert_eq!(p.ui.rect_of(WAVE), Some(wave));
    assert!(p.ui.rect_of(REGION).is_none());
    // Turn from the last visible field, so this reaches Sound's first
    // row without crossing the boundary into Main.
    apply_effects(&mut p, app.wheel(100));
    apply_effects(&mut p, app.wheel(-100));
    assert!(rows(&p, SOUND).outlined);
    assert_eq!(rows(&p, SOUND).selected, 0);
    assert_ne!(p.sample.state().unwrap().region.reverse, reverse);
}

#[test]
fn picking_another_tool_releases_a_wheel_edit_on_the_previous_tool() {
    let mut p = sample_sampler(Fonts::embedded());
    let mut app = sample_app();
    app.open_tab(View::Sample);
    tap(&mut p, OPTIONS, "button", 0);
    apply_effects(&mut p, app.wheel(-100));
    apply_effects(&mut p, app.wheel(Row::Gain.index() as i32));
    apply_effects(&mut p, app.wheel_push());
    assert_eq!(rows(&p, REGION).selected, Row::Gain.index());
    assert!(rows(&p, REGION).editing);
    p.take_actions();
    tap(&mut p, TOOLS, "tool", Tool::Slice.index());
    assert_eq!(p.sample.tool(), Tool::Slice);
    assert!(!rows(&p, REGION).editing);
    let actions = p.take_actions();
    assert!(actions.contains(&FromUi::SampleEditing(false)));
    for a in actions {
        if let FromUi::SampleEditing(edit) = a {
            app.set_sample_editing(edit);
        }
    }
    apply_effects(&mut p, app.wheel(1));
    assert_eq!(rows(&p, REGION).selected, 1);
}

#[test]
fn closing_options_while_holding_gain_releases_the_wheel_and_readout() {
    use mpfree_sampler_ui::{wave_tab::BAR, widgets::PadBar};
    let mut p = sample_sampler(Fonts::embedded());
    tap(&mut p, OPTIONS, "button", 0);
    let (x, y) = target(&p, REGION, "knob", Row::Gain.index()).centre();
    p.touch(2, Touch::Down, x, y);
    assert_eq!(p.ui.held_finger(), Some(2));
    assert!(p.ui.get::<PadBar>(BAR).unwrap().held_readout.is_some());
    assert!(p.take_actions().contains(&FromUi::Held(true)));
    tap(&mut p, OPTIONS, "button", 0);
    assert!(!p.ui.holding());
    assert!(p.ui.get::<PadBar>(BAR).unwrap().held_readout.is_none());
    assert!(p.take_actions().contains(&FromUi::Held(false)));
    let before = p.sample.state().unwrap().region.clone();
    p.touch(2, Touch::Move, x, y - 60);
    p.touch(2, Touch::Up, x, y - 60);
    assert_eq!(p.sample.state().unwrap().region, before);
}

#[test]
fn trim_recorder_expands_and_keeps_stop_in_reach_while_recording() {
    let mut p = sample_sampler(Fonts::embedded());
    let wave = p.ui.rect_of(WAVE).unwrap();
    assert!(p.ui.rect_of(OVERVIEW).is_none());
    assert!(p.ui.rect_of(RECORDER).is_none());
    tap(&mut p, RECORD_BUTTON, "button", 0);
    assert!(p.ui.rect_of(KEEP).is_some());
    assert!(p.ui.rect_of(WAVE).unwrap().h < wave.h);
    picture(&mut p, "recorder");
    tap(&mut p, RECORD_BUTTON, "button", 0);
    assert_eq!(p.ui.rect_of(WAVE), Some(wave));
    assert!(p.ui.rect_of(RECORDER).is_none());

    let mut settings = p.settings.clone();
    settings.line_input = true;
    p.apply(ToUi::Settings(settings));
    let mut feed = p
        .take_actions()
        .into_iter()
        .find_map(|a| match a {
            FromUi::SampleInput(Some(feed)) => Some(feed),
            _ => None,
        })
        .unwrap();
    feed_input(&mut feed.0, 1.0, 0.4, true);
    p.tick(0.033);
    tap(&mut p, RECORD_BUTTON, "button", 0);
    tap(&mut p, RECORDER, "rec", 0);
    let mut arm = crate::rec_arm::RecArm::default();
    let now = tests::rec_now_in(mpfree_transport::State::Stopped);
    p.tick(0.033);
    tests::rec_desk(&mut p, &mut arm, &now);
    feed_input(&mut feed.0, 1.5, 0.4, true);
    p.tick(0.033);
    tests::rec_desk(&mut p, &mut arm, &now);
    assert!(p.ui.get::<Recorder>(RECORDER).unwrap().view.recording);
    assert_eq!(p.ui.get::<Waveform>(WAVE).unwrap().channel_lanes(), 1);
    assert!(p.ui.rect_of(SOUND).is_none());
    assert!(QLINKS.iter().all(|id| p.ui.rect_of(id).is_some()));
    assert!(!target(&p, OPTIONS, "button", 0).enabled);
    assert!(!target(&p, RECORD_BUTTON, "button", 0).enabled);
    assert_eq!(target(&p, RECORDER, "rec", 0).label, "Stop");
    picture(&mut p, "recording");
    tap(&mut p, RECORDER, "rec", 0);
    p.tick(0.033);
    tests::rec_desk(&mut p, &mut arm, &now);
    p.tick(0.033);
    tests::rec_desk(&mut p, &mut arm, &now);
    assert!(!p.ui.get::<Recorder>(RECORDER).unwrap().view.recording);
    assert!(p.ui.rect_of(SOUND).is_some());
    let take = p.sample.project(0).unwrap().take(0).unwrap();
    let region = &take.layers[0].region;
    assert_eq!(region.channels, ChannelPick::Stereo);
    let source = p.sample.project(0).unwrap().source(region.source).unwrap();
    assert_eq!(source.channels(), 2);
    // The test input has different left and right levels.
    let data = source.data();
    assert!((0..data.len())
        .step_by(2)
        .any(|i| data.get(i) != data.get(i + 1)));
}

#[test]
fn the_wave_tools_and_pad_destinations_are_reachable_after_returning() {
    let mut p = sample_sampler(Fonts::embedded());
    tap(&mut p, OPTIONS, "button", 0);
    for tool in [Tool::Slice, Tool::Warp, Tool::Grain, Tool::Trim] {
        tap(&mut p, TOOLS, "tool", tool.index());
        assert_eq!(p.sample.tool(), tool);
        picture(&mut p, &format!("tool-{}", tool.label().to_lowercase()));
    }
    p.apply(ToUi::Show(View::Play));
    p.apply(ToUi::Show(View::Sample));
    assert_eq!(p.page(), sample_page::PAGE);
    tap(&mut p, OPTIONS, "button", 0);
    for k in [send::SEND_TO_PAD, send::CHOP_TO_PADS, send::TO_KEYS] {
        assert!(target(&p, send::SEND, "button", k).enabled);
    }
    tap(&mut p, send::SEND, "button", send::SEND_TO_PAD);
    assert_eq!(
        target(&p, send::SEND, "button", send::SEND_TO_PAD).label,
        send::SENDING
    );
    tap(&mut p, send::SEND, "button", send::SEND_TO_PAD);
    tap(&mut p, send::SEND, "button", send::TO_KEYS);
    settle_views(&mut p);
    p.tick(0.0);
    assert!(p
        .sample
        .project(0)
        .unwrap()
        .pad(PAD)
        .unwrap()
        .keys
        .is_some());
}
