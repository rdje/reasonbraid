"""Internal xtask helper: repair known native rustdoc fallbacks, then check targets.

Invoked under the parent xtask's API writer lock. No network access, dependency
source inspection, private-item generation, or arbitrary output paths.
"""

from dataclasses import dataclass, field
from html import unescape
from html.parser import HTMLParser
import os
from pathlib import Path
import re
import stat
import sys
import tomllib
from urllib.parse import unquote, urlsplit


VOID = frozenset("area base br col embed hr img input link meta param source track wbr".split())
EXTERNAL = frozenset(("http", "https", "mailto", "data", "javascript", "tel"))


@dataclass
class Element:
    tag: str
    attrs: dict
    start: int
    body: int
    end_tag: int = 0
    end: int = 0
    parent: object = None
    children: list = field(default_factory=list)

    def descendants(self):
        for child in self.children:
            yield child
            yield from child.descendants()

    def has_class(self, name):
        return name in self.attrs.get("class", "").split()


class Page(HTMLParser):
    def __init__(self, text):
        super().__init__(convert_charrefs=False)
        self.text = text
        self.lines = [0] + [match.end() for match in re.finditer("\n", text)]
        self.elements = []
        self.stack = []
        self.feed(text)
        self.close()

    def character_offset(self):
        line, column = self.getpos()
        return self.lines[line - 1] + column

    def handle_starttag(self, tag, attrs):
        start = self.character_offset()
        node = Element(tag, dict(attrs), start, start + len(self.get_starttag_text()))
        if self.stack:
            node.parent = self.stack[-1]
            node.parent.children.append(node)
        self.elements.append(node)
        if tag not in VOID:
            self.stack.append(node)
        else:
            node.end_tag = node.end = node.body

    def handle_startendtag(self, tag, attrs):
        self.handle_starttag(tag, attrs)
        if tag not in VOID:
            node = self.stack.pop()
            node.end_tag = node.end = node.body

    def handle_endtag(self, tag):
        for index in range(len(self.stack) - 1, -1, -1):
            if self.stack[index].tag == tag:
                node = self.stack[index]
                node.end_tag = self.character_offset()
                node.end = self.text.index(">", node.end_tag) + 1
                del self.stack[index:]
                break


def inspect(path, device, directory=False):
    metadata = path.lstat()
    expected = stat.S_ISDIR if directory else stat.S_ISREG
    if metadata.st_dev != device or not expected(metadata.st_mode):
        raise ValueError(f"unexpected type or volume: {path}")


def checked_tree(root, relative):
    device = root.stat().st_dev
    current = root
    for component in relative.parts:
        current /= component
        inspect(current, device, True)
        if os.path.lexists(current / ".git"):
            raise ValueError(f"nested Git boundary: {current}")
    files = set()
    for directory, directories, names in os.walk(current, followlinks=False):
        parent = Path(directory)
        if ".git" in directories or ".git" in names:
            raise ValueError(f"nested Git boundary: {parent}")
        for name in directories:
            inspect(parent / name, device, True)
        for name in names:
            path = parent / name
            inspect(path, device)
            files.add(path.relative_to(current).as_posix())
    return current, files


def local_target(page, raw, files, planned_index=False):
    """Return a checked local file target, or None for an external/fragment URL."""
    url = urlsplit(raw)
    if url.scheme:
        if url.scheme.lower() not in EXTERNAL:
            raise ValueError(f"unsupported URI {raw!r}")
        return None
    if url.netloc:
        return None
    if not url.path:
        return None
    # mdBook's root 404 page deliberately points at the hosting site's root.
    if page == "404.html" and raw == "/":
        return None
    decoded = unquote(url.path)
    if decoded.startswith("/") or "\\" in decoded or "\x00" in decoded:
        raise ValueError(f"nonportable target {raw!r}")
    parts = page.split("/")[:-1]
    for part in decoded.split("/"):
        if part == "..":
            if not parts:
                raise ValueError(f"target leaves artifact: {raw!r}")
            parts.pop()
        elif part not in ("", "."):
            parts.append(part)
    if decoded.endswith("/"):
        parts.append("index.html")
    target = "/".join(parts)
    if target not in files and not (planned_index and target == "index.html"):
        raise ValueError(f"missing target {raw!r} ({target})")
    return target


def tracing_fallbacks(page):
    """Recognize only pinned native borrowed summaries; preserve their labels."""
    known = {
        ("Instrument", "in_current_span", "super::Span::current()"): "current",
        ("Instrument", "in_current_span", "crate::Span"): "<code>Span</code>",
        ("WithSubscriber", "with_subscriber", "super::Subscriber"): "<code>Subscriber</code>",
        ("WithSubscriber", "with_current_subscriber", "super::Subscriber"): "<code>Subscriber</code>",
        ("WithSubscriber", "with_current_subscriber", "dispatcher#setting-the-default-subscriber"): "default",
    }
    edits = []
    for outer in page.elements:
        if outer.tag != "details" or not outer.has_class("implementors-toggle"):
            continue
        nodes = list(outer.descendants())
        sections = [node for node in nodes if node.tag == "section" and node.has_class("impl")]
        if len(sections) != 1:
            continue
        trait = next((name for name in ("Instrument", "WithSubscriber")
                      if sections[0].attrs.get("id") == f"impl-{name}-for-T"), None)
        headers = [node for node in sections[0].descendants() if node.tag == "h3"]
        if not trait or len(headers) != 1 or any(node.has_class("src") for node in nodes):
            continue
        header = headers[0]
        if unescape(page.text[header.body:header.end_tag]) != f"impl<T> {trait} for T":
            continue
        for method in nodes:
            if method.tag != "details" or not method.has_class("method-toggle"):
                continue
            children = list(method.descendants())
            ids = [node.attrs.get("id", "")[7:] for node in children
                   if node.tag == "section" and node.attrs.get("id", "").startswith("method.")]
            if len(ids) != 1:
                continue
            for block in children:
                if not block.has_class("docblock"):
                    continue
                for anchor in block.descendants():
                    key = (trait, ids[0], anchor.attrs.get("href"))
                    if (anchor.tag == "a" and key in known and anchor.end
                            and anchor.attrs == {"href": key[2]}
                            and page.text[anchor.body:anchor.end_tag] == known[key]):
                        edits.extend(((anchor.start, anchor.body, ""),
                                      (anchor.end_tag, anchor.end, "")))
    return edits


def repairs(text, name, files):
    page = Page(text)
    edits = tracing_fallbacks(page)
    fallback_count = len(edits) // 2
    loaders = 0
    for node in page.elements:
        if (node.tag != "script" or set(node.attrs) != {"src", "async"}
                or node.attrs["async"] is not None or not node.end
                or text[node.body:node.end_tag].strip()
                or not Path(name).name.startswith("trait.")):
            continue
        source = node.attrs["src"]
        if not re.fullmatch(r"(?:\.\./)+trait\.impl/[A-Za-z0-9_/]+/trait\.[A-Za-z0-9_]+\.js", source):
            continue
        try:
            local_target(name, source, files)
            continue  # Existing loader data must stay byte-exact.
        except ValueError as error:
            if not str(error).startswith("missing target"):
                raise
        previous = next((element for element in reversed(page.elements)
                         if element.end and element.end <= node.start), None)
        if (previous and previous.tag == "div"
                and previous.attrs == {"id": "implementors-list"}
                and not text[previous.body:previous.end_tag].strip()
                and not text[previous.end:node.start].strip()):
            edits.append((node.start, node.end, ""))
            loaders += 1
    last = len(text)
    for start, end, replacement in sorted(edits, reverse=True):
        if end > last:
            raise ValueError("overlapping rustdoc compatibility edits")
        text = text[:start] + replacement + text[end:]
        last = start
    return text, fallback_count, loaders


def validate(name, text, files, planned_index=False):
    page = Page(text)
    for node in page.elements:
        if node.tag == "base":
            # Pinned mdBook's root 404 fallback uses the hosting site's root.
            bases = [element for element in page.elements if element.tag == "base"]
            if (not planned_index and name == "404.html" and len(bases) == 1
                    and node.attrs == {"href": "/"}):
                continue
            raise ValueError("base element changes artifact-relative navigation")
        for key in ("href", "src"):
            raw = node.attrs.get(key)
            if raw is not None:
                local_target(name, raw, files, planned_index)


def run(root, mode):
    cache = root / "target/api-reference-build"
    device = root.stat().st_dev
    # Both operations run inside the same parent-held Rust writer lock.
    for path in (root / "target", cache):
        inspect(path, device, True)
        if os.path.lexists(path / ".git"):
            raise ValueError(f"nested Git boundary: {path}")
    for name in (".reasonbraid-rustdoc", ".xtask-api.lock"):
        inspect(cache / name, device)
    if (cache / ".reasonbraid-rustdoc").read_bytes() != b"reasonbraid-rustdoc-v1\n":
        raise ValueError("unknown API cache owner")
    if (cache / ".xtask-api.lock").read_text() != f"{os.getppid()}\n":
        raise ValueError("API writer lock is not held by the caller")
    relative = Path("target/api-reference-build/doc" if mode == "--prepare-api" else "docs/book/book")
    tree, files = checked_tree(root, relative)
    if mode == "--prepare-api" and "index.html" in files:
        raise ValueError("API index must publish after reference validation")
    changes = []
    fallbacks = loaders = 0
    for name in sorted(files):
        if not name.endswith(".html"):
            continue
        text = (tree / name).read_bytes().decode("utf-8")
        try:
            if mode == "--prepare-api":
                updated, count, omitted = repairs(text, name, files)
                fallbacks += count
                loaders += omitted
                if updated != text:
                    changes.append((tree / name, updated.encode("utf-8")))
            else:
                updated = text
            validate(name, updated, files, mode == "--prepare-api")
        except ValueError as error:
            raise ValueError(f"{name}: {error}") from error
    if fallbacks:
        inspect(root / "Cargo.lock", device)
        packages = tomllib.loads((root / "Cargo.lock").read_text())["package"]
        tracing = [package for package in packages if package["name"] == "tracing"]
        if (len(tracing) != 1 or tracing[0].get("version") != "0.1.44"
                or tracing[0].get("source") != "registry+https://github.com/rust-lang/crates.io-index"):
            raise ValueError("borrowed summary fallback requires pinned registry tracing 0.1.44")
    # No HTML is changed until the complete proposed tree has passed validation.
    for path, content in changes:
        temporary = path.with_name(path.name + ".reasonbraid.tmp")
        descriptor = os.open(temporary, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(descriptor, "wb") as output:
            output.write(content)
            output.flush()
            os.fsync(output.fileno())
        os.replace(temporary, path)
    print(f"reference targets: OK; borrowed labels={fallbacks}, empty loaders omitted={loaders}")


if __name__ == "__main__":
    if sys.argv[1:] not in (["--prepare-api"], ["--check-book"]):
        sys.exit("usage: rustdoc_reference.py --prepare-api | --check-book (internal xtask helper)")
    try:
        run(Path(__file__).resolve().parents[1], sys.argv[1])
    except (OSError, ValueError, KeyError) as error:
        print(f"reference targets: {error}", file=sys.stderr)
        sys.exit(1)
