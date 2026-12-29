//! Makes a search text from an album folder's name, such as
//! "Artist -1977- Album [V0-1996-SHL2077]", "Artist - Album (1984) [FLAC]" or "VA -2000- Album/CD1".

use std::path::Path;

/// (artist, album); the artist is empty for compilations. None: the name doesn't tell.
pub fn from_folder(dir: &Path) -> Option<(String, String)> {
    let own = name(dir);
    let above = dir.parent().filter(|d| !name(d).is_empty());
    if is_disc(&own) {
        return above.and_then(from_folder);
    }
    // "Artist -1999- Album/bonus disk": the folder above knows better
    scene(&own)
        .or_else(|| with_year(&own))
        .or_else(|| below_artist(&own, &name(above?)))
        .or_else(|| with_year(&name(above?)))
        .or_else(|| with_dash(&own))
}

/// The bare name, when nothing else is known.
pub fn plain(dir: &Path) -> String {
    let own = name(dir);
    match dir.parent() {
        Some(d) if is_disc(&own) && !name(d).is_empty() => plain(d),
        _ => {
            let s = clean(&own);
            strip_end(&leading_year(&s).unwrap_or(s))
        }
    }
}

fn name(d: &Path) -> String {
    d.file_name().map(|n| n.to_string_lossy().replace(['\u{2013}', '\u{2014}'], "-").replace('\u{200e}', "")).unwrap_or_default()
}

pub fn discogs(text: &str) -> String {
    let mut q = String::new();
    for b in text.trim().bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => q.push(b as char),
            b' ' => q.push('+'),
            _ => q += &format!("%{b:02X}"),
        }
    }
    format!("https://www.discogs.com/search/?q={q}&type=all")
}

/// Artist_Name-Album_Name-(CATALOGUE)-WEB-2009-GROUP
fn scene(name: &str) -> Option<(String, String)> {
    if name.trim().contains(' ') || !name.contains('-') {
        return None;
    }
    let mut parts: Vec<&str> = name.split('-').collect();
    let year = parts.iter().rposition(|p| is_year(p) && p.len() == 4).filter(|&i| i > 1)?;
    parts.truncate(year);
    let medium = |p: &str| p.is_empty() || p.starts_with('(') || (p.len() < 6 && ["WEB", "CD", "VINYL", "EP", "LP", "PROMO", "SAT", "VLS", "CDM", "CDS"].iter().any(|m| p.to_uppercase().ends_with(m)));
    while parts.len() > 2 && (medium(parts[parts.len() - 1]) || parts[parts.len() - 1].chars().all(|c| c.is_ascii_digit())) {
        parts.pop();
    }
    finish(&clean(&parts[0].replace('_', " ")), &clean(&parts[1..].join("-").replace('_', " ")))
}

/// Artist -1977- Album | Artist - 1977 - Album | Artist (1977) Album
fn with_year(name: &str) -> Option<(String, String)> {
    let mut s = clean(name);
    if !s.contains('-') && let Some((a, rest)) = name.split_once('(') && let Some((y, b)) = rest.split_once(')') && is_year(y) && !b.trim().is_empty() && !b.trim_start().starts_with(['[', '{', '(']) {
        s = format!("{a}-{y}-{}", clean(b));
    }
    let parts: Vec<&str> = s.split('-').collect();
    let i = (1..parts.len()).find(|&i| is_year(parts[i]))?;
    let rest = &parts[i + 1..];
    // skips the second year of -1968-1975-, but the album may be called 1975
    let skip = rest.iter().position(|p| !is_year(p) && !p.trim().is_empty()).unwrap_or(rest.len().saturating_sub(1));
    finish(&parts[..i].join("-"), &rest[skip.min(rest.len())..].join("-"))
}

/// Artist/1977 - Album | Artist/[1977] Album
fn below_artist(own: &str, above: &str) -> Option<(String, String)> {
    let album = leading_year(own)?;
    let artist = with_year(above).or_else(|| with_dash(above)).map_or_else(|| tidy(&clean(above)), |a| a.0);
    if artist.chars().count() < 2 || with_dash(&album).is_some() {
        return None; // M/1977 - Artist - Album
    }
    finish(&artist, &clean(&album))
}

/// what follows "1977 - ", "[1977] " or "(1977) "
fn leading_year(name: &str) -> Option<String> {
    let s = name.trim().trim_start_matches(['[', '(']);
    let year = s.get(..4).filter(|y| is_year(y))?;
    let rest = s[year.len()..].trim_start();
    let rest = rest.strip_prefix([']', ')', '-'])?.trim_start_matches([' ', '-']);
    (!rest.is_empty()).then(|| rest.into())
}

/// Artist - Album | Artist - (1971) Album
fn with_dash(name: &str) -> Option<(String, String)> {
    let s = clean(name);
    let (artist, album) = s.split_once(" - ")?;
    if is_year(artist) {
        return with_dash(album); // 2001 - Artist - Album
    }
    finish(artist, album)
}

fn finish(artist: &str, album: &str) -> Option<(String, String)> {
    let (artist, album) = (tidy(artist), strip_end(album));
    if album.is_empty() {
        return None;
    }
    let various = ["va", "v.a.", "v.a", "v/a", "various", "various artists"].contains(&artist.to_lowercase().as_str());
    Some((if various { String::new() } else { artist }, album))
}

/// without [..], {..} and (..), as they hold formats, years and catalogue numbers
fn clean(name: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in name.chars() {
        match c {
            '[' | '{' | '(' => depth += 1,
            ']' | '}' | ')' => depth = (depth - 1).max(0),
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    if tidy(&out).is_empty() {
        out = name.into();
    }
    if !out.trim().contains(' ') && out.contains('_') {
        // Artist_Name-Album_Name-WEB-2009
        out = out.replace('-', " - ").replace('_', " ");
    }
    out
}

/// without "FLAC", "V0", "CD1", "- Disc 2" and "- 1977" at the end
fn strip_end(s: &str) -> String {
    let mut s = tidy(s);
    loop {
        let words: Vec<&str> = s.split(' ').collect();
        let n = words.len();
        let year_after = n > 1 && words[n - 1].strip_prefix('-').is_some_and(|w| is_year(w.trim_end_matches('-')));
        let format = ["flac", "mp3", "v0", "v2", "320", "256", "web", "vinyl", "ape"].contains(&words[n - 1].to_lowercase().as_str());
        let cut = if n > 1 && (format || year_after || is_disc(words[n - 1])) {
            1
        } else if n > 2 && (is_disc(&words[n - 2..].join(" ")) || words[n - 2] == "-" && is_year(words[n - 1])) {
            2
        } else {
            return s;
        };
        s = tidy(&words[..n - cut].join(" "));
    }
}

fn tidy(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").trim_matches(|c: char| c == '-' || c == ',' || c.is_whitespace()).into()
}

/// 1977, 197x, 1968/69
fn is_year(s: &str) -> bool {
    let s = s.trim();
    (s.starts_with("19") || s.starts_with("20"))
        && (4..=9).contains(&s.len())
        && s.chars().all(|c| c.is_ascii_digit() || "?xX/,. ".contains(c))
}

/// CD1, d1, Disc 02, Side A, CD 2 - Live At ...
fn is_disc(s: &str) -> bool {
    let s = s.trim().to_lowercase();
    ["cd", "disc", "disk", "side", "lp", "d"].iter().any(|w| {
        let Some(rest) = s.strip_prefix(w) else { return false };
        let r = rest.trim_start_matches([' ', '-', '_', '.', '#']);
        let n: String = r.chars().take_while(|c| c.is_alphanumeric()).collect();
        let number = (1..=2).contains(&n.len()) && n.chars().all(|c| c.is_ascii_digit());
        // not "Disco", "Sides", "D A F"
        let word = r.len() < rest.len() && *w != "d" && ["a", "b", "c", "d", "one", "two", "three", "four"].contains(&n.as_str());
        number || word
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_names() {
        for (dir, artist, album) in [
            ("A/Areski Belkacem & Brigitte Fontaine -1977- Vous et Nous [V0-1996-SHL2077]", "Areski Belkacem & Brigitte Fontaine", "Vous et Nous"),
            ("M/Manuel Göttsching - E2-E4 (1984) [FLAC]", "Manuel Göttsching", "E2-E4"),
            ("C/CMU - (1971) Open Spaces", "CMU", "Open Spaces"),
            ("V/VA -2000- Disco Spectrum 2 [V0-BBE]/CD1", "", "Disco Spectrum 2"),
            ("#/3,3 -1975- 3,3 [V0-2007-PCD-18516.7-Deluxe]/Disc 1 - Archives", "3,3", "3,3"),
            ("H/Harvey Danger -2005- Little By Little [V0-Bonus]/Little by Little bonus disk", "Harvey Danger", "Little By Little"),
            ("V/VA -1999- Cool [FLAC]/Various - 1999 - Cool Breezin' - Disc 1 [FLAC]", "", "Cool Breezin'"),
            ("X/Peter Thomas Sound Orchester - Film Musik [256]/CD 1", "Peter Thomas Sound Orchester", "Film Musik"),
            ("X/A -1968-1975- B", "A", "B"),
            ("X/Jay-Z -1996- Reasonable Doubt", "Jay-Z", "Reasonable Doubt"),
            ("X/Hot Blood -1977- Dracula Disco", "Hot Blood", "Dracula Disco"),
            ("X/Neil Young - Decade - 1977 V0/CD1", "Neil Young", "Decade"),
            ("X/Emiliana Torrini (2008) Me And Armini", "Emiliana Torrini", "Me And Armini"),
            ("X/Haddaway \u{2013}1992- What is Love [FLAC]", "Haddaway", "What is Love"),
            ("X/Dynammo -2014- 1980 [V0-WEB]", "Dynammo", "1980"),
            ("G/Goblin/[1977] La Via Della Droga", "Goblin", "La Via Della Droga"),
            ("B/Bob Dylan -2010- Mono [FLAC]/1966 - Blonde On Blonde/Disc 1", "Bob Dylan", "Blonde On Blonde"),
            ("V/VA-Dimitri_From_Paris_Presents_Nightdubbin-(BBE121CDG)-WEB-2009-320", "", "Dimitri From Paris Presents Nightdubbin"),
            ("D/Domu-One_Offs_And_B-Sides-(TRUDD196)-WEB-2009-USR", "Domu", "One Offs And B-Sides"),
            ("K/Andrzej Korzyński -2023- Diabeł (1972) [FLAC-WEB-FKR]", "Andrzej Korzyński", "Diabeł"),
            ("X/2001 - Présence Humaine - Album", "Présence Humaine", "Album"),
        ] {
            assert_eq!(from_folder(Path::new(dir)), Some((artist.into(), album.into())), "{dir}");
        }
        for dir in ["Music/M", "Music/LiLiPUT (2001) [FLAC]/CD 2", "x/Film Musik"] {
            assert_eq!(from_folder(Path::new(dir)), None, "{dir}");
        }
        assert_eq!(plain(Path::new("Music/LiLiPUT (2001) [FLAC]/CD 2")), "LiLiPUT");
        assert_eq!(plain(Path::new("#/2001 - Présence Humaine")), "Présence Humaine");
    }

    #[test]
    fn address() {
        assert_eq!(discogs(" Göttsching E2-E4 & x"), "https://www.discogs.com/search/?q=G%C3%B6ttsching+E2-E4+%26+x&type=all");
    }
}
