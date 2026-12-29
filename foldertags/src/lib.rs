//! Reads the tags of all audio files in an album folder and edits its folder.tags. Never writes to audio files.

pub mod search;
pub mod sidecar;

use lofty::config::ParseOptions;
use lofty::file::{FileType, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::ItemKey;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{io, thread};

/// Files listed as tracks. Tags can't be read from the last group, but folder.tags works for them too.
const AUDIO: &[&str] = &[
    "mp3", "mp2", "mp1", "flac", "ogg", "oga", "opus", "spx", "m4a", "m4b", "mp4", "aac", "ape", "mpc", "mp+", "wv", "wav",
    "aiff", "aif", "aifc", "dsf", "dff",
    "wma", "tta", "tak", "ofr", "shn", "rm", "ra", "mka", "ac3", "dts",
];

/// Name shown, and the embedded fields it is read from (the first one present counts).
pub const ALBUM_FIELDS: &[(&str, &[ItemKey])] = &[
    ("Album artist", &[ItemKey::AlbumArtist, ItemKey::TrackArtist]),
    ("Album", &[ItemKey::AlbumTitle]),
    ("Year", &[ItemKey::RecordingDate, ItemKey::Year, ItemKey::ReleaseDate]),
    ("Genre", &[ItemKey::Genre]),
];

#[derive(Debug, Default, Clone)]
pub struct Track {
    /// path below the album folder, always with /
    pub path: String,
    /// same order as ALBUM_FIELDS; empty: missing
    pub album: Vec<Vec<String>>,
    pub number: String,
    pub artist: String,
    pub title: String,
    pub error: Option<String>,
}

#[derive(Debug, Default, Clone)]
pub struct Album {
    pub dir: PathBuf,
    pub tracks: Vec<Track>,
    /// folder.tags files in the folder and below, and in the folders above, which apply here too
    pub sidecars: Vec<PathBuf>,
}

#[derive(Debug, PartialEq)]
pub enum Summary {
    Missing,
    Same(String),
    /// different values; some tracks may have none
    Mixed(Vec<String>),
}

impl Album {
    /// What the tracks have in a field of ALBUM_FIELDS. Unreadable tracks don't count.
    pub fn summary(&self, field: usize) -> Summary {
        let mut found: Vec<String> = Vec::new();
        for t in self.tracks.iter().filter(|t| t.error.is_none()) {
            let v = t.album[field].join("; ");
            if !found.contains(&v) {
                found.push(v);
            }
        }
        match found.as_slice() {
            [] => Summary::Missing,
            [v] if v.is_empty() => Summary::Missing,
            [v] => Summary::Same(v.clone()),
            _ => Summary::Mixed(found.into_iter().map(|v| if v.is_empty() { "(missing)".into() } else { v }).collect()),
        }
    }
}

/// Reads the folder and everything below it.
pub fn read_album(dir: &Path) -> io::Result<Album> {
    let mut files = Vec::new();
    let mut sidecars: Vec<_> = dir.ancestors().skip(1).map(|d| d.join(sidecar::FILENAME)).filter(|p| p.is_file()).collect();
    list(dir, "", &mut files, &mut sidecars)?;
    files.sort();
    let next = AtomicUsize::new(0);
    let mut tracks: Vec<(usize, Track)> = thread::scope(|s| {
        // several files at once: most of the time is spent waiting for the network
        let workers: Vec<_> = (0..files.len().min(8))
            .map(|_| {
                s.spawn(|| {
                    let mut out = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(f) = files.get(i) else { break out };
                        out.push((i, read_track(dir, f)));
                    }
                })
            })
            .collect();
        workers.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
    });
    tracks.sort_by_key(|t| t.0);
    Ok(Album {
        dir: dir.to_path_buf(),
        tracks: tracks.into_iter().map(|t| t.1).collect(),
        sidecars,
    })
}

fn list(dir: &Path, prefix: &str, out: &mut Vec<String>, sidecars: &mut Vec<PathBuf>) -> io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let Ok(name) = e.file_name().into_string() else { continue };
        let path = format!("{prefix}{name}");
        // links are not followed, so there can be no loops
        if e.file_type()?.is_dir() {
            list(&e.path(), &format!("{path}/"), out, sidecars)?;
        } else if name == sidecar::FILENAME {
            sidecars.push(e.path());
        } else if let Some((_, ext)) = name.rsplit_once('.') {
            if AUDIO.contains(&ext.to_lowercase().as_str()) {
                out.push(path);
            }
        }
    }
    Ok(())
}

fn read_track(dir: &Path, path: &str) -> Track {
    let mut t = Track { path: path.into(), album: vec![Vec::new(); ALBUM_FIELDS.len()], ..Default::default() };
    // guessing the type from the content would mistake these for something else
    if FileType::from_path(path).is_none() {
        t.error = Some("tags of this format can't be read".into());
        return t;
    }
    let file = Probe::open(dir.join(path))
        .map(|p| p.options(ParseOptions::new().read_properties(false).read_cover_art(false)))
        .and_then(|p| Ok(p.guess_file_type()?))
        .and_then(|p| p.read());
    let file = match file {
        Ok(f) => f,
        Err(e) => {
            t.error = Some(e.to_string());
            return t;
        }
    };
    // the file type's own tag first, then others such as ID3v1 or APE
    let main = file.primary_tag_type();
    let mut tags: Vec<_> = file.tags().iter().collect();
    tags.sort_by_key(|x| x.tag_type() != main);
    let values = |keys: &[ItemKey]| -> Vec<String> {
        keys.iter()
            .flat_map(|k| tags.iter().map(move |t| (k, t)))
            .map(|(k, t)| t.get_strings(*k).map(str::trim).filter(|v| !v.is_empty()).map(String::from).collect::<Vec<_>>())
            .find(|v| !v.is_empty())
            .unwrap_or_default()
    };
    for (i, (_, keys)) in ALBUM_FIELDS.iter().enumerate() {
        t.album[i] = values(keys);
    }
    t.number = values(&[ItemKey::TrackNumber]).join("; ");
    t.artist = values(&[ItemKey::TrackArtist]).join("; ");
    t.title = values(&[ItemKey::TrackTitle]).join("; ");
    t
}
