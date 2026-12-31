//! Project-only speaker and delivery metadata. Times follow each file format,
//! with an occurrence number for simultaneous subtitles with identical bounds.
use crate::{Cue, srt::Delivery};

// Use the timestamps written to the master, including ASS centisecond rounding.
// Occurrence distinguishes simultaneous dialogue and forced narratives.
fn delivery_keys(rows: &[Cue], tc: u64) -> Vec<String> {
    let mut seen = HashMap::new();
    rows.iter()
        .map(|r| {
            let (mut a, mut b) = (r.0 + tc, r.1 + tc);
            if r.is_ass() {
                a = ((a + 5) / 10) * 10;
                b = (((b + 5) / 10) * 10).max(a + 10);
            }
            let count = seen.entry((a, b)).or_insert(0usize);
            *count += 1;
            format!("{a}-{b}-{count}")
        })
        .collect()
}

use std::collections::HashMap;

fn keys(rows: &[Cue], tc: u64) -> Vec<String> {
    let mut seen = HashMap::new();
    rows.iter()
        .map(|Cue(a, b, ..)| {
            let n = seen.entry((*a, *b)).or_insert(0usize);
            *n += 1;
            format!("{}-{}-{}", a.saturating_sub(tc), b.saturating_sub(tc), n)
        })
        .collect()
}

pub fn append(data: &mut String, rows: &[Cue], tc: u64) {
    if rows.iter().any(|r| r.delivery() != Delivery::Regular) {
        data.push_str("\r\n[ForcedNarratives]\r\n");
        for (r, id) in rows.iter().zip(delivery_keys(rows, tc)) {
            let value = match r.delivery() {
                Delivery::Regular => continue,
                Delivery::Both => "both",
                Delivery::ForcedOnly => "forced-only",
            };
            data.push_str(&format!("{id}={value}\r\n"));
        }
    }
    let mut started = false;
    for (row, key) in rows.iter().zip(keys(rows, tc)) {
        if row.is_ass() {
            continue;
        }
        let Some(actor) = row
            .3
            .as_ref()
            .map(|e| e.actor.trim())
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        if !started {
            data.push_str("\r\n[SrtActors]\r\n");
            started = true;
        }
        data.push_str(&format!("{key}={actor}\r\n"));
    }
}

pub fn restore(data: &str, rows: &mut [Cue], tc: u64) {
    let flags: HashMap<_, _> = data
        .lines()
        .skip_while(|s| s.trim() != "[ForcedNarratives]")
        .skip(1)
        .take_while(|s| !s.trim_start().starts_with('['))
        .filter_map(|s| s.split_once('='))
        .collect();
    if !flags.is_empty() {
        let ids = delivery_keys(rows, tc);
        for (row, id) in rows.iter_mut().zip(ids) {
            let value = match flags.get(id.as_str()).copied() {
                Some("both") => Delivery::Both,
                Some("forced-only") => Delivery::ForcedOnly,
                _ => continue,
            };
            row.ensure_actor().delivery = value;
        }
    }
    let actors: HashMap<_, _> = data
        .lines()
        .skip_while(|l| l.trim() != "[SrtActors]")
        .skip(1)
        .take_while(|l| !l.trim_start().starts_with('['))
        .filter_map(|l| l.split_once('='))
        .collect();
    if actors.is_empty() {
        return;
    }
    let ids = keys(rows, tc);
    for (row, key) in rows.iter_mut().zip(ids) {
        if !row.is_ass()
            && let Some(name) = actors.get(key.as_str())
        {
            row.ensure_actor().actor = name.trim().to_owned();
        }
    }
}

#[test]
fn project_roundtrip() {
    let mut rows = vec![
        Cue(1100, 1500, "A".into(), None),
        Cue(1100, 1500, "B".into(), None),
        Cue(1600, 2000, "C".into(), None),
    ];
    let srt = crate::srt::encode(&rows);
    rows[1].ensure_actor().actor = "Łukasz=2".into();
    rows[2].ensure_actor().actor = "Anna".into();
    assert_eq!(crate::srt::encode(&rows), srt);
    let mut data = String::new();
    append(&mut data, &rows, 1000);
    let mut read = crate::srt::parse(&srt).unwrap();
    read.insert(0, Cue(1000, 1090, "X".into(), None));
    restore(&data, &mut read, 1000);
    assert_eq!(&read[1..], rows);
    assert!(!read[2].is_ass());
    let mut empty = String::new();
    append(&mut empty, &read[..2], 1000);
    assert!(empty.is_empty());
}

#[test]
fn empty_diarized_cues_survive_srt_project_reload() {
    let mut cues = vec![
        Cue(1000, 2040, String::new(), None),
        Cue(2080, 3240, String::new(), None),
    ];
    for (cue, name) in cues.iter_mut().zip(["SPEAKER_00", "Anna"]) {
        cue.ensure_actor().actor = name.into();
    }
    let mut project = String::new();
    append(&mut project, &cues, 0);
    let srt = crate::srt::encode(&cues);
    assert!(!srt.contains("SPEAKER_00"));
    let mut restored = crate::srt::parse(&srt).unwrap();
    restore(&project, &mut restored, 0);
    assert_eq!(restored, cues);
}

#[test]
fn deliveries_round_trip_without_changing_the_master() {
    let mut cues = vec![
        Cue(120, 720, "Dialogue".into(), None),
        Cue(120, 720, "Sign".into(), None),
        Cue(800, 2000, "Both".into(), None),
    ];
    let master = crate::srt::encode(&cues);
    cues[1].ensure_actor().delivery = Delivery::ForcedOnly;
    cues[2].ensure_actor().delivery = Delivery::Both;
    assert_eq!(master, crate::srt::encode(&cues));
    let mut data = String::new();
    append(&mut data, &cues, 3600000);
    let mut read = crate::srt::parse(&master).unwrap();
    restore(&data, &mut read, 3600000);
    assert_eq!(read, cues);
    for ext in ["ttml", "imsc"] {
        let path = std::path::PathBuf::from(format!("master.{ext}"));
        let xml = crate::web::encode(ext, &cues).unwrap();
        let mut imported = crate::web::parse(&path, &xml).unwrap();
        assert_eq!(imported[1].delivery(), Delivery::Both);
        restore(&data, &mut imported, 3600000);
        assert_eq!(imported, cues);
    }
    for forced in [true, false] {
        let out: Vec<_> = read
            .iter()
            .filter(|r| r.delivery().includes(forced))
            .cloned()
            .collect();
        for ext in ["srt", "ttml", "imsc"] {
            let path = std::path::PathBuf::from(format!("export.{ext}"));
            let exported =
                crate::web::parse(&path, &crate::web::encode(ext, &out).unwrap()).unwrap();
            assert_eq!(exported.len(), 2);
            assert_eq!(exported[0].2, if forced { "Sign" } else { "Dialogue" });
            assert_eq!(exported[1].2, "Both");
        }
    }
}

#[test]
fn ass_delivery_survives_centisecond_rounding() {
    let source = "[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 1,0:00:01.00,0:00:03.50,Test,A,0,1,2,,Sign";
    let (doc, mut rows) = crate::Ass::parse(source).unwrap();
    rows[0].0 = 1007;
    rows[0].1 = 3499;
    rows[0].ensure_actor().delivery = Delivery::ForcedOnly;
    let mut data = String::new();
    append(&mut data, &rows, 0);
    assert!(!data.contains("[SrtActors]"));
    let (_, mut read) = crate::Ass::parse(&doc.encode(&rows)).unwrap();
    restore(&data, &mut read, 0);
    assert_eq!(read[0].delivery(), Delivery::ForcedOnly);
    assert_eq!(read[0].3.as_ref().unwrap().actor, "A");
}
