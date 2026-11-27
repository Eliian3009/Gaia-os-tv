import os
from pathlib import Path

ROOT = Path(r"C:\GAIA-TV\gaia-native")
OUT = Path(r"C:\Users\sangoku\Desktop\gaia tv neome.txt")

EXTS = {".rs", ".java", ".xml", ".gradle", ".toml", ".ps1", ".md", ".json"}
IGNORE_DIRS = {"target", ".git", ".gradle", "build", ".idea", "tools"}

collected = []
for dirpath, dirnames, filenames in os.walk(ROOT):
    dirnames[:] = [d for d in dirnames if d not in IGNORE_DIRS]
    for fn in sorted(filenames):
        ext = Path(fn).suffix.lower()
        if ext in EXTS or fn in {"Cargo.lock", "gradlew"}:
            fp = Path(dirpath) / fn
            if fp.stat().st_size > 1_500_000:
                continue
            try:
                content = fp.read_text(encoding="utf-8", errors="replace")
                rel = fp.relative_to(ROOT)
                collected.append((str(rel), content))
            except Exception as e:
                pass

with open(OUT, "w", encoding="utf-8") as f:
    f.write(f"=== GAIA-TV OS CONSOLIDATED SOURCE CODE ARCHIVE ===\n")
    f.write(f"Total Files: {len(collected)}\n\n")
    for rel_path, content in collected:
        f.write(f"\n{'='*70}\n")
        f.write(f"FILE: {rel_path}\n")
        f.write(f"{'='*70}\n\n")
        f.write(content)
        f.write("\n")

print(f"Exported {len(collected)} files to {OUT}")
