"""Build an unpacked Chromium extension archive from the reviewed Veyl files."""
import argparse
import json
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

ROOT = Path(__file__).resolve().parents[1]
FILES = ("manifest.json", "background.js", "bootstrap.js", "controller.js",
         "popup.html", "popup.js")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    source = ROOT / "browser-extension"
    contents = {name: (source / name).read_bytes() for name in FILES}
    version = json.loads(contents["manifest.json"])["version"]
    with ZipFile(args.output, "x") as archive:
        for name, data in contents.items():
            entry = ZipInfo(name)
            entry.external_attr = 0o100644 << 16
            archive.writestr(entry, data, compress_type=ZIP_DEFLATED)
    with ZipFile(args.output) as archive:
        if archive.namelist() != list(FILES) or any(
            archive.read(name) != contents[name] for name in FILES
        ):
            raise SystemExit("Companion verification failed")
    print(f"Verified Veyl Goal Companion {version} at {args.output}")


if __name__ == "__main__":
    main()
