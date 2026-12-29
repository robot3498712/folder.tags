# Manual

How to write and use a `folder.tags` file. For the exact rules see the [specification](spec/folder.tags-1.0.md).

It needs a program that supports it, such as gonic with the [patches](gonic). Others ignore the file.

## Quick start

1. Create a text file named exactly `folder.tags` in the album folder. Lowercase, and not `folder.tags.txt`.
2. Put this in it and save it as UTF-8:

   ```json
   [
     { "GENRE": ["Jazz", "Funk"] }
   ]
   ```

3. Scan the library in gonic. A normal scan is enough.

Or use the [foldertags](foldertags) app: drop the album folder on it, type, save.

To undo it, delete the file and scan again.

## Examples

These are also in [examples](examples).

**Genre and year**

```json
[
  { "GENRE": "Jazz", "YEAR": "1971" }
]
```

**Several discs:** put one file in the folder above `CD1` and `CD2`. It covers both.

**One track is different**

```json
[
  { "GENRE": ["Jazz", "Funk"], "YEAR": "1971" },
  { "@": "CD2/03 - Encore.flac", "GENRE": "Live" }
]
```

`@` is the path to the track, starting from the folder with the `folder.tags` file. Use `/`, also on Windows. The name must match exactly, including upper and lower case.

**Wrong genre, right one not known yet**

```json
[
  { "GENRE": [] }
]
```

`[]` ignores the value in the audio files.

**Correct title and artist**

```json
[
  { "ALBUM": "Soul Music", "ALBUMARTIST": "Special Request" },
  { "@": "01.flac", "TITLE": "Forbidden", "ARTIST": "Special Request" }
]
```

**Keywords to find the album by**

```json
[
  { "KEYWORDS": "psychedelic, Hammond, late night" }
]
```

Separate them with commas. "late night" stays one keyword. Keywords belong to the album, so put them in a folder entry. In gonic, upper or lower case and accents don't matter, and parts of words are found too.

## Rules

- **Where it applies:** the folder and everything below it. In a folder with all albums of an artist it changes every one of them.
- **Not in the top folder:** a file directly in the library's main folder is ignored.
- **What wins:** track entry, then the nearest folder, then folders further up, then the audio file. Each tag is decided separately.
- **Tags you leave out** keep the value from the audio file.
- **Values replace, they don't add.** To add a genre, list the existing ones too.
- **Album genre, year, title and artist** come from folder entries only. A track entry changes just that track.

## Format

- The file is a list `[ ... ]` of entries `{ ... }`.
- Text and numbers go in double quotes: `"1971"`, not `1971`.
- Several values: `["Jazz", "Funk"]`. `"Jazz, Funk"` would be one single genre.
- Commas go between entries and between tags, but not after the last one.
- No comments. A `"` inside a text is written `\"`, a `\` is written `\\`.

## Tags gonic uses

Upper or lower case doesn't matter.

| | Tags |
|---|---|
| Album | `KEYWORDS`, `ALBUM`, `ALBUMARTIST`, `GENRE`, `YEAR` (or `DATE`), `LABEL`, `COMPILATION` (`"1"`), `RELEASETYPE`, `DISCSUBTITLE` |
| Track | `TITLE`, `ARTIST`, `GENRE`, `YEAR`, `TRACKNUMBER`, `DISCNUMBER`, `ISRC`, `LYRICS` |
| People | `COMPOSER`, `REMIXER`, `LYRICIST`, `CONDUCTOR`, `PRODUCER`, `ARRANGER` |

- `YEAR` also replaces the original release date, which gonic would otherwise prefer.
- A new `ARTIST` or `ALBUMARTIST` also drops the old MusicBrainz ID.
- Favourites, ratings, plays and playlists stay, even if you change title or artist.

## foosonic

[foosonic](https://github.com/robot3498712/foosonic) is a client for gonic and foobar2000.

- `-s hammond` also finds albums by keyword (0.4.3 or later). They are listed in their own section between albums and songs.
- Run `-ual` after a scan, so its genre and year filters know the new values. Keywords don't need that.

## foobar2000

With the component [foo_folder_tags](foo_folder_tags), foobar2000 shows the tags as if they were in the audio files. After adding or changing a `folder.tags` file, select the tracks and choose **folder.tags > Reload** in the right-click menu. For covered tracks, foobar2000 can't write tags into the audio files.

## If it doesn't work

| Problem | Check |
|---|---|
| Nothing changes | Name exactly `folder.tags`? Scan finished? Can gonic read the file? |
| gonic is right, foosonic isn't | Run `-ual`. |
| One track doesn't change | Path and spelling in `@`, see gonic's log. |

A mistake in the file never removes tracks. gonic ignores the whole file and uses the original tags until it's fixed.

**Check a file for typing mistakes.** This prints the content if the file is fine, otherwise the line with the mistake:

```sh
python -m json.tool folder.tags
```

**Messages in gonic's log**

- `read ".../folder.tags": ...`: gonic can't read the file or there's a mistake in it. The reason follows.
- `no track for "..."`: no track with that path. The rest of the file still applies.
