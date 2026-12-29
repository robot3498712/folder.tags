# folder.tags

Correct or add music tags **without changing the audio files**. A small text file named `folder.tags`, next to the music, says what is different:

```json
[
  { "GENRE": ["Jazz", "Funk"], "YEAR": "1971", "KEYWORDS": "psychedelic, hammond, late night" },
  { "@": "CD2/03 - Encore.flac", "GENRE": "Live" }
]
```

The first entry is for the whole folder and everything below it, the second for one track. Tags that aren't mentioned keep the value from the audio file. Delete the file, and everything is as before.

It helps where files can't or shouldn't be changed: read-only libraries, seeded torrents, archives with checksums.

![The foldertags app](foldertags/screenshot.png)

**[Download the app](https://github.com/robot3498712/folder.tags/releases)** for Windows, Linux or macOS. For the server see [gonic patches](gonic).

## What is here

| | |
|---|---|
| [Manual](MANUAL.md) | how to write and use a `folder.tags` file |
| [Specification 1.0](spec/folder.tags-1.0.md) | the exact rules, for programs that read or write it. With a [JSON Schema](spec/folder.tags.schema.json) and [test cases](foldertags/tests/cases.json) |
| [Examples](examples) | files to copy from |
| [foldertags](foldertags) | app for Windows, Linux and macOS: shows an album's tags and what is missing, edits `folder.tags` |
| [foo_folder_tags](foo_folder_tags) | component for foobar2000: shows the tags of `folder.tags` as if they were in the audio files |
| [gonic patches](gonic) | make the music server [gonic](https://github.com/sentriz/gonic) use `folder.tags`, and find albums by keyword |

## Status

The format is new: version 1.0 of the specification, **subject to change**. Changes are listed in the [changelog](CHANGELOG.md).

| Program | Support |
|---|---|
| [gonic](https://github.com/sentriz/gonic) | with the [patches](gonic). Not part of the official gonic |
| [foldertags](foldertags) | reads and writes it. The window edits, the terminal program only shows tags |
| [foosonic](https://github.com/robot3498712/foosonic) 0.4.3 or later | needs no support of its own: it shows what gonic makes of it, and `-s` finds albums by keyword |
| foobar2000 2.0 or later | with the component [foo_folder_tags](foo_folder_tags). Reads it, and opens the app for editing. New: [test version to download](https://github.com/robot3498712/folder.tags/releases/tag/foo_folder_tags-0.1.0) |

## Credit

The syntax is that of **m-TAGS** by luigimercurio, known from the foobar2000 component [foo_tags](https://www.foobar2000.org/components/view/foo_tags) ([m-tags.org](https://www.m-tags.org/)): a JSON list of tag sets, with `@` for the audio file. The idea of keeping tags in a text file next to the music comes from there too.

The rules differ, so `folder.tags` is not m-TAGS. The [specification](spec/folder.tags-1.0.md#differences-from-m-tags) lists the differences. This project is not connected with m-TAGS, foobar2000 or gonic.

## License

[GPL-3.0](LICENSE), like gonic, which the patches are based on.
