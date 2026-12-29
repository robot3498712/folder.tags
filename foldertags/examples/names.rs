//! Checks the folder name parser against real names: compares its result with the tags.
//! Input: lines of folder<TAB>album artist<TAB>album. Usage: cargo run --example names -- names.tsv
use foldertags::search;
use std::collections::HashSet;
fn words(s: &str) -> HashSet<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 1).map(String::from).collect()
}
fn main() {
    let text = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    for l in text.lines() {
        let p: Vec<&str> = l.split('\t').collect();
        let r = search::from_folder(std::path::Path::new(p[0]));
        let (kind, q) = match &r { Some((a, b)) => ("parsed", format!("{a} | {b}")), None => ("plain", search::plain(std::path::Path::new(p[0]))) };
        let (w, t) = (words(&q), words(&format!("{} {}", p[1], p[2])));
        let common = w.intersection(&t).count();
        let _ = &search::discogs(&q);
        println!("{kind}\t{}\t{q}\t{}", if common == 0 { "none" } else if common * 2 < w.len() { "few" } else { "good" }, p[0]);
    }
}
