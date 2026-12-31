use super::*;

impl Editor {
    pub(super) fn install(
        &mut self,
        source: &str,
        ass: bool,
        name: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let (doc, mut rows) = if ass {
            let (doc, rows) = Ass::parse(source)?;
            (Some(doc), rows)
        } else {
            (None, web::parse(std::path::Path::new(&name), source)?)
        };
        let original = rows.iter().map(|r| (r.0, r.1)).collect();
        project::shift(&mut rows, 0, self.tc)?;
        self.nav.search.delivery = None;
        self.nav.search.filtered = None;
        self.raw_times = original;
        self.loaded = true;
        self.video.invalidate();
        self.stop();
        self.timeline.selection = None;
        self.timeline.cursor = None;
        self.timeline.offset = None;
        self.prefs.document(None);
        self.ass = doc;
        let empty = rows.iter().filter(|row| row.2.is_empty()).count();
        self.message = if empty > 0 {
            format!("{} ({empty}).", tr("status.empty"))
        } else {
            String::new()
        };
        self.rows = rows;
        self.name = name;
        self.selection = Default::default();
        self.index = 0;
        self.tm = Default::default();
        self.actor_slots.take();
        self.history.clear();
        self.redo.clear();
        self.dirty = false;
        self.snap();
        w.focus(&self.list_focus, cx);
        if !self.rows.is_empty() {
            self.scroll.scroll_to_item(0, ScrollStrategy::Center);
        }
        self.load(w, cx);
        Ok(())
    }

    pub(super) fn extract(&mut self, index: usize, w: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.media.clone() else {
            return;
        };
        let Some(track) = self.streams.subtitles.get(index).cloned() else {
            return;
        };
        let Some(ext) = track.extension() else { return };
        let name = format!(
            "{}.s{}.{}",
            path.file_stem().unwrap_or_default().to_string_lossy(),
            index + 1,
            ext
        );
        let draft = self.draft(cx);
        self.dialog = true;
        self.message = "reading_subtitles".into();
        cx.notify();
        cx.spawn_in(w, async move |weak, cx| {
            let result = {
                Some(
                    cx.background_executor()
                        .spawn(async move { media::extract(&path, index, &track) })
                        .await,
                )
            };
            let _ = cx.update(|w, cx| {
                weak.update(cx, |this, cx| {
                    this.dialog = false;
                    this.message.clear();
                    if let Some(result) = result {
                        if this.draft(cx) != draft {
                            this.message = "the_text_changed_while_the_file_was_being".into();
                        } else {
                            match result.and_then(|s| this.install(&s, ext == "ass", name, w, cx)) {
                                Ok(()) => {
                                    this.dirty = true;
                                    this.message =
                                        "subtitles_loaded_from_the_video_save_them_as".into();
                                }
                                Err(e) => this.message = e,
                            }
                        }
                    }
                    cx.notify()
                })
            });
        })
        .detach();
    }

    pub(super) fn open_media(&mut self, path: PathBuf, w: &mut Window, cx: &mut Context<Self>) {
        self.open_media_track(path, None, w, cx)
    }
    pub(super) fn open_media_track(
        &mut self,
        path: PathBuf,
        track: Option<usize>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.stop();
        self.video.native = None;
        self.reset_voices();
        self.scenes = Default::default();
        self.jobs = Default::default();
        self.video.failed = false;
        self.video.target = None;
        self.generation += 1;
        let generation = self.generation;
        let read_id = progress::ReadId::Media(generation);
        self.begin_read(read_id, &path, progress::ReadOp::Media(track), cx);
        self.loading = true;
        self.message = "looking_for_tracks".into();
        self.separated = None;
        self.audio = None;
        self.track = 0;
        self.nav.requested_track = track;
        self.movie_width = None;
        self.movie_drag = false;
        self.media = Some(path.clone());
        self.timeline = Default::default();
        self.change_time_mode(self.prefs.frames, None, w, cx);
        self.streams = Default::default();
        let probe = cx
            .background_executor()
            .spawn(async move { media::probe(&path) });
        cx.spawn_in(w, async move |weak, cx| {
            let result = probe.await;
            let _ = cx.update(|w, cx| {
                weak.update(cx, |this, cx| {
                    this.end_read(read_id, cx);
                    if generation != this.generation {
                        return;
                    }
                    this.loading = false;
                    match result {
                        Ok(streams) => {
                            this.change_time_mode(this.prefs.frames, streams.fps, w, cx);
                            this.streams = streams;
                            if this.streams.video {
                                this.scenes.restore(this.media.as_ref().unwrap());
                                this.scenes.hidden = this.prefs.js.hide_scenes;
                            }
                            if this.ass.is_none()
                                && this.streams.fps.is_some()
                                && this.draft(cx).as_ref().ok() == Some(this.current())
                            {
                                this.snap();
                                this.load(w, cx);
                            }
                            if this.streams.audio.is_empty() {
                                this.message = "no_audio_track".into()
                            } else if let Some(i) = track.filter(|&i| i < this.streams.audio.len())
                            {
                                this.analyze(i, this.channels, this.filter, cx)
                            } else if this.streams.audio.len() > 1 {
                                this.message = "select_an_audio_track_above_the_waveform".into();
                            } else {
                                this.analyze(0, this.channels, this.filter, cx)
                            }
                        }
                        Err(_)
                            if this
                                .media
                                .as_ref()
                                .unwrap()
                                .extension()
                                .is_some_and(|ext| ext.eq_ignore_ascii_case("wav")) =>
                        {
                            this.analyze(0, this.channels, this.filter, cx)
                        }
                        Err(e) => this.message = e,
                    }
                    cx.notify()
                })
            });
        })
        .detach();
    }
}
