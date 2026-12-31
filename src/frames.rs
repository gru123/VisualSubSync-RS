use super::*;
use media::Fps;
// Non-drop labels count every frame. Only the label uses the nominal rate.
fn label(rate: Fps, ms: u64) -> String {
    let (n, d) = rate.ratio();
    let nominal = (n + d / 2) / d;
    let frame = ((ms as u128 * n as u128 + 500 * d as u128) / (1000 * d as u128)) as u64;
    let secs = frame / nominal;
    format!(
        "{:02}:{:02}:{:02}:{:02}",
        secs / 3600,
        secs / 60 % 60,
        secs % 60,
        frame % nominal
    )
}
fn parse_label(rate: Fps, s: &str) -> Option<u64> {
    let parts = s.trim().split(':').collect::<Vec<_>>();
    let [h, m, s, f] = parts.as_slice() else {
        return None;
    };
    if !parts
        .iter()
        .all(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let [h, m, s, f] = [h, m, s, f].map(|v| v.parse::<u64>().unwrap_or(u64::MAX));
    let (n, d) = rate.ratio();
    let nominal = (n + d / 2) / d;
    if h > 9999 || m >= 60 || s >= 60 || f >= nominal {
        return None;
    }
    let frame = ((h * 60 + m) * 60 + s) * nominal + f;
    let ms = (frame as u128 * d as u128 * 1000 + n as u128 / 2) / n as u128;
    (ms < 36000000000).then_some(ms as u64)
}
impl Editor {
    pub fn display_time(&self, ms: u64) -> String {
        if self.prefs.frames
            && let Some(rate) = self.streams.fps
        {
            return label(rate, ms);
        }
        stamp(ms)
    }
    pub fn read_display(&self, s: &str, old: u64) -> Option<u64> {
        if s.trim() == self.display_time(old) {
            return Some(old);
        }
        if self.prefs.frames
            && let Some(rate) = self.streams.fps
            && s.matches(':').count() == 3
        {
            return parse_label(rate, s);
        }
        time(s)
    }
    pub fn change_time_mode(
        &mut self,
        frames: bool,
        rate: Option<Fps>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let row = self.current();
        let values = [
            self.read_display(&self.fields[0].read(cx).value(), row.0),
            self.read_display(&self.fields[1].read(cx).value(), row.1),
            self.read_display(&self.tc_field.read(cx).value(), self.tc),
        ];
        if values.contains(&None) && self.streams.fps.map(Fps::ratio) == rate.map(Fps::ratio) {
            self.message = "correct_the_time_fields_before_changing_the_view".into();
            cx.notify();
            return false;
        }
        self.prefs.frames = frames;
        self.streams.fps = rate;
        for (field, val) in [&self.fields[0], &self.fields[1], &self.tc_field]
            .into_iter()
            .zip(values)
        {
            if let Some(ms) = val {
                field.update(cx, |field, cx| {
                    field.set_value(self.display_time(ms), w, cx)
                })
            }
        }
        cx.notify();
        true
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn ntsc() {
        for rate in ["24000/1001", "30000/1001", "25/1"] {
            let fps = super::Fps::parse(rate).unwrap();
            let ms = if rate == "25/1" { 36000000 } else { 36036000 };
            assert_eq!(super::label(fps, ms), "10:00:00:00");
            assert_eq!(super::parse_label(fps, "10:00:00:00"), Some(ms));
            assert!(super::parse_label(fps, "00:00:01:30").is_none());
        }
    }
}
