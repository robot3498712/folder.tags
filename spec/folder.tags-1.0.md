# folder.tags specification

Version 1.0, 2026-12-29. The format is new and **subject to change**, see [Versions](#versions).

"Must", "should" and "may" are meant as in [RFC 2119](https://www.rfc-editor.org/rfc/rfc2119). A *reader* is a program that uses the file, such as a music server. A *writer* is one that creates or edits it.

## Purpose

A `folder.tags` file overrides the tags embedded in audio files, for a folder and everything below it. The audio files are not changed. Readers and writers must not write its values into them unless the user asks for exactly that.

## File

- The name is `folder.tags`, all lowercase. Readers must match it exactly.
- The content is JSON ([RFC 8259](https://www.rfc-editor.org/rfc/rfc8259)) in UTF-8. Readers must accept a byte order mark at the start, writers should not write one.
- The top level is an array of objects, the *entries*. An empty array is valid and changes nothing.

```json
[
  { "GENRE": ["Jazz", "Funk"], "YEAR": "1971" },
  { "@": "CD2/03 - Encore.flac", "GENRE": "Live" }
]
```

## Entries

An entry without `@` is a *folder entry*. It applies to every track in the folder and below it, at any depth.

An entry with `@` is a *track entry*. It applies to one track. `@` is a string with the path of the audio file, relative to the folder that contains the `folder.tags` file:

- `/` separates folders, on every system. A `\` is an ordinary character.
- Empty parts, `.` and `..` are resolved first: `./CD1//a.flac` is `CD1/a.flac`.
- The path must not be absolute, empty, the folder itself, or lead outside the folder.
- It is compared exactly, including upper and lower case.
- A path without a track is not a mistake. Readers should report it, and must not add a track because of it.

Several entries may have the same target. If they set the same tag, the later entry wins. Nothing else carries over from one entry to another.

## Tags

Every other name in an entry is a tag.

- Upper and lower case doesn't matter. Spaces at the start and end are ignored.
- Some names mean the same tag. Readers must know these:

  | Tag | Also |
  |---|---|
  | `ALBUMARTIST` | `ALBUM_ARTIST` |
  | `DATE` | `YEAR`, `RELEASEDATE` |
  | `DISCNUMBER` | `DISC`, `DISK`, `DISC_NUMBER` |
  | `DISCSUBTITLE` | `DISC_SUBTITLE`, `SETSUBTITLE` |
  | `ORIGINALDATE` | `ORIGINAL_DATE`, `ORIGINAL_YEAR` |
  | `RELEASETYPE` | `RELEASE_TYPE` |
  | `TRACKNUMBER` | `TRACK`, `TRACKNUM`, `TRACK_NUMBER` |

  They may know more, such as the names used inside audio files (`TPE2`, `TCON`). Writers should not use those.
- An entry must not contain the same tag twice, not even under two names (`DATE` and `YEAR`).
- Any tag is allowed. Readers ignore those they have no use for. Writers must keep those they don't know.
- Names that start with `@` are reserved for later versions. Readers must ignore those they don't know.

Common tags are `ALBUM`, `ALBUMARTIST`, `ARTIST`, `TITLE`, `GENRE`, `DATE`, `TRACKNUMBER`, `DISCNUMBER`, `LABEL`, `COMPOSER` and `KEYWORDS`. The names follow the usual ones of Vorbis comments and [MusicBrainz Picard](https://picard-docs.musicbrainz.org/en/latest/appendices/tag_mapping.html).

### KEYWORDS

Words or phrases to find an album by. They are separated by commas, and belong in a folder entry. Case, spaces around a keyword and repeated keywords don't matter. With several values, each is split at its commas. Readers should not show them as genres.

```json
[ { "KEYWORDS": "psychedelic, hammond, late night" } ]
```

## Values

- A value is a string or an array of strings. An array holds several values of the tag.
- Numbers, `true`, `false`, `null` and nested arrays or objects are mistakes. A year is `"1971"`.
- Spaces at the start and end are removed. Strings that are then empty are dropped.
- If no value is left (`[]` or `""`), the tag is *cleared*: the embedded value is ignored, as if the audio file didn't have the tag.
- Values are not split. `"Jazz, Funk"` is one genre. `KEYWORDS` is the only exception.

## Which value counts

For each track, starting from its embedded tags:

1. Apply the folder entries of all `folder.tags` files that cover the track, from the outermost folder to the nearest.
2. Apply the track entries for it, in the same order.

Each step replaces the values of the tags it mentions and leaves all others alone. So for every tag on its own: track entry, then nearest folder, then folders further up, then the audio file. A track entry wins even over a folder entry in a nearer folder.

A reader that takes album data (title, artist, genre, year, ...) from one of the tracks must leave out step 2 for it. An exception for one track doesn't change the album.

A reader that manages a library should ignore a `folder.tags` file directly in the library's main folder.

### Tags that contradict an override

Audio files may contain related tags that would hide or contradict the new value. Overriding or clearing a tag in the left column removes the ones on the right, unless the same entry sets them:

| Override | Removes |
|---|---|
| `GENRE` | `GENRES` |
| `DATE` | `ORIGINALDATE` |
| `ARTIST` | `ARTISTS`, `ARTIST_CREDIT`, `ARTISTS_CREDIT`, `MUSICBRAINZ_ARTISTID` |
| `ARTISTS` | `ARTISTS_CREDIT`, `MUSICBRAINZ_ARTISTID` |

The last two rows apply in the same way to `ALBUMARTIST`, `COMPOSER`, `REMIXER`, `LYRICIST`, `CONDUCTOR`, `PRODUCER` and `ARRANGER`. This only matters to readers that use the tags on the right.

## Mistakes

A file that breaks a rule above is treated as if it didn't exist, as a whole. Readers must not lose or hide tracks because of it, and should report the file and the reason. Writers must not overwrite it without asking.

JSON allows the exact same name twice in an object, but leaves the result open. Writers must not do that. Readers may accept it.

## Changes

Adding, editing or deleting a `folder.tags` file should take effect like a changed audio file, for example with the next scan. Dates of the audio files are not enough to notice it. After deleting it, the embedded tags count again.

## Differences from m-TAGS

The syntax is that of m-TAGS by luigimercurio ([foo_tags](https://www.foobar2000.org/components/view/foo_tags), [m-tags.org](https://www.m-tags.org/)). The rules are not:

| | m-TAGS | folder.tags |
|---|---|---|
| Embedded tags | ignored, the file has all tags | count wherever the file says nothing |
| Tag missing in an entry | value of the previous entry | value of the folder, or the audio file |
| Entry without `@` | has no meaning | applies to the folder and everything below |
| `@` | any media source, also absolute paths and URLs | a file in the folder or below |
| Track list | made by the file | made by the audio files, the file adds none |

So a `folder.tags` file is not useful as an m-TAGS file: tracks would lack every tag that isn't mentioned. In the other direction, an m-TAGS file that has relative paths and spells out every tag in every entry can be read as `folder.tags`.

## Versions

The file has no version number. This document does: small additions raise the second number, changes that alter the meaning of existing files the first. All changes are listed in the [changelog](../CHANGELOG.md).

## Tools for implementers

- [`cases.json`](../foldertags/tests/cases.json): files with the expected result, for a reader's tests. `folder` and `tracks` have the merged entries with the names from the left column above. Cases without them must be refused.
- [`folder.tags.schema.json`](folder.tags.schema.json): JSON Schema, for editors. It can't find everything, such as `DATE` and `YEAR` in one entry.
