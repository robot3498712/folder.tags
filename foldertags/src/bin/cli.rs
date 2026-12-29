use foldertags::{ALBUM_FIELDS, Summary, read_album};
use std::{path::Path, process::ExitCode, time::Instant};

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: foldertags <album folder> ...");
        return ExitCode::from(2);
    }
    let mut ok = true;
    for a in args {
        let start = Instant::now();
        let album = match read_album(Path::new(&a)) {
            Ok(x) => x,
            Err(e) => {
                eprintln!("{}: {e}", Path::new(&a).display());
                ok = false;
                continue;
            }
        };
        println!("{}  ({} tracks, {} ms)", album.dir.display(), album.tracks.len(), start.elapsed().as_millis());
        for (i, (name, _)) in ALBUM_FIELDS.iter().enumerate() {
            let v = match album.summary(i) {
                Summary::Missing => "-- missing --".into(),
                Summary::Same(v) => v,
                Summary::Mixed(v) => format!("-- {} different -- {}", v.len(), v.join(" | ")),
            };
            println!("  {name:13} {v}");
        }
        for s in &album.sidecars {
            println!("  {:13} {}", "folder.tags", s.display());
        }
        for t in &album.tracks {
            match &t.error {
                Some(e) => println!("    {}  !! {e}", t.path),
                None => println!("    {}  [{}] {} - {}", t.path, t.number, t.artist, t.title),
            }
        }
    }
    if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
