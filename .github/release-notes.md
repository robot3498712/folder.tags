Shows the tags of an album folder and edits its `folder.tags`. Never writes to audio files. [How to use it](https://github.com/robot3498712/folder.tags/tree/main/foldertags)

Unpack and start `foldertags-gui`. No installation.

- **Windows:** the program isn't signed, so Windows may warn about it. "More info" and "Run anyway" starts it.
- **Linux:** built on Ubuntu 24.04, older systems may refuse it. Sound needs ALSA (`libasound2`).
- **macOS:** for Apple chips. It isn't signed either: run `xattr -d com.apple.quarantine foldertags*` in the folder first.

Used on Windows so far. The Linux and macOS programs pass their automatic tests, but nobody has tried the window there yet. Reports are welcome.
