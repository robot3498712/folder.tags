"""Prints the licences of the libraries that are built into foldertags. Run in foldertags/."""
import json, pathlib, subprocess

NAMES = ("license", "licence", "copying", "notice", "unlicense", "ofl", "ufl")
meta = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked"], capture_output=True, check=True).stdout)
packages = sorted((p for p in meta["packages"] if p["source"]), key=lambda p: p["name"])
texts = {}
print("foldertags is made with these libraries. Not every one is part of every system's program.\n")
for p in packages:
    print(f"{p['name']} {p['version']}: {p['license']}, https://crates.io/crates/{p['name']}")
    folder = pathlib.Path(p["manifest_path"]).parent
    for f in sorted([*folder.glob("*"), *folder.glob("fonts/*.txt")]):
        if f.is_file() and (f.name.lower().startswith(NAMES) or f.parent.name == "fonts"):
            texts.setdefault(f.read_text("utf-8", "replace").strip(), []).append(p["name"])
for text, names in texts.items():
    print("\n" + "=" * 80 + "\n" + ", ".join(dict.fromkeys(names)) + "\n\n" + text)
