//! Rebuildable local cache. Sidecars are stored alongside their source media.
use crate::audio::{Channels, Peak, WaveFilter, filtered_progress};
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
};
const MAGIC: &[u8; 8] = b"VSSRS001";
fn location(path: &Path, mode: Channels, track: usize, filter: WaveFilter) -> Option<PathBuf> {
    let mut hash = DefaultHasher::new();

    let meta = path.metadata().ok()?;
    meta.len().hash(&mut hash);
    meta.modified().ok()?.hash(&mut hash);
    mode.hash(&mut hash);
    if filter != WaveFilter::Off {
        filter.chain().hash(&mut hash);
    }
    let mut name = path.file_name()?.to_os_string();
    let kind = if mode == Channels::Center {
        "fc"
    } else {
        "all"
    };
    name.push(format!(
        ".vss-a{}-{kind}-{:016x}.peak",
        track + 1,
        hash.finish()
    ));
    Some(path.with_file_name(name))
}
fn read(path: &Path) -> Option<Vec<Peak>> {
    let size = path.metadata().ok()?.len();
    if !(20..=256 * 1024 * 1024).contains(&size) {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    let count = u64::from_le_bytes(bytes.get(8..16)?.try_into().ok()?);
    if bytes.get(..8)? != MAGIC || count == 0 || count.checked_mul(4)? != bytes.len() as u64 - 16 {
        return None;
    }
    bytes[16..]
        .chunks_exact(4)
        .map(|p| {
            let min = i16::from_le_bytes([p[0], p[1]]);
            let max = i16::from_le_bytes([p[2], p[3]]);
            (min <= max).then_some(Peak { min, max })
        })
        .collect()
}
fn write(path: &Path, peaks: &[Peak]) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut out = BufWriter::new(fs::File::create_new(&tmp)?);
    let result = (|| {
        out.write_all(MAGIC)?;
        out.write_all(&(peaks.len() as u64).to_le_bytes())?;
        for p in peaks {
            out.write_all(&p.min.to_le_bytes())?;
            out.write_all(&p.max.to_le_bytes())?;
        }
        out.flush()?;
        drop(out);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
pub fn load(path: &Path, mode: Channels, track: usize) -> Result<Vec<Peak>, String> {
    load_filtered(path, mode, track, WaveFilter::Off)
}
pub fn load_filtered(
    path: &Path,
    mode: Channels,
    track: usize,
    filter: WaveFilter,
) -> Result<Vec<Peak>, String> {
    load_progress(
        path,
        mode,
        track,
        filter,
        &std::sync::atomic::AtomicU64::new(0),
    )
}
pub fn load_progress(
    path: &Path,
    mode: Channels,
    track: usize,
    filter: WaveFilter,
    progress: &std::sync::atomic::AtomicU64,
) -> Result<Vec<Peak>, String> {
    let cache = location(path, mode, track, filter);
    if let Some(data) = cache.as_deref().and_then(read) {
        return Ok(data);
    }
    let peaks = filtered_progress(path, mode, track, filter, progress)?;
    if let Some(file) = cache {
        let _ = write(&file, &peaks);
    }
    Ok(peaks)
}
#[test]
fn separate_modes_and_reject_truncation() {
    let sample = crate::test_media::MonoWav::new("cache");
    let wav = sample.0.as_path();
    assert_ne!(
        location(wav, Channels::All, 0, WaveFilter::Phone),
        location(wav, Channels::All, 0, WaveFilter::Speech)
    );
    assert_eq!(
        location(wav, Channels::All, 0, WaveFilter::Off)
            .unwrap()
            .parent(),
        wav.parent()
    );
    assert_ne!(
        location(wav, Channels::All, 0, WaveFilter::Off),
        location(wav, Channels::All, 1, WaveFilter::Off)
    );
    assert_ne!(
        location(wav, Channels::All, 0, WaveFilter::Off),
        location(wav, Channels::Center, 0, WaveFilter::Off)
    );
    let path = std::env::temp_dir().join(format!("vss-test-{}.peak", std::process::id()));
    let peaks = [Peak {
        min: -224,
        max: 16384,
    }];
    write(&path, &peaks).unwrap();
    assert_eq!(read(&path).unwrap(), peaks);
    fs::write(&path, MAGIC).unwrap();
    assert!(read(&path).is_none());
    fs::remove_file(path).unwrap();
}

#[test]
#[ignore = "requires ffmpeg"]
fn rebuild_deleted_peak() {
    let wav = crate::test_media::MonoWav::new("rebuild");
    let path = location(&wav.0, Channels::All, 0, WaveFilter::Off).unwrap();
    let first = load(&wav.0, Channels::All, 0).unwrap();
    assert!(!first.is_empty());
    fs::remove_file(&path).unwrap();
    assert_eq!(load(&wav.0, Channels::All, 0).unwrap(), first);
    assert_eq!(read(&path), Some(first));
    fs::remove_file(path).unwrap();
}
