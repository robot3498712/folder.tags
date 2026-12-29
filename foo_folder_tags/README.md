# foo_folder_tags

Component for foobar2000 2.0 or later, 32-bit and 64-bit. foobar2000 shows the tags of a `folder.tags` file as if they were in the audio files: in columns, search, sorting and the library. The audio files are not changed.

## Install

[Download `foo_folder_tags.fb2k-component`](https://github.com/robot3498712/folder.tags/releases/tag/foo_folder_tags-0.1.0), open it with foobar2000 and restart it. It is active right away. The switch is under **Preferences > Tools > Track Info Filters**.

Tracks that foobar2000 already knows keep their old tags until they are read again: select them and choose **folder.tags > Reload** in the right-click menu.

## Use

- **Reload**: reads the selected tracks again. Needed after adding, changing or deleting a `folder.tags` file, because foobar2000 only notices changed audio files.
- **Edit folder.tags**: opens the album in the foldertags app, and reloads the selected tracks when the app is closed. Set the path of `foldertags-gui.exe` once under **Preferences > Advanced > Tools > folder.tags**.
- `KEYWORDS` can be searched like any tag: `keywords HAS hammond`.
- Properties shows the file that was used, as `folder.tags`.
- Mistakes in a file are listed in the console (**View > Console**). A file with a mistake is ignored as a whole.

A `folder.tags` file directly in a drive, share or Media Library folder is ignored, as the specification says.

## Writing tags is blocked

foobar2000 would write the values from `folder.tags` into the audio files when tags are edited. So for tracks covered by a `folder.tags` file, even one with a mistake, it can't write or remove any tags, ReplayGain included. Other tracks are not affected. After deleting a `folder.tags` file, choose Reload to edit the tags again.

## With m-TAGS (foo_tags)

foo_tags opens every `*.tags` file and would list the entries of `folder.tags` as tracks. This component takes files with exactly that name first and reports no tracks. Other `.tags` files still belong to foo_tags. If such tracks do appear, move "folder.tags" to the top under **Preferences > Playback > Decoding**.

## Build

Needs the Visual Studio 2022 Build Tools (C++, Windows SDK 10.0.22621) and the [foobar2000 SDK](https://www.foobar2000.org/SDK), version 2026-12-03, unpacked into `sdk`. Then run `build.ps1`. It builds both versions, runs the shared test cases, and packs `build/foo_folder_tags.fb2k-component`.
