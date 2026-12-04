"""Builds assets/icons/lucide.txt: 1000 distinct Lucide icons, one per line as `name<TAB>svg`.

Usage: python dev/make_pack.py <lucide-static package folder>
(npm pack lucide-static, then extract: the folder holds icons/*.svg and LICENSE.)

Distinct = different drawings: Lucide ships aliases (the same drawing under several names); only
the first name of each drawing is kept. The 1000 are spread evenly over the whole set by name, so
every kind of icon is in, not only the first letters of the alphabet.
"""

import pathlib
import re
import shutil
import sys

COUNT = 1000


def minify(svg: str) -> str:
    svg = re.sub(r"<!--.*?-->", "", svg, flags=re.S)
    svg = re.sub(r'\s+class="[^"]*"', "", svg)
    svg = re.sub(r"\s+", " ", svg).strip()
    return svg.replace("> <", "><").replace(" />", "/>").replace(" >", ">")


def body(svg: str) -> str:
    """The drawing alone (what is between the root tags), to find aliases."""
    return svg[svg.index(">") + 1 :]


def main() -> None:
    package = pathlib.Path(sys.argv[1])
    root = pathlib.Path(__file__).resolve().parent.parent
    seen, distinct = set(), []
    for file in sorted((package / "icons").glob("*.svg")):
        svg = minify(file.read_text(encoding="utf-8"))
        key = body(svg)
        if key in seen:
            continue
        seen.add(key)
        distinct.append((file.stem, svg))
    if len(distinct) < COUNT:
        sys.exit(f"only {len(distinct)} distinct icons")
    step = len(distinct) / COUNT
    picked = [distinct[int(i * step)] for i in range(COUNT)]
    assert len({body(svg) for _, svg in picked}) == COUNT
    out = root / "assets" / "icons"
    out.mkdir(parents=True, exist_ok=True)
    (out / "lucide.txt").write_text("".join(f"{name}\t{svg}\n" for name, svg in picked), encoding="utf-8", newline="\n")
    shutil.copy(package / "LICENSE", out / "LICENSE-lucide.txt")
    size = (out / "lucide.txt").stat().st_size
    print(f"{len(distinct)} distinct of {len(list((package / 'icons').glob('*.svg')))} files; wrote {COUNT} icons, {size} bytes")


if __name__ == "__main__":
    main()
