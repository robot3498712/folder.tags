# foldertags

Shows the tags of an album folder and edits its `folder.tags`. Never writes to audio files.
Format of the file: [manual](../MANUAL.md), [specification](../spec/folder.tags-1.0.md).

![Window](screenshot.png)

- `foldertags-gui.exe [folder]`: window. Drop an album folder on it, type, save (Ctrl+S).
- `foldertags.exe <folder> ...`: shows the tags in the terminal, can't edit yet.

**[Download](https://github.com/robot3498712/folder.tags/releases)** for Windows, Linux and macOS, or [build it](#build) yourself.

## Behaviour

- Grey is the value in the files, a coloured field is missing or differs between tracks. Typed text overrides it, deleting the text goes back.
- Several genres: `Jazz; Funk`. Keywords: separated by commas, for the whole album.
- "leave empty" writes `[]`: the value in the files is wrong, the right one isn't known.
- Tags the window doesn't show, such as `LABEL`, stay in the file.
- With no corrections left, saving removes the file.
- A `folder.tags` with a mistake is reported and never overwritten. Neither is one that was changed by something else since it was read.
- `folder.tags` files above or below the folder that also apply are listed, not edited.

## Copying and Discogs

- Folder, path and file names can be selected, or copied with a right click. In a field, Ctrl+C or right click also copies a grey value from the files, as a whole.
- The search text at the top is made from the folder's name (`src/search.rs`), or the tags if the name doesn't tell. Artist and album typed below replace it, until the text itself is edited. Enter or the button opens the search in the browser.
- Tried with a library of 11,500 albums: 96% of the folder names could be split into artist and album.

## Player

- Play button per track, below the list play/pause, stop and a seek bar. One track at a time, no playlist, no volume.
- Plays MP3, FLAC, M4A/MP4, Ogg Vorbis, WAV and AIFF. Not MPC, WMA, Opus. APE and WavPack: don't count on it.
- A thread reads 3 seconds ahead, because single reads from a network drive can take 0.1 s.
- The file is closed at the end, on stop, and when another album is opened.

## Build

Needs a recent [Rust](https://rustup.rs) (made with 1.101) and:

| | |
|---|---|
| Windows | Visual Studio Build Tools with "Desktop development with C++" |
| Linux (Debian, Ubuntu) | `sudo apt install build-essential pkg-config libasound2-dev libwayland-dev libxkbcommon-dev` |
| macOS | `xcode-select --install` |

```sh
cd foldertags
cargo build --release
```

The programs are then in `target/release`, `foldertags-gui` and `foldertags`. Each is a single file that runs on its own. Close the window before building again.

Used on Windows so far. On Linux and macOS it builds and passes its tests, but nobody has tried the window there yet. The [build recipe for GitHub Actions](../.github/workflows/build.yml) makes the downloads.

`cargo test` works on made-up albums in the temp folder. `cargo test -- --include-ignored` also tests the player on the sound device, without a sound.

## Code

- `src/lib.rs`: reads the tags, with `lofty`: MP3, MP2, FLAC, Ogg Vorbis, Opus, Speex, M4A/MP4, AAC, APE, MPC, WavPack, WAV, AIFF, DSF, DFF. WMA, RealAudio, TTA, TAK, OFR, SHN, MKA, AC3 and DTS are listed without tags.
- `src/sidecar.rs`: reads, changes and writes `folder.tags`. `tests/cases.json` has test files that suit other programs too
- `src/search.rs`: folder name to search text
- `src/bin/gui/main.rs`: the window (`egui`)
- `src/bin/gui/player.rs`: the player (`rodio`)
- `examples/names.rs`: tries the folder name parser on a list of real names
