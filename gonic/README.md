# gonic patches

For [gonic](https://github.com/sentriz/gonic) `master` at `63b9ac1` (2026-12-26, reports `v0.23.0`). They are not part of the official gonic, please don't report problems with them there.

| Patch | What it does |
|---|---|
| `1-folder-tags.patch` | Reads `folder.tags` files during the scan. |
| `2-keywords.patch` | Search finds albums by their `KEYWORDS` tag. Goes on top of 1. |
| `3-unknown-genre.patch` | Optional: albums without a genre are listed under "Unknown Genre", as in older versions of gonic. |
| `keywords-only.patch` | Instead of 1 and 2: keywords from the audio files only, no `folder.tags`. |

## Build

Needs Git and Go (see `go.mod`, a recent Go downloads the right version by itself).

```sh
git clone https://github.com/sentriz/gonic
cd gonic
git checkout 63b9ac1
git apply ../folder.tags/gonic/1-folder-tags.patch
git apply ../folder.tags/gonic/2-keywords.patch
git apply ../folder.tags/gonic/3-unknown-genre.patch   # optional
CGO_ENABLED=0 go build ./cmd/gonic
```

This assumes that both repositories are next to each other. Then use the new `gonic` like the official one.

With a newer gonic the patches may need adjusting: `git apply --3way` helps.

## Good to know

- **Without `folder.tags` files nothing changes.** There's no option to turn on.
- **Changes are found by a normal scan:** new, edited and deleted files, also in a folder further up. Only the tracks concerned are read again.
- **Keywords that are already in audio files** are found after a full scan. Those in `folder.tags` files need only a normal one.
- **Search:** `search2` and `search3` return albums whose keyword matches, in the same way as titles. The responses look as before, keywords aren't shown.
- **Database:** patch 1 adds a column, patch 2 a table. The official gonic can still open the database.
- **Tests:** with patch 3, `TestFolderTagsGenres/clear` fails. That's expected: a cleared genre becomes "Unknown Genre".
