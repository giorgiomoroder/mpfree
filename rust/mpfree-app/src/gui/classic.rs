//! Sample's Main strip. A live scene, a launched clip and a
//! transport loop are separate things in MPFree.
use super::*;
use mpfree_sampler_ui::classic::{Classic, CLASSIC};
use mpfree_transport::{Meter, PPQ};

fn on(value: bool) -> String {
    if value { "ON" } else { "OFF" }.into()
}

fn span(ticks: f64, meter: Meter) -> String {
    let mut label = time_view::length_label(ticks, meter);
    // A non-bar length keeps its unit (e.g. 7/16).
    if let Some((number, "bars" | "bar")) = label.split_once(' ') {
        label.truncate(number.len());
    }
    label
}

impl Player {
    pub(super) fn classic_focus(&self) -> Option<usize> {
        self.ui.get::<Classic>(CLASSIC)?.focus
    }
    pub(super) fn clear_classic(&mut self) {
        if self.classic_focus().is_some() {
            self.classic_pick(None, false);
        }
    }
    fn classic_pick(&mut self, field: Option<usize>, editing: bool) {
        self.sample.set_editing(&mut self.ui, false);
        if let Some(h) = self.ui.get_mut::<Classic>(CLASSIC) {
            h.focus = field;
            h.editing = editing;
        }
        self.outbox.push(FromUi::SampleEditing(editing));
    }
    pub(super) fn classic_rows(&mut self, k: crate::app::RowKey) -> bool {
        use crate::app::RowKey;
        use mpfree_sampler_ui::classic::FIELDS;
        let Some(i) = self.classic_focus() else {
            return false;
        };
        match k {
            RowKey::Pick(d) => {
                // Read across each row. Now spans two rows and Tsig sits beside Bars.
                const ORDER: [usize; FIELDS] = [0, 1, 2, 3, 4, 6, 7, 5, 8, 9, 10, 11];
                let at = ORDER.iter().position(|&field| field == i).unwrap_or(0);
                let next = at.saturating_add_signed(d as isize);
                if next >= FIELDS {
                    self.clear_classic();
                    if let Some(ev) = self.sample.pick_row(&mut self.ui, i32::MIN) {
                        self.on_event(ev);
                    }
                } else {
                    self.classic_pick(Some(ORDER[next]), false);
                }
            }
            RowKey::Editing(on) => self.classic_activate(i, on),
            RowKey::Step(d) | RowKey::Arrow { delta: d, .. } => self.classic_step(i, d),
        }
        true
    }
    pub(super) fn classic_last(&mut self) {
        self.classic_pick(Some(mpfree_sampler_ui::classic::FIELDS - 1), false);
    }
    fn classic_activate(&mut self, i: usize, edit: bool) {
        if !edit {
            self.classic_pick(Some(i), false);
            return;
        }
        match i {
            1 | 5 | 9 => {
                self.classic_pick(Some(i), false);
                self.classic_step(i, 1);
            }
            _ => self.classic_pick(Some(i), true),
        }
    }
    pub(super) fn classic_event(&mut self, ev: &UiEvent) -> bool {
        use crate::app::RowKey;
        use mpfree_sampler_ui::wave_tab::FOOTER;
        if self.ui.page() != sample_page::PAGE {
            return false;
        }
        if ev.widget == CLASSIC {
            if let EventKind::Select(i) = ev.kind {
                let open = self
                    .ui
                    .get::<Classic>(CLASSIC)
                    .is_some_and(|h| h.focus == Some(i) && h.editing);
                self.classic_activate(i, !open);
            }
            return true;
        }
        if ev.widget != FOOTER {
            return false;
        }
        if let EventKind::Tab(key) = ev.kind {
            match key {
                0 | 1 => {
                    self.sample.set_editing(&mut self.ui, false);
                    self.outbox.push(FromUi::SampleEditing(false));
                    self.rows(RowKey::Pick(if key == 0 { -1 } else { 1 }));
                }
                2 | 4 => self.rows(RowKey::Step(if key == 2 { -1 } else { 1 })),
                3 => {
                    let editing = self
                        .ui
                        .get::<Classic>(CLASSIC)
                        .filter(|h| h.focus.is_some())
                        .map_or(self.sample.editing(), |h| h.editing);
                    self.outbox.push(FromUi::SampleEditing(!editing));
                    self.rows(RowKey::Editing(!editing));
                }
                5 => self.step_qlink_bank(false),
                _ => {}
            }
        }
        true
    }
    fn classic_step(&mut self, i: usize, d: i32) {
        use mpfree_transport::Command;
        use TimeAction::Transport;
        if d == 0 {
            return;
        }
        let st = &self.time;
        let tr = &st.transport;
        let bar = tr.meter.bar_ticks().max(1);
        let track = st.selected().filter(|&t| t < st.tracks.len());
        let action = match i {
            0 => {
                let n = st.tracks.iter().map(|t| t.slots.len()).max().unwrap_or(0);
                let slots: Vec<_> = (0..n)
                    .filter(|&s| {
                        st.tracks
                            .iter()
                            .any(|t| t.slots.get(s).is_some_and(Option::is_some))
                    })
                    .collect();
                if slots.is_empty() {
                    self.tell("No scenes with clips. Add a clip in Arrange.");
                    return;
                }
                let current = st.scene_cued.or(st.scene_playing);
                let at = current
                    .and_then(|s| slots.iter().position(|&x| x == s))
                    .map_or(0, |a| {
                        a.saturating_add_signed(d as isize).min(slots.len() - 1)
                    });
                if current == Some(slots[at]) {
                    return;
                }
                TimeAction::LaunchScene(slots[at])
            }
            1 => {
                if let Some(b) = &mut self.browser {
                    if let Some(index) = mpfree_browser_ui::state::SOURCES
                        .iter()
                        .position(|source| source.label() == "Projects")
                    {
                        b.go_source(index);
                    }
                    self.outbox.push(FromUi::PadsBrowse);
                } else {
                    self.tell("Browser unavailable");
                }
                return;
            }
            2 => Transport(Command::Locate(
                tr.position
                    .saturating_add(i64::from(d) * tr.meter.beat_ticks())
                    .max(0),
            )),
            3 => Transport(Command::SetTempo(
                (tr.bpm + f64::from(d) * if self.status.shift { 0.1 } else { 1.0 })
                    .clamp(20., 300.),
            )),
            4 => {
                let Some(t) = track else {
                    self.tell("Select a track first");
                    return;
                };
                let grids = time_view::QUANTISE_GRIDS;
                let at = grids
                    .iter()
                    .position(|&g| Some(g) == st.tracks[t].record_quantise)
                    .map_or(0, |n| n + 1);
                let next = at.saturating_add_signed(d as isize).min(grids.len());
                TimeAction::RecordQuantise {
                    track: t,
                    grid: next.checked_sub(1).map(|k| grids[k]),
                }
            }
            5 => {
                self.tell("Time signature follows the project");
                return;
            }
            6 if !st.tracks.is_empty() => TimeAction::Pick(track.map_or(0, |t| {
                t.saturating_add_signed(d as isize).min(st.tracks.len() - 1)
            })),
            7 => {
                let Some(t) = track else {
                    self.tell("Select a track first");
                    return;
                };
                self.outbox.push(FromUi::TrackMute {
                    track: t,
                    mute: d < 0,
                });
                return;
            }
            8 | 10 => {
                if tr.follows_position {
                    self.tell("Loop is unavailable while following external position");
                    return;
                }
                let start = tr.position.div_euclid(bar) * bar;
                let (a, b) = tr.playing_loop().unwrap_or_else(|| {
                    let len = track
                        .and_then(|t| st.launch(t).and_then(|l| st.clip(t, l.slot)))
                        .map_or(bar, |c| c.song_len() as i64);
                    (start, start.saturating_add(len))
                });
                let range = if i == 8 {
                    let bars = ((b - a) as f64 / bar as f64).round() as i64;
                    Some((
                        a,
                        a.saturating_add((bars + i64::from(d)).clamp(1, 999) * bar),
                    ))
                } else {
                    (d > 0).then_some((a, b))
                };
                Transport(Command::SetLoop(range))
            }
            9 => {
                if let Some(tab) = View::Pads.tab_index(self.settings.debug_mode) {
                    self.outbox.push(FromUi::Tab(tab));
                }
                return;
            }
            11 => Transport(Command::SetCountIn(if d > 0 {
                tr.count_in.max(1)
            } else {
                0
            })),
            _ => return,
        };
        self.outbox.push(FromUi::Time(action));
    }

    pub(super) fn refresh_classic(&mut self) {
        if self.ui.page() != sample_page::PAGE {
            return;
        }
        let st = &self.time;
        let tr = &st.transport;
        let pos = tr.meter.position(tr.position);
        // Display 96 parts per quarter, keeping the engine's native precision.
        let tick = u32::from(pos.tick) * 96 / PPQ;
        let selected = st
            .selected()
            .and_then(|t| st.tracks.get(t).map(|row| (t, row)));
        let (track, timing, destination) = if let Some((t, row)) = selected {
            // A route may replace the internal sound. If the I/O editor is
            // busy, keep the previous snapshot and retry on the next frame.
            let gear = if let Some(io) = &self.io_model {
                let Ok(m) = io.try_lock() else { return };
                m.setup
                    .tracks
                    .get(t)
                    .and_then(Option::as_ref)
                    .map(|out| out.label())
            } else {
                None
            };
            let track = format!("{:02} {}", t + 1, row.name);
            let timing = row
                .record_quantise
                .map_or_else(|| "OFF".into(), time_view::grid_name);
            let destination = if row.audio {
                if row.sound.is_empty() {
                    "Audio".into()
                } else {
                    row.sound.clone()
                }
            } else if let Some(port) = gear {
                port
            } else if let Some((held, from)) = played(&self.track_sounds, &self.track_sends, t) {
                played_name(held, from)
            } else if let Some(k) = self.track_kits.kit_of(t) {
                let name = self.pads_kit_name(k);
                if name.starts_with("Kit ") {
                    name
                } else {
                    format!("Kit {name}")
                }
            } else {
                "Synth".into()
            };
            (track, timing, destination)
        } else {
            ("—".into(), "—".into(), "—".into())
        };
        let bars = if let Some((a, b)) = tr.playing_loop() {
            span((b - a) as f64, tr.meter)
        } else if let Some(clip) =
            selected.and_then(|(t, _)| st.launch(t).and_then(|l| st.clip(t, l.slot)))
        {
            format!("Clip {}", span(clip.song_len(), tr.meter))
        } else {
            "—".into()
        };
        // scene_focus is an editor cursor. Never present it as playback.
        let sequence = st.scene_playing.map_or_else(
            || "—".into(),
            |s| format!("{:02} {}", s + 1, time_view::row_name(st, s)),
        );
        let project = self
            .browser
            .as_ref()
            .and_then(|b| b.project())
            .map_or("Untitled", |loc| loc.name());
        let (focus, editing) = self
            .ui
            .get::<Classic>(CLASSIC)
            .map(|h| (h.focus, h.editing))
            .unwrap_or_default();
        let next = Classic {
            focus,
            editing,
            on: selected.map_or_else(|| "—".into(), |(_, row)| on(!row.mute)),
            project: project.into(),
            sequence,
            now: format!("{:03}.{:02}.{:02}", pos.bar, pos.beat, tick),
            tempo: format!("{:.1}", tr.bpm),
            timing,
            signature: format!("{}/{}", tr.meter.beats, tr.meter.unit),
            track,
            destination,
            bars,
            loop_state: on(tr.playing_loop().is_some()),
            count: on(tr.count_in != 0),
        };
        // get_mut marks a widget dirty even when nothing changes.
        if self.ui.get::<Classic>(CLASSIC) != Some(&next) {
            if let Some(header) = self.ui.get_mut::<Classic>(CLASSIC) {
                *header = next;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(p: &mut Player) -> &Classic {
        p.refresh_classic();
        p.ui.get::<Classic>(CLASSIC).unwrap()
    }

    #[test]
    fn classic_panel_touch_wheel_and_soft_keys_share_the_cursor() {
        use crate::app::RowKey;
        use mpfree_sampler_ui::wave_tab::{BANKS, FOOTER};
        let mut p = sample_sampler(Fonts::embedded());
        p.time = mpfree_time_ui::sample::playing().unwrap().state();
        p.refresh_classic();
        let tap = |p: &mut Player, w: &str, k: usize| {
            let (x, y) =
                p.ui.targets()
                    .into_iter()
                    .find(|t| t.widget == w && t.target.index == k)
                    .unwrap()
                    .target
                    .centre();
            p.touch(1, Touch::Down, x, y);
            p.touch(1, Touch::Up, x, y);
        };
        tap(&mut p, CLASSIC, 3);
        assert!(header(&mut p).editing);
        let bpm = p.time.transport.bpm;
        tap(&mut p, FOOTER, 4);
        assert!(p
            .take_actions()
            .contains(&FromUi::Time(TimeAction::Transport(
                mpfree_transport::Command::SetTempo(bpm + 1.0)
            ))));
        tap(&mut p, FOOTER, 1);
        assert_eq!(p.classic_focus(), Some(4));
        assert!(!header(&mut p).editing);
        p.rows(RowKey::Pick(1));
        assert_eq!(p.classic_focus(), Some(6));
        p.time.track_pick = Some(0);
        p.rows(RowKey::Step(1));
        assert!(p
            .take_actions()
            .contains(&FromUi::Time(TimeAction::Pick(1))));
        p.rows(RowKey::Pick(2));
        assert_eq!(p.classic_focus(), Some(5));
        p.rows(RowKey::Pick(1));
        assert_eq!(p.classic_focus(), Some(8));
        tap(&mut p, CLASSIC, 0);
        p.rows(RowKey::Step(1));
        assert!(p
            .take_actions()
            .iter()
            .any(|a| matches!(a, FromUi::Time(TimeAction::LaunchScene(_)))));
        tap(&mut p, BANKS, 1);
        assert_eq!(p.classic_focus(), None);
        assert_eq!(p.sample.trim_page(), Some(1));
        assert!(!p.sample.editing());
        p.rows(RowKey::Pick(100));
        p.rows(RowKey::Pick(i32::MIN));
        p.rows(RowKey::Pick(-1));
        assert_eq!(p.classic_focus(), Some(11));
        p.rows(RowKey::Pick(1));
        assert_eq!(p.classic_focus(), None);
    }

    #[test]
    fn classic_live_scene_track_and_transport() {
        let mut p = sample_sampler(Fonts::embedded());
        let mut st = mpfree_time_ui::sample::playing().unwrap().state();
        st.armed = Some(1);
        st.track_pick = Some(0);
        st.tracks[0].record_quantise = Some(PPQ / 4);
        st.scene_playing = Some(0);
        st.scenes = vec!["Verse A".into()];
        let bar = st.transport.meter.bar_ticks();
        st.transport.bpm = 94.0;
        st.transport.count_in = 1;
        st.transport.loop_range = Some((bar, 9 * bar));
        st.transport.position = bar * 2 + i64::from(PPQ) / 2;
        p.apply(ToUi::Time(Box::new(st)));
        let h = header(&mut p);
        assert_eq!(h.track, "01 Drums");
        assert_eq!(h.destination, "Kit Breaks");
        assert_eq!(h.sequence, "01 Verse A");
        assert_eq!(h.timing, "1/16");
        assert_eq!(h.now, "003.01.48");
        assert_eq!(h.tempo, "94.0");
        assert_eq!(h.signature, "4/4");
        assert_eq!(h.bars, "8");
        assert_eq!(h.loop_state, "ON");
        assert_eq!(h.count, "ON");
        if let Some(dir) = std::env::var_os("MPFREE_ROOMIER_PICTURES") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).unwrap();
            p.ui.invalidate();
            std::fs::write(dir.join("classic-trim.png"), p.screen_picture().unwrap()).unwrap();
            p.apply(ToUi::QLinkBank);
            assert_eq!(p.sample.trim_bank(), Some(1));
            p.ui.invalidate();
            std::fs::write(dir.join("classic.png"), p.screen_picture().unwrap()).unwrap();
        }
        p.time.scene_playing = None;
        let mut tr = p.time.transport;
        tr.follows_position = true;
        tr.count_in = 0;
        p.apply(ToUi::Transport(tr));
        let h = header(&mut p);
        assert_eq!(h.sequence, "—");
        assert_eq!(h.bars, "Clip 2");
        assert_eq!(h.loop_state, "OFF");
        assert_eq!(h.count, "OFF");
    }

    #[test]
    fn classic_destination_updates_without_waiting_for_midi() {
        let mut p = sample_sampler(Fonts::embedded());
        p.time = mpfree_time_ui::sample::playing().unwrap().state();
        p.time.track_pick = Some(0);
        p.time.launches.clear();
        p.time.transport.loop_range = None;
        let mut rig = mpfree_midi_ui::sample::rig();
        let gear = mpfree_midi::setup::TrackOut::new("Keys", 6);
        let label = gear.label();
        rig.setup.tracks[0] = Some(gear);
        let io = Arc::new(std::sync::Mutex::new(rig));
        p.io_model = Some(io.clone());
        assert_eq!(header(&mut p).bars, "—");
        assert_eq!(header(&mut p).destination, label);
        let mut editing = io.lock().unwrap();
        editing.setup.tracks[0] = None;
        assert_eq!(header(&mut p).destination, label);
        drop(editing);
        assert_eq!(header(&mut p).destination, "Kit Breaks");
    }
}
