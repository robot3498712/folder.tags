//! folder.tags: a JSON list of tag sets. A set without "@" is for the folder and everything below it,
//! "@" makes it a set for one track. What isn't edited stays as it is in the file.

use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::{fs, io};

pub const FILENAME: &str = "folder.tags";
const LOCATOR: &str = "@";

type Set = Map<String, Value>;

#[derive(Debug, Default, Clone)]
pub struct FolderTags {
    path: PathBuf,
    sets: Vec<Set>,
    /// content on disk when it was read or saved; None: no file
    disk: Option<Vec<u8>>,
    saved: String,
}

impl FolderTags {
    pub fn load(dir: &Path) -> Result<Self, String> {
        let path = dir.join(FILENAME);
        let disk = read(&path).map_err(|e| format!("{FILENAME}: {e}"))?;
        let sets = match &disk {
            Some(d) => parse(d).map_err(|e| format!("{FILENAME} has a mistake: {e}"))?,
            None => Vec::new(),
        };
        let mut f = Self { path, sets, disk, saved: String::new() };
        f.saved = f.text();
        Ok(f)
    }

    pub fn exists(&self) -> bool {
        self.disk.is_some()
    }

    pub fn changed(&self) -> bool {
        self.text() != self.saved
    }

    /// None: not mentioned, the files' own value counts. Empty: the value is to be left empty.
    pub fn get(&self, track: Option<&str>, key: &str) -> Option<Vec<String>> {
        // later sets win
        self.sets.iter().rev().filter(|s| is_for(s, track)).find_map(|s| s.iter().find(|(k, _)| norm(k) == norm(key))).map(|(_, v)| strings(v))
    }

    pub fn set(&mut self, track: Option<&str>, key: &str, value: Option<Vec<String>>) {
        let mut value = value.map(|mut v| if v.len() == 1 { Value::String(v.remove(0)) } else { Value::from(v) });
        for s in self.sets.iter_mut().rev().filter(|s| is_for(s, track)) {
            let Some(k) = s.keys().find(|k| norm(k) == norm(key)).cloned() else { continue };
            match value.take() {
                Some(v) => _ = s.insert(k, v), // keeps its place
                None => _ = s.shift_remove(&k),
            }
        }
        if let Some(v) = value {
            match self.sets.iter_mut().find(|s| is_for(s, track)) {
                Some(s) => _ = s.insert(key.into(), v),
                None => {
                    let mut s = Set::new();
                    if let Some(t) = track {
                        s.insert(LOCATOR.into(), t.into());
                    }
                    s.insert(key.into(), v);
                    self.sets.insert(if track.is_none() { 0 } else { self.sets.len() }, s);
                }
            }
        }
        self.sets.retain(|s| s.keys().any(|k| k != LOCATOR));
    }

    /// The file as it will be saved, one set per line. Empty: no file needed.
    pub fn text(&self) -> String {
        if self.sets.is_empty() {
            return String::new();
        }
        let sets: Vec<String> = self.sets.iter().map(|s| {
            let tags: Vec<String> = s.iter().map(|(k, v)| format!("{}: {}", Value::from(k.as_str()), one_line(v))).collect();
            format!("  {{ {} }}", tags.join(", "))
        }).collect();
        format!("[\n{}\n]\n", sets.join(",\n"))
    }

    /// Writes the file, or removes it if nothing is left in it.
    pub fn save(&mut self) -> Result<(), String> {
        let now = read(&self.path).map_err(|e| e.to_string())?;
        if now != self.disk {
            return Err(format!("not saved: {FILENAME} was changed by something else in the meantime. Drop the folder again."));
        }
        let text = self.text();
        let done = if text.is_empty() {
            if self.disk.is_some() { fs::remove_file(&self.path) } else { Ok(()) }
        } else {
            // a new file put in place of the old one: never half written
            let tmp = self.path.with_extension("tags.tmp");
            fs::write(&tmp, &text).and_then(|_| fs::rename(&tmp, &self.path)).inspect_err(|_| _ = fs::remove_file(&tmp))
        };
        done.map_err(|e| format!("not saved: {e}"))?;
        self.disk = (!text.is_empty()).then(|| text.clone().into_bytes());
        self.saved = text;
        Ok(())
    }
}

fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(d) => Ok(Some(d)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn parse(data: &[u8]) -> Result<Vec<Set>, String> {
    let data = data.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(data);
    let sets: Vec<Set> = serde_json::from_slice(data).map_err(|e| e.to_string())?;
    for (i, s) in sets.iter().enumerate() {
        let mut seen = Vec::new();
        for (k, v) in s {
            let ok = match v {
                Value::String(_) => true,
                Value::Array(a) => a.iter().all(Value::is_string),
                _ => false,
            };
            if !ok {
                return Err(format!("entry {}: the value of {k} must be text in quotes, or a list of texts", i + 1));
            }
            if k == LOCATOR {
                let v = strings(v);
                if v.len() != 1 || clean(&v[0]).is_none() {
                    return Err(format!("entry {}: @ must be a path inside this folder", i + 1));
                }
            } else if seen.contains(&norm(k)) {
                return Err(format!("entry {}: {k} is there twice", i + 1));
            } else {
                seen.push(norm(k));
            }
        }
    }
    Ok(sets)
}

fn is_for(set: &Set, track: Option<&str>) -> bool {
    set.get(LOCATOR).map(|v| strings(v).first().and_then(|p| clean(p))) == track.map(|t| Some(t.to_string()))
}

/// "./CD1//x.flac" -> "CD1/x.flac"; None if it leaves the folder
fn clean(path: &str) -> Option<String> {
    if path.starts_with('/') {
        return None;
    }
    let mut out: Vec<&str> = Vec::new();
    for p in path.split('/') {
        match p {
            "" | "." => {}
            ".." => _ = out.pop()?,
            _ => out.push(p),
        }
    }
    (!out.is_empty()).then(|| out.join("/"))
}

fn strings(v: &Value) -> Vec<String> {
    let all = match v {
        Value::Array(a) => a.as_slice(),
        v => std::slice::from_ref(v),
    };
    all.iter().filter_map(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()
}

fn one_line(v: &Value) -> String {
    match v {
        Value::Array(a) => format!("[{}]", a.iter().map(Value::to_string).collect::<Vec<_>>().join(", ")),
        v => v.to_string(),
    }
}

/// Tag names that mean the same: the list in the specification, and the names used inside audio files for the tags edited here.
fn norm(key: &str) -> String {
    let k = key.trim().to_uppercase();
    match k.as_str() {
        "TALB" | "©ALB" | "TAL" => "ALBUM",
        "ALBUM_ARTIST" | "TPE2" | "AART" | "TP2" => "ALBUMARTIST",
        "TPE1" | "©ART" | "TP1" => "ARTIST",
        "YEAR" | "RELEASEDATE" | "TDRC" | "TYER" | "TDAT" | "©DAY" | "TYE" => "DATE",
        "ORIGINAL_DATE" | "ORIGINAL_YEAR" => "ORIGINALDATE",
        "DISC" | "DISK" | "DISC_NUMBER" => "DISCNUMBER",
        "DISC_SUBTITLE" | "SETSUBTITLE" => "DISCSUBTITLE",
        "TCON" | "©GEN" | "TCO" => "GENRE",
        "RELEASE_TYPE" => "RELEASETYPE",
        "TIT2" | "©NAM" | "TT2" => "TITLE",
        "TRACK" | "TRACKNUM" | "TRACK_NUMBER" | "TRCK" | "TRKN" | "TRK" => "TRACKNUMBER",
        _ => return k,
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(s: &str) -> FolderTags {
        FolderTags { sets: parse(s.as_bytes()).unwrap(), ..Default::default() }
    }
    fn v(s: &[&str]) -> Option<Vec<String>> {
        Some(s.iter().map(|s| s.to_string()).collect())
    }

    #[test]
    fn keeps_what_is_not_edited() {
        let mut t = tags(r#"[{"LABEL": "ECM", "Date": "1970"}, {"@": "./CD1//a.flac", "ISRC": "x", "TITLE": "old"}, {"@": "gone.flac", "TITLE": "?"}]"#);
        t.set(None, "YEAR", v(&["1971"]));
        t.set(None, "KEYWORDS", v(&["moog, dub"]));
        t.set(Some("CD1/a.flac"), "TITLE", None);
        assert_eq!(t.text(), "[\n  { \"LABEL\": \"ECM\", \"Date\": \"1971\", \"KEYWORDS\": \"moog, dub\" },\n  { \"@\": \"./CD1//a.flac\", \"ISRC\": \"x\" },\n  { \"@\": \"gone.flac\", \"TITLE\": \"?\" }\n]\n");
    }

    #[test]
    fn several_folder_sets() {
        let mut t = tags(r#"[{"GENRE": "A"}, {"GENRE": "B", "KEYWORDS": "x"}]"#);
        assert_eq!(t.get(None, "genre"), v(&["B"]));
        t.set(None, "GENRE", v(&["C", "D"]));
        assert_eq!(t.text(), "[\n  { \"GENRE\": [\"C\", \"D\"], \"KEYWORDS\": \"x\" }\n]\n");
        t.set(None, "GENRE", v(&[]));
        assert_eq!((t.get(None, "GENRE"), t.get(None, "TITLE")), (v(&[]), None));
    }

    #[test]
    fn mistakes() {
        for s in ["", "{}", "null", "[null]", r#"[{"YEAR": 1971}]"#, r#"[{"GENRE": null}]"#, r#"[{"GENRE": ["a", 1]}]"#, r#"[{"YEAR": "1", "date": "2"}]"#,
            r#"[{"@": "../a.flac"}]"#, r#"[{"@": "/a.flac"}]"#, r#"[{"@": ""}]"#, r#"[{"GENRE": "a"},]"#] {
            assert!(parse(s.as_bytes()).is_err(), "{s}");
        }
    }

    /// the cases every program that reads folder.tags should pass
    #[test]
    fn shared_cases() {
        let cases: Value = serde_json::from_str(include_str!("../tests/cases.json")).unwrap();
        for c in cases.as_array().unwrap() {
            let (name, file) = (&c["name"], c["file"].as_str().unwrap());
            let Some(folder) = c.get("folder") else {
                assert!(parse(file.as_bytes()).is_err(), "{name}");
                continue;
            };
            let t = FolderTags { sets: parse(file.as_bytes()).unwrap_or_else(|e| panic!("{name}: {e}")), ..Default::default() };
            let check = |track: Option<&str>, expected: &Value| {
                let expected = expected.as_object().unwrap();
                for (k, v) in expected {
                    assert_eq!(t.get(track, k), Some(strings(v)), "{name}: {track:?} {k}");
                }
                let mut keys: Vec<_> = t.sets.iter().filter(|s| is_for(s, track)).flat_map(|s| s.keys()).filter(|k| *k != LOCATOR).map(|k| norm(k)).collect();
                keys.sort();
                keys.dedup();
                assert_eq!(keys.len(), expected.len(), "{name}: {track:?} {keys:?}");
            };
            check(None, folder);
            let tracks = c["tracks"].as_object().unwrap();
            tracks.iter().for_each(|(path, v)| check(Some(path), v));
            for s in t.sets.iter().filter(|s| s.contains_key(LOCATOR)) {
                assert!(tracks.keys().any(|p| is_for(s, Some(p))), "{name}: {s:?}");
            }
        }
    }

    #[test]
    fn changed_by_something_else() {
        let dir = std::env::temp_dir().join(format!("foldertags-test-{}-other", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mut t = FolderTags::load(&dir).unwrap();
        t.set(None, "GENRE", v(&["Jazz"]));
        fs::write(dir.join(FILENAME), "[]").unwrap();
        assert!(t.save().is_err());
        assert_eq!(fs::read_to_string(dir.join(FILENAME)).unwrap(), "[]");
        fs::remove_dir_all(&dir).unwrap();
    }
}
