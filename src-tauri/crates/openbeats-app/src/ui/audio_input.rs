//! Audio recording: capture from the input device onto a new Playlist track
//! while the song plays, with optional monitoring.

use super::app::Studio;
use gpui::Context;
use openbeats_app::media::{self, TICKS_PER_STEP};
use openbeats_audio::io::InputCapture;

impl Studio {
    pub(crate) fn input(&mut self) -> Result<&InputCapture, String> {
        if self.input.is_none() {
            let device = self.settings.audio_input.clone();
            let input = match InputCapture::start(device.as_deref()) {
                Ok(i) => i,
                Err(_) if device.is_some() => InputCapture::start(None)?,
                Err(e) => return Err(e),
            };
            self.input = Some(input);
        }
        Ok(self.input.as_ref().expect("opened above"))
    }

    pub fn toggle_monitor(&mut self, cx: &mut Context<Self>) {
        let on = !self.monitor;
        match self.input() {
            Ok(input) => {
                input.set_monitor(on, 0.7);
                self.monitor = on;
            }
            Err(e) => self.status = e.into(),
        }
        cx.notify();
    }

    /// Starts a take at the playhead (starting the song if stopped), or
    /// finishes the one running.
    pub fn toggle_audio_record(&mut self, cx: &mut Context<Self>) {
        if self.audio_take.is_some() {
            self.finish_audio_take(cx);
            return;
        }
        if let Err(e) = self.input().map(|i| i.start_recording()) {
            self.status = e.into();
            cx.notify();
            return;
        }
        self.audio_take = Some(self.step);
        if !self.playing {
            self.song_mode = true;
            self.playing = true;
            self.push_playback();
            self.poll_transport(cx);
        }
        self.status = self.tr("Recording audio…");
        cx.notify();
    }

    /// Stops the take and places it on a new track where it began.
    pub fn finish_audio_take(&mut self, cx: &mut Context<Self>) {
        let Some(start) = self.audio_take.take() else {
            return;
        };
        let Some(input) = &self.input else { return };
        let (samples, rate, channels) = input.stop_recording();
        let n = self.project.audio_clips.len() + 1;
        let name = format!("{} {n}", self.tr("Take"));
        cx.spawn(async move |this, cx| {
            let imported = cx
                .background_executor()
                .spawn(async move { media::import_take(&samples, rate, channels, &name) })
                .await;
            this.update(cx, |s, cx| {
                match imported {
                    Ok(m) => {
                        let track = s.project.tracks.len();
                        s.edit(None, cx, |p| {
                            p.add_audio_clip(&m, track, start as f64 * TICKS_PER_STEP);
                        });
                        s.status = s.tr("Take added to the Playlist");
                    }
                    Err(e) => s.status = e.into(),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Input peak (0..1) for the meter, while the input is open.
    pub fn input_level(&self) -> Option<f32> {
        self.input.as_ref().map(|i| {
            let (l, r) = i.levels();
            l.max(r)
        })
    }
}
