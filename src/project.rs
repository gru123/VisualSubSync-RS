use super::*;

pub struct Reference {
    pub path: PathBuf,
    pub rows: Vec<Cue>,
    pub delay: reference_delay::Delay,
    pub points: reference_tools::Points,
}
impl Reference {
    pub fn at(&self, a: u64, b: u64) -> String {
        let end = self.rows.partition_point(|r| r.0 < b);
        self.rows[..end]
            .iter()
            .filter(|r| r.1 > a)
            .map(|r| r.2.as_str())
            .collect::<Vec<_>>()
            .join(" / ")
    }
}
pub fn shift(rows: &mut [Cue], from: u64, to: u64) -> Result<(), String> {
    if rows
        .iter()
        .any(|r| r.0 + from < to || r.1 + from >= 36_000_000_000 + to)
    {
        return Err(
            "check_the_program_timecode_a_subtitle_starts_before".into(),
        );
    }
    for r in rows {
        r.0 = r.0 + from - to;
        r.1 = r.1 + from - to;
    }
    Ok(())
}
impl Editor {
    pub fn reference_text(&self, slot: usize, i: usize) -> String {
        let Some(c) = self.rows.get(i) else {
            return String::new();
        };
        self.references[slot]
            .as_ref()
            .map(|r| r.at(c.0 + self.tc, c.1 + self.tc))
            .unwrap_or_default()
    }
    pub fn set_tc(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        let value = self.tc_field.read(cx).value();
        let raw = value.trim().replace('.', ",");
        let next = self
            .read_display(&raw, self.tc)
            .or_else(|| time(&format!("{raw},000")))
            .ok_or("Program timecode • HH:MM:SS,mmm")?;
        if next != self.tc && self.nav.mode.locked() && !self.rows.is_empty() {
            return Err(tr("subtitle_times_are_locked").into());
        }
        if next != self.tc {
            if self.loaded || self.dirty {
                let mut rows = self.rows.clone();
                if self.raw_times.len() == rows.len() {
                    for (cue, &(a, b)) in rows.iter_mut().zip(&self.raw_times) {
                        (cue.0, cue.1) = (a, b);
                    }
                    shift(&mut rows, 0, next)?;
                } else {
                    shift(&mut rows, self.tc, next)?;
                }
                let mut history = self.history.clone();
                history.retain_mut(|(_, items)| shift(items, self.tc, next).is_ok());
                self.history = history;
                self.redo.clear();
                self.rows = rows;
            }
            self.tc = next;
            self.stop();
            self.timeline.selection = None;
            self.timeline.cursor = None;
            self.timeline.offset = None;
            self.video.invalidate();
            self.snap();
            self.load(w, cx);
        }
        self.tc_field.update(cx, |field, cx| {
            field.set_value(self.display_time(next), w, cx)
        });
        self.message = format!(
            "{} • {}",
            tr("program_start_timecode_2"),
            self.display_time(next)
        );
        Ok(())
    }
    pub fn reference(
        &mut self,
        slot: usize,
        path: PathBuf,
        new: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let source = project_files::read_document(&path)?;
        self.install_reference(slot, path, new, &source, w, cx)
    }
    pub fn install_reference(
        &mut self,
        slot: usize,
        path: PathBuf,
        new: bool,
        source: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let ass = path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("ass"));
        let (doc, mut rows) = if ass {
            let (ass, rows) = Ass::parse(&source)?;
            (Some(ass), rows)
        } else {
            (None, web::parse(&path, &source)?)
        };
        if new || (!self.loaded && !self.dirty) {
            let mut blank = rows.clone();
            shift(&mut blank, 0, self.tc)?;
            for row in &mut blank {
                row.2.clear();
            }
            self.stop();
            self.references = [None, None];
            self.raw_times = rows.iter().map(|r| (r.0, r.1)).collect();
            self.video.invalidate();
            self.prefs.document(None);
            self.ass = doc;
            self.name = format!(
                "{}.pl.{}",
                path.file_stem().unwrap_or_default().to_string_lossy(),
                web::extension(&path).unwrap_or("srt")
            );
            self.selection = Default::default();
            self.index = 0;
            self.timeline.selection = None;
            self.timeline.cursor = None;
            self.timeline.offset = None;
            self.rows = blank;
            self.tm = Default::default();
            self.actor_slots.take();
            self.history.clear();
            self.redo.clear();
            self.loaded = true;
            if !self.rows.is_empty() {
                self.scroll.scroll_to_item(0, ScrollStrategy::Top);
            }
            w.focus(&self.list_focus, cx);
            self.snap();
            self.dirty = false;
            self.load(w, cx);
        }
        rows.sort_by_key(|r| r.0);
        self.tm.invalidate();
        self.references[slot] = Some(Reference {
            path,
            rows,
            delay: Default::default(),
            points: Default::default(),
        });
        self.message = "reference_text_matched_by_time".into();
        Ok(())
    }
    #[cfg(test)]
    pub fn output(&self) -> Result<String, String> {
        self.output_as(self.subtitle_ext())
    }
    pub fn output_as(&self, ext: &str) -> Result<String, String> {
        let mut rows = self.rows.clone();
        shift(&mut rows, self.tc, 0)?;
        Ok(with_bom(&match &self.ass {
            Some(doc) => doc.encode(&rows),
            None => web::encode(ext, &rows)?,
        }))
    }
}
