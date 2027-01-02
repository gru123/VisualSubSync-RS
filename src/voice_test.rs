use super::*;
#[path = "voice_score.rs"]
mod voice_score;
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use vss_dark::audio::command;
type Job = Arc<(AtomicBool, Mutex<String>)>;
type Prediction = (String, Option<[f32; 3]>);
#[derive(Clone)]
struct Source {
    file: PathBuf,
    track: usize,
    center: bool,
}
impl Source {
    fn audio(&self, program: &str) -> Command {
        let mut cmd = command(program);
        if self.center {
            cmd.args(["-af", "pan=mono|c0=FC"]);
        }
        cmd
    }
    fn analyze(&self, mut cues: Vec<(u64, u64)>, job: &Job) -> Result<Vec<Prediction>, String> {
        let py = setup::voice_python(job)?;
        let tmp = crate::model_store::tempdir().map_err(|e| e.to_string())?;
        let dir = tmp.path();
        let start = cues.iter().map(|c| c.0).min().ok_or("No cues")?;
        let end = cues.iter().map(|c| c.1).max().unwrap();
        for (a, b) in &mut cues {
            *a -= start;
            *b = b.saturating_sub(start);
        }
        fs::write(dir.join("cues.json"), serde_json::to_vec(&cues).unwrap())
            .map_err(|e| e.to_string())?;
        *job.1.lock().unwrap() = "FFmpeg".into();
        let mut ff = command("ffmpeg");
        ff.args(["-ss", &format!("{start}ms"), "-i"])
            .arg(&self.file)
            .args([
                "-t",
                &format!("{}ms", end.saturating_sub(start)),
                "-map",
                &format!("0:a:{}", self.track),
                "-vn",
                "-sn",
            ]);
        if self.center {
            ff.args(["-af", "pan=mono|c0=FC"]);
        }
        ff.args(["-ac", "1", "-ar", "16000", "-f", "s16le"])
            .arg(dir.join("audio.pcm"));
        speakers::run(ff, dir, &job.0, &job.1)?;
        *job.1.lock().unwrap() = "Hugging Face · audEERING".into();
        let mut cmd = Command::new(py);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        cmd.args(["-I", "-c", include_str!("../speakers/voice_test.py")])
            .arg(dir);
        speakers::run(cmd, dir, &job.0, &job.1)?;
        let data = fs::read(dir.join("result.json")).map_err(|e| e.to_string())?;
        let results: Vec<Prediction> = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
        if results.len() != cues.len() {
            return Err("Incomplete results".into());
        }
        Ok(results)
    }
}
#[derive(Default)]
struct State {
    range: usize,
    expected: std::collections::BTreeMap<usize, &'static str>,
    running: bool,
    error: String,
    job: Job,
    results: Vec<Prediction>,
    player: Option<std::process::Child>,
}
impl State {
    fn stop(&mut self) {
        if let Some(mut p) = self.player.take() {
            let _ = p.kill();
            let _ = p.wait();
        }
    }
}
impl Drop for State {
    fn drop(&mut self) {
        self.stop();
        self.job.0.store(true, Ordering::Relaxed);
    }
}
fn label(key: &str) -> &str {
    match key {
        "female" => tr("voice.female"),
        "male" => tr("voice.male"),
        "child" => tr("voice.child"),
        "short" => tr("too_short"),
        "long" => tr("too_long"),
        "quiet" => tr("quiet"),
        "range" => tr("out_of_range"),
        "review" => tr("review"),
        _ => key,
    }
}
impl Editor {
    pub fn voice_test(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(file) = self.audio.clone() else {
            return;
        };
        if self.rows.is_empty() {
            return;
        }
        if !model_store::ensure(w,cx,Self::voice_test){return}
        self.stop();
        let source = Source {
            file,
            track: self.audio_index(),
            center: self.channels == Channels::Center,
        };
        let selected = self.selection.targets(self.index);
        let mut rows = self.rows.clone();
        if let Ok(draft) = self.draft(cx) {
            rows[self.index] = draft
        }
        let rows = Rc::new(rows);
        let scroll: [UniformListScrollHandle; 3] = Default::default();
        let state = Rc::new(RefCell::new(State::default()));
        let title = format!(
            "{} · {} · {}",
            tr("voice_test_2"),
            source
                .file
                .file_name()
                .unwrap_or_default()
                .to_string_lossy(),
            source.track + 1
        );
        w.open_dialog(cx,move|d,w,cx|{
            let s=state.borrow();
            let indices:Vec<_>=rows.iter().enumerate().filter(|(i,r)|match s.range{
                0=>selected.contains(i),1=>r.1<=300000,_=>true
            }).map(|(i,_)|i).collect();
            let mut tabs=bar();
            for (i,key) in ["selected_2","first_5_min","all_subtitles"].into_iter().enumerate(){
                let state=state.clone();
                tabs=tabs.child(ui_button(("voice-range",i),cx).label(tr(key)).indicate(i==s.range,cx).disabled(s.running).on_click(move|_,w,_|{
                    let mut s=state.borrow_mut();
                    if s.range!=i{s.stop();s.range=i;s.results.clear();s.error.clear();w.refresh()}
                }));
            }
            let mut export=String::from("index\tstart_ms\tstop_ms\tlabel\tfemale\tmale\tchild\texpected\n");
            let mut score=voice_score::Score::default();
            for (n,(key,scores)) in s.results.iter().enumerate(){
                let i=indices[n];
                let expected=s.expected.get(&i).copied().unwrap_or("");
                score.add(expected,key);
                let values=scores.map(|p|p.map(|v|format!("{:.1}%",100.*v))).unwrap_or_default();
                export.push_str(&format!("{}\t{}\t{}\t{key}\t{}\t{expected}\n",i+1,rows[i].0,rows[i].1,values.join("\t")));
            }
            let height=px(275.).min(w.viewport_size().height*0.36);
            let table={
                let state=state.clone();
                let rows=rows.clone();
                let indices=indices.clone();
                let source=source.clone();
                uniform_list(("voice-results",s.range),indices.len(),move|range:std::ops::Range<usize>,_,cx|{
                    let s=state.borrow();
                    range.map(|n|{
                        let i=indices[n];
                        let (a,b,text)=(rows[i].0,rows[i].1,rows[i].2.replace('\n'," "));
                        let expected=s.expected.get(&i).copied().unwrap_or("");
                        let (key,scores)=s.results.get(n).map_or(("",None),|(k,p)|(k.as_str(),*p));
                        let values=scores.map(|p|p.map(|v|format!("{:.1}%",100.*v))).unwrap_or_default();
                        let player=state.clone();
                        let src=source.clone();
                        let mut row=bar().h(px(34.)).gap_1().child(ui_button(("voice-play",n),cx).label("▶").disabled(b<=a).on_click(move|_,w,_|{
                            let mut s=player.borrow_mut();
                            s.stop();
                            let mut cmd=src.audio("ffplay");
                            cmd.args(["-nodisp","-autoexit","-ast",&format!("a:{}",src.track),"-ss",&format!("{a}ms"),"-t",&format!("{}ms",b-a),"-i"]).arg(&src.file);
                            match cmd.spawn(){Ok(p)=>s.player=Some(p),Err(e)=>s.error=e.to_string()}
                            w.refresh()
                        })).child(div().w(px(52.)).child(format!("#{}",i+1)))
                        .child(div().flex_1().min_w_0().truncate().child(text));
                        for (value,letter,tip) in [("female",tr("f"),tr("feminine_form")),("male",tr("m"),tr("masculine_form"))]{
                            let edit=state.clone();
                            row=row.child(ui_button((value,n),cx).label(letter).tooltip(tip).w(px(32.)).indicate(expected==value,cx).on_click(move|_,w,_|{
                                let mut s=edit.borrow_mut();
                                if expected==value{s.expected.remove(&i);}else{s.expected.insert(i,value);}
                                w.refresh()
                            }));
                        }
                        row.child(div().w(px(110.)).when(!expected.is_empty() && matches!(key,"female"|"male") && key!=expected,|d|d.text_color(cx.theme().warning)).child(label(key).to_owned()))
                        .children(values.map(|v|div().w(px(62.)).child(v)))
                    }).collect::<Vec<_>>()
                }).track_scroll(&scroll[s.range]).h(height).w_full()
            };
            let table = controls::scroll_column(table, &scroll[s.range]).h(height);
            let summary=if s.results.is_empty(){
                tr("listen_and_optionally_mark_the_expected_grammatical_form").to_owned()
            }else{
                format!("{} · {} · {} · {} {}",
                    i18n::counted("count.matches", score.matched),
                    i18n::counted("count.mismatches", score.mismatch),
                    i18n::counted("count.undecided", score.undecided),
                    tr("agreement_on_decided_samples"), score.percent())
            };
            let closing=state.clone();
            let st=state.clone();
            let src=source.clone();
            let cues:Vec<_>=indices.iter().map(|&i|(rows[i].0,rows[i].1)).collect();
            let mut controls=bar().child(i18n::counted("count.subtitles", cues.len()));
            if s.running{
                controls=controls.child(s.job.1.lock().unwrap().clone());
            }else if !s.results.is_empty(){
                controls=controls.child(ui_button("copy-voice",cx).label(tr("copy_results")).on_click(move|_,_,cx|cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(export.clone()))));
            }
            let busy=s.running;
            controls=controls.child(div().flex_1()).child(ui_button("run-voice",cx).primary().disabled(cues.is_empty()).label(tr(if busy{"cancel"}else{"run_test"})).on_click(move|_,w,cx|{
                let mut s=st.borrow_mut();
                if s.running{s.job.0.store(true,Ordering::Relaxed);return}
                s.running=true;s.results.clear();s.error.clear();s.stop();
                s.job=Arc::new((AtomicBool::new(false),Mutex::new("Python 3.11".into())));
                let job=s.job.clone();
                let monitor=job.clone();
                let source=src.clone(); let cues=cues.clone();
                let state=st.clone();
                let work=cx.background_executor().spawn(async move{source.analyze(cues,&job)});
                w.spawn(cx,async move|cx|{
                    loop{
                        cx.background_executor().timer(std::time::Duration::from_millis(300)).await;
                        if !state.borrow().running || monitor.0.load(Ordering::Relaxed){break}
                        if cx.update(|w,_|w.refresh()).is_err(){break}
                    }
                }).detach();
                let state=st.clone();
                w.spawn(cx,async move|cx|{
                    let result=work.await;
                    let mut s=state.borrow_mut();s.running=false;
                    if !s.job.0.load(Ordering::Relaxed){
                        match result{Ok(data)=>s.results=data,Err(e)=>s.error=e}
                    }
                    let _=cx.update(|w,_|w.refresh());
                }).detach();
                w.refresh();
            }));
            d.centered().w(px(830.)).title(commands::centered(title.clone()))
            .child(div().whitespace_normal().child(tr("experimental_audeering_cc_by_nc_sa_4_0")))
            .child(div().whitespace_normal().child(tr("labels_describe_voice_characteristics_check_grammatical_gender_in")))
            .child(tabs)
            .child(div().text_sm().child(summary))
            .child(bar().pr(px(16.)).gap_1().child(div().flex_1()).child(div().w(px(68.)).child(tr("form"))).child(div().w(px(110.)).child(tr("result"))).children(["f","m","voice.child"].map(|v|div().w(px(62.)).child(tr(v)))))
            .child(table).child(div().whitespace_normal().child(s.error.clone()))
            .when(!s.error.is_empty(), |d| d.child(crate::controls::copy_message("copy-voice-error", s.error.clone(), cx)))
            .footer(controls).on_close(move|_,_,_|{let mut s=closing.borrow_mut();s.job.0.store(true,Ordering::Relaxed);s.stop();})
        });
    }
}
