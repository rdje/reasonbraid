"""Public CLI controls for the internal rustdoc_reference.py publication gate."""

import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "scripts/rustdoc_reference.py"


def summary(trait, method, body):
    return (f'<details class="toggle implementors-toggle"><summary>'
            f'<section id="impl-{trait}-for-T" class="impl">'
            f'<h3>impl&lt;T&gt; {trait} for T</h3></section></summary>'
            f'<details class="toggle method-toggle"><summary>'
            f'<section id="method.{method}"></section></summary>'
            f'<div class="docblock">{body}</div></details></details>')


class RustdocReferenceTests(unittest.TestCase):
    def setUp(self):
        parent = ROOT / "target/rustdoc-reference-controls"
        parent.mkdir(parents=True, exist_ok=True)
        self.root = Path(tempfile.mkdtemp(prefix="reference-", dir=parent))
        (self.root / "scripts").mkdir()
        shutil.copyfile(SCRIPT, self.root / "scripts/rustdoc_reference.py")
        self.cache = self.root / "target/api-reference-build"
        self.doc = self.cache / "doc"
        self.doc.mkdir(parents=True)
        (self.cache / ".reasonbraid-rustdoc").write_bytes(b"reasonbraid-rustdoc-v1\n")
        (self.cache / ".xtask-api.lock").write_text(f"{os.getpid()}\n")
        (self.root / "Cargo.lock").write_text(
            '[[package]]\nname="tracing"\nversion="0.1.44"\n'
            'source="registry+https://github.com/rust-lang/crates.io-index"\n')
        self.success = False

    def tearDown(self):
        if self.success:
            shutil.rmtree(self.root)
        else:
            print(f"reference control retained: {self.root.relative_to(ROOT)}", file=sys.stderr)

    def write(self, name, content, book=False):
        base = self.root / "docs/book/book" if book else self.doc
        path = base / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content)
        return path

    def check(self, expected, book=False):
        result = subprocess.run(
            [sys.executable, "-B", "scripts/rustdoc_reference.py",
             "--check-book" if book else "--prepare-api"],
            cwd=self.root, capture_output=True, text=True, timeout=15,
        )
        (self.root / "stdout.log").write_text(result.stdout)
        (self.root / "stderr.log").write_text(result.stderr)
        self.assertNotIn("Traceback", result.stderr)
        self.assertEqual(result.returncode, expected, result.stdout + result.stderr)
        return result

    def test_known_borrowed_labels_preserve_every_other_byte(self):
        body = ('current: <a href="super::Span::current()">current</a> '
                '<a href="crate::Span"><code>Span</code></a>')
        original = '\n<!-- untouched -->' + summary("Instrument", "in_current_span", body) + '\n'
        path = self.write("api/struct.Item.html", original)
        self.check(0)
        expected = original.replace('<a href="super::Span::current()">current</a>', 'current')
        expected = expected.replace('<a href="crate::Span"><code>Span</code></a>', '<code>Span</code>')
        self.assertEqual(path.read_text(), expected)
        for method in ("with_subscriber", "with_current_subscriber"):
            body = '<a href="super::Subscriber"><code>Subscriber</code></a>'
            if method == "with_current_subscriber":
                body += '<a href="dispatcher#setting-the-default-subscriber">default</a>'
            path.write_text(summary("WithSubscriber", method, body))
            self.check(0)
            self.assertNotIn('<a href=', path.read_text())
        self.success = True

    def test_unknown_context_version_and_shape_refuse_without_edits(self):
        good = summary("Instrument", "in_current_span", '<a href="crate::Span"><code>Span</code></a>')
        path = self.write("api/struct.Item.html", good)
        lock = self.root / "Cargo.lock"
        original_lock = lock.read_text()
        for altered in (original_lock.replace('0.1.44', '0.1.45'),
                        original_lock + original_lock,
                        original_lock.replace('registry+', 'git+')):
            lock.write_text(altered)
            self.check(1)
            self.assertEqual(path.read_text(), good)
        lock.write_text(original_lock)
        for altered in (good.replace('in_current_span', 'unknown'),
                        good.replace('impl-Instrument-for-T', 'impl-Other-for-T'),
                        good.replace('<code>Span</code>', 'another label'),
                        good.replace('<h3>', '<a class="src" href="https://example.invalid">Source</a><h3>')):
            path.write_text(altered)
            self.check(1)
            self.assertEqual(path.read_text(), altered)
        self.success = True

    def test_only_missing_loader_immediately_after_empty_trait_list_is_omitted(self):
        loader = '<script src="../trait.impl/api/trait.Empty.js" async></script>'
        path = self.write("api/trait.Empty.html", '<div id="implementors-list"></div>' + loader)
        self.check(0)
        self.assertEqual(path.read_text(), '<div id="implementors-list"></div>')
        for before in ('<div id="implementors-list">public impl</div>',
                       '<div id="implementors-list"></div><p>other</p>'):
            path.write_text(before + loader)
            self.check(1)
            self.assertEqual(path.read_text(), before + loader)
        asset = self.write("trait.impl/api/trait.Empty.js", 'native data')
        path.write_text('<div id="implementors-list">public impl</div>' + loader)
        self.check(0)
        self.assertIn(loader, path.read_text())
        self.assertEqual(asset.read_text(), 'native data')
        self.success = True

    def test_complete_plan_validates_before_any_write(self):
        original = summary("Instrument", "in_current_span", '<a href="crate::Span"><code>Span</code></a>')
        path = self.write("api/struct.Item.html", original)
        self.write("z.html", '<img src="missing.svg">')
        self.check(1)
        self.assertEqual(path.read_text(), original)
        self.assertFalse((self.doc / "index.html").exists())
        self.success = True

    def test_local_targets_are_portable_and_external_urls_are_left_alone(self):
        path = self.write("api/page.html", '')
        self.write("api/space name.html", 'target')
        self.write("asset.js", 'asset')
        good = ('<a href="space%20name.html#fragment">local</a><script src="../asset.js"></script>'
                '<a href="../index.html">planned index</a><a href="#local">anchor</a>'
                '<a href="../">root directory</a><a href="..%2f">encoded root</a>'
                '<a href="https://example.invalid">external</a>')
        path.write_text(good)
        self.check(0)
        self.assertEqual(path.read_text(), good)
        for bad in ('../../outside.html', '/api/page.html', 'unknown:item',
                    '%2e%2e/%2e%2e/outside.html', 'missing.html'):
            path.write_text(f'<a href="{bad}">bad</a>')
            self.check(1)
        path.write_text('<base href="https://example.invalid">')
        self.check(1)
        self.success = True

    def test_publication_protocol_and_filesystem_boundaries_refuse(self):
        path = self.write("api/page.html", 'untouched')
        lock = self.cache / ".xtask-api.lock"
        lock.write_text('0\n')
        self.check(1)
        lock.write_text(f"{os.getpid()}\n")
        index = self.write("index.html", 'must publish last')
        self.check(1)
        index.unlink()
        (self.doc / 'link').symlink_to(path)
        self.check(1)
        (self.doc / 'link').unlink()
        (self.doc / '.git').write_text('foreign boundary')
        self.check(1)
        (self.doc / '.git').unlink()
        os.mkfifo(self.doc / 'fifo', 0o600)
        self.check(1)
        (self.doc / 'fifo').unlink()
        self.assertEqual(path.read_text(), 'untouched')
        self.success = True

    def test_book_check_is_readonly_and_rejects_missing_targets(self):
        path = self.write("index.html", '<a href="api/index.html">API</a>', book=True)
        self.write("api/index.html", '<a href="../index.html">book</a>', book=True)
        self.write("404.html", '<base href="/"><a href="/">site root</a>', book=True)
        self.check(0, book=True)
        original = path.read_bytes()
        for bad in ('<base href="https://example.invalid">',
                    '<base href="/"><base href="/">'):
            self.write("404.html", bad, book=True)
            self.check(1, book=True)
        self.write("404.html", '<base href="/">', book=True)
        self.write("api/trait.Empty.html", '<script src="missing.js" async></script>', book=True)
        self.check(1, book=True)
        self.assertEqual(path.read_bytes(), original)
        self.success = True


if __name__ == "__main__":
    unittest.main()
