"""Public rotation/check controls for scripts/rotate_changelog.py.

Rotation history is mocked and writes use isolated project-volume files.
Source-read controls also query this repository read-only. The snapshot comes from LIVE_STATUS,
including its prose and complete table, rather than a tidier invented section.
"""

from contextlib import redirect_stderr, redirect_stdout
from dataclasses import replace
from io import StringIO
from pathlib import Path
import hashlib
import re
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import rotate_changelog as rotation
import read_ledger_history as history
SOURCE_HEAD_IDENTITY = rotation.head_identity


class OrdinalTests(unittest.TestCase):
    def test_original_spellings_and_all_old_round_trips_remain_exact(self):
        expected = {1: 'first', 2: 'second', 3: 'third', 11: 'eleventh',
                    12: 'twelfth', 13: 'thirteenth', 20: 'twentieth',
                    21: 'twenty-first', 30: 'thirtieth', 36: 'thirty-sixth',
                    90: 'ninetieth', 99: 'ninety-ninth'}
        for number, word in expected.items():
            self.assertEqual(rotation.ordinal_word(number), word)
        for number in range(1, 100):
            self.assertEqual(rotation.ordinal_index(rotation.ordinal_word(number)), number)

    def test_large_canonical_numeric_ordinals_round_trip(self):
        expected = {100: '100th', 101: '101st', 102: '102nd', 103: '103rd',
                    104: '104th', 110: '110th', 111: '111th', 112: '112th',
                    113: '113th', 120: '120th', 121: '121st', 199: '199th',
                    200: '200th', 999: '999th', 1000: '1000th', 1001: '1001st',
                    1011: '1011th', 10**12 + 13: '1000000000013th'}
        for number, word in expected.items():
            with self.subTest(number=number):
                self.assertEqual(rotation.ordinal_word(number), word)
                self.assertEqual(rotation.ordinal_index(word), number)

    def test_invalid_types_numbers_and_noncanonical_labels_refuse(self):
        for number in (0, -1, -100, True, False, 1.5, '100', None):
            with self.subTest(number=number), self.assertRaises(ValueError):
                rotation.ordinal_word(number)
        for word in ('', '0th', '99th', '00100th', '100st', '101th', '111st',
                     '112nd', '113rd', '100TH', '100thx', 'twenty-',
                     'ninety-zeroth', True, 100, None):
            with self.subTest(word=word), self.assertRaises(ValueError):
                rotation.ordinal_index(word)


class SourceIdentityTests(unittest.TestCase):
    def source(self, raw=None):
        if raw is None:
            raw = '# CHANGELOG\r\n\r\n## 2026-11-19 — source\r\n\r\nbody\r\n'.encode()
        commit = 'a' * 40
        blob = hashlib.sha1(b'blob ' + str(len(raw)).encode() + b'\0' + raw).hexdigest()
        data = {
            ('rev-parse', '--verify', 'HEAD^{commit}'): (commit + '\n').encode(),
            ('ls-tree', '--full-tree', commit, '--', 'CHANGELOG.md'):
                f'100644 blob {blob}\tCHANGELOG.md\n'.encode(),
            ('cat-file', '-t', blob): b'blob\n',
            ('cat-file', '-s', blob): str(len(raw)).encode() + b'\n',
            ('cat-file', 'blob', blob): raw,
        }
        return commit, blob, raw, data

    def read(self, data):
        self.calls = []
        def git(root, *args):
            self.assertEqual(root, ROOT)
            self.calls.append(args)
            return data[args]
        with patch.object(rotation, 'git_bytes', side_effect=git):
            return rotation.head_identity(rotation.CHANGELOG)

    def test_one_immutable_commit_and_blob_bind_all_raw_newline_facts(self):
        commit, blob, raw, data = self.source()
        result = self.read(data)
        self.assertEqual(self.calls, list(data))
        self.assertEqual((result['commit'], result['blob']), (commit, blob))
        self.assertEqual(result['text'].encode(), raw)
        self.assertEqual((result['bytes'], result['lines'], result['entries']), (len(raw), raw.count(b'\n'), 1))
        self.assertEqual(result['sha256'], hashlib.sha256(raw).hexdigest())
        self.assertFalse(any('HEAD' in value for call in self.calls[1:] for value in call))

    def test_actual_complete_sources_match_independent_immutable_Git_objects(self):
        for ledger in rotation.LEDGERS.values():
            actual = rotation.head_identity(ledger)
            raw = subprocess.check_output(['git', '--no-replace-objects', 'show',
                                           actual['commit'] + ':' + ledger.path], cwd=ROOT)
            blob = subprocess.check_output(['git', '--no-replace-objects', 'rev-parse',
                                            actual['commit'] + ':' + ledger.path], cwd=ROOT).decode().strip()
            self.assertEqual(actual['blob'], blob)
            self.assertEqual(actual['text'].encode(), raw)
            self.assertEqual(actual['bytes'], len(raw))
            self.assertEqual(actual['lines'], raw.count(b'\n'))
            self.assertEqual(actual['sha256'], hashlib.sha256(raw).hexdigest())

    def test_new_notice_reads_by_replacement_disabled_blob_identity(self):
        _, blob, _, data = self.source()
        source = self.read(data)
        footer = rotation.render_footer(rotation.CHANGELOG, source, 37, 1, 1, 'CONTROL.1')
        self.assertIn(f'git --no-replace-objects cat-file blob {blob} # CHANGELOG.md', footer)
        self.assertNotIn('git show ', footer)
        declared = history.notice(footer, 'CHANGELOG.md')
        self.assertEqual((declared.blob, declared.sha256, declared.size, declared.lines, declared.entries),
                         (blob, source['sha256'], source['bytes'], source['lines'], source['entries']))

    def test_bad_commit_tree_type_size_and_body_refuse(self):
        commit, blob, raw, data = self.source()
        tree_key = ('ls-tree', '--full-tree', commit, '--', 'CHANGELOG.md')
        mutants = [
            (('rev-parse', '--verify', 'HEAD^{commit}'), b'--argument\n'),
            (tree_key, data[tree_key] * 2),
            (tree_key, data[tree_key].replace(b'100644', b'120000')),
            (tree_key, data[tree_key].replace(b'CHANGELOG.md', b'DEV_NOTES.md')),
            (('cat-file', '-t', blob), b'commit\n'),
            (('cat-file', '-s', blob), b'not a size\n'),
            (('cat-file', '-s', blob), b'0\n'),
            (('cat-file', '-s', blob), str(rotation.MAX_LEDGER_BYTES + 1).encode()),
            (('cat-file', 'blob', blob), raw[:-1]),
            (('cat-file', 'blob', blob), raw.replace(b'body', b'FAKE')),
        ]
        for key, value in mutants:
            with self.subTest(key=key, value=value[:60]), self.assertRaises(ValueError):
                self.read(data | {key: value})
            if key[0:2] == ('cat-file', '-s'):
                self.assertNotIn(('cat-file', 'blob', blob), self.calls)

    def test_invalid_encoding_and_NUL_refuse_after_valid_object_identity(self):
        for raw in (b'\xff\n', b'body\0\n'):
            _, _, _, data = self.source(raw)
            with self.subTest(raw=raw), self.assertRaises(ValueError):
                self.read(data)

    def test_native_source_errors_and_unknown_ledger_refuse(self):
        errors = [OSError('unavailable Git'), subprocess.CalledProcessError(128, ['git', 'rev-parse']),
                  subprocess.TimeoutExpired(['git', 'rev-parse'], 30)]
        for error in errors:
            with self.subTest(error=error), patch.object(rotation, 'git_bytes', side_effect=error), \
                    self.assertRaisesRegex(ValueError, 'source unavailable'):
                rotation.head_identity(rotation.CHANGELOG)
        with patch.object(rotation, 'git_bytes') as read, self.assertRaisesRegex(ValueError, 'canonical ledger'):
            rotation.head_identity(replace(rotation.CHANGELOG, path='../outside.md'))
        read.assert_not_called()

    def test_shared_Git_primitive_refuses_non_read_commands_before_launch(self):
        for args in ((), ('reset', '--hard'), ('update-ref', 'refs/heads/test', 'a' * 40)):
            with self.subTest(args=args), patch.object(subprocess, 'run') as run, \
                    self.assertRaisesRegex(ValueError, 'read-only'):
                rotation.git_bytes(ROOT, *args)
            run.assert_not_called()


class ProjectionTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='rotation-projection-')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.path = self.root / 'CHANGELOG.md'
        self.records = [f'## 2026-11-{day} — record\n\n' + char * size + '\n\n'
                        for day, char, size in ((19, 'a', 1000), (18, 'b', 400), (17, 'c', 600))]
        self.prefix = '# CHANGELOG\n\n'
        body = self.prefix + ''.join(self.records)
        initial = dict(commit='c' * 40, blob='b' * 40, bytes=len(body.encode()),
                       lines=body.count('\n'), entries=3, sha256=hashlib.sha256(body.encode()).hexdigest(), text=body)
        self.old = body + rotation.render_footer(rotation.CHANGELOG, initial, 36, 1, 3, 'PREVIOUS.1') + '\n'
        self.predecessor = dict(initial, text=self.old, bytes=len(self.old.encode()),
                                lines=self.old.count('\n'), sha256=hashlib.sha256(self.old.encode()).hexdigest())

    def exercise(self, threshold, *, footer=None, leaf='CONTROL.1'):
        self.path.write_bytes(self.old.encode())
        ledger = replace(rotation.CHANGELOG, threshold=threshold)
        rendering = (patch.object(rotation, 'render_footer', return_value=footer) if footer is not None
                     else patch.object(rotation, 'render_footer', wraps=rotation.render_footer))
        with patch.object(rotation, 'ROOT', self.root), \
                patch.dict(rotation.LEDGERS, {'changelog': ledger}), \
                patch.object(rotation, 'entry_size_p90', return_value=(10, 5, 60)), \
                patch.object(rotation, 'head_identity', return_value=self.predecessor), rendering:
            planned, error = StringIO(), StringIO()
            with redirect_stdout(planned), redirect_stderr(error):
                result = rotation.main(['--ledger', 'changelog', '--plan', leaf])
            self.assertEqual((result, error.getvalue()), (0, ''))
            self.assertEqual(self.path.read_bytes(), self.old.encode())
            match = re.search(r'would retire ([0-9]+) record\(s\), leaving ([0-9]+) B', planned.getvalue())
            self.assertIsNotNone(match)
            out, error = StringIO(), StringIO()
            with redirect_stdout(out), redirect_stderr(error):
                result = rotation.main(['--ledger', 'changelog', '--apply', leaf])
            self.assertEqual((result, error.getvalue()), (0, ''))
        return int(match[1]), int(match[2]), self.path.read_bytes()

    def test_shrinking_footer_stops_at_first_exact_target_cut(self):
        footer = rotation.FOOTER_START + '\nsmall notice'
        expected = (self.prefix + ''.join(self.records[:2]) + footer + '\n').encode()
        retired, size, actual = self.exercise(len(expected) + 100, footer=footer)
        self.assertEqual((retired, size, actual), (1, len(expected), expected))

    def test_growing_footer_retires_an_extra_whole_record_to_meet_target(self):
        footer = rotation.FOOTER_START + '\n' + 'z' * 2400
        one = (self.prefix + ''.join(self.records[:2]) + footer + '\n').encode()
        expected = (self.prefix + self.records[0] + footer + '\n').encode()
        retired, size, actual = self.exercise(len(one) + 99, footer=footer)
        self.assertEqual((retired, size, actual), (2, len(expected), expected))
        self.assertGreaterEqual(len(one) + 99 - size, 100)

    def test_real_footer_predictions_bind_the_supplied_owner(self):
        sizes = []
        for leaf in ('CONTROL.1', 'CONTROL-' + 'X' * 120 + '.1'):
            retired, size, actual = self.exercise(96000, leaf=leaf)
            self.assertEqual(retired, 1)
            self.assertEqual(size, len(actual))
            self.assertIn(('`' + leaf + '`').encode(), actual)
            sizes.append(size)
        self.assertEqual(sizes[1] - sizes[0], len('CONTROL-' + 'X' * 120 + '.1') - len('CONTROL.1'))

    def test_missing_plan_owner_refuses_before_history_or_write(self):
        self.path.write_bytes(self.old.encode())
        for suffix in ([], ['--bootstrap']):
            out, error = StringIO(), StringIO()
            with patch.object(rotation, 'ROOT', self.root), \
                    patch.object(rotation, 'entry_size_p90', side_effect=AssertionError('history reached')), \
                    redirect_stdout(out), redirect_stderr(error):
                status = rotation.main(['--ledger', 'changelog', '--plan', *suffix])
            self.assertEqual(status, 2)
            self.assertIn('--plan requires an explicit owning task-tree leaf', error.getvalue())
            self.assertEqual(self.path.read_bytes(), self.old.encode())


class PermanentStatusTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        live = (ROOT / "LIVE_STATUS.md").read_text()
        start = live.index("## Current status\n")
        end = live.index("\n## ", start + 1) + 1
        cls.snapshot = live[start:end]
        cls.rows = [line for line in cls.snapshot.splitlines() if line.startswith("|")]
        cls.records = ("## 2026-10-06 — recent\n\n" + "a" * 1500 + "\n\n"
                       + "## 2026-10-05 — earlier\n\n" + "b" * 1500 + "\n\n")
        notice_source = {
            "commit": "c" * 40, "blob": "b" * 40,
            "bytes": len(live.encode()), "lines": live.count("\n"),
            "entries": len(rotation.headings(live)),
            "sha256": hashlib.sha256(live.encode()).hexdigest(), "text": live,
        }
        cls.footer = rotation.render_footer(rotation.LIVE_STATUS, notice_source,
                                            36, 1, 2, "PREVIOUS-OWNER") + "\n"
        cls.valid = "# LIVE_STATUS\n\n" + cls.snapshot + cls.records + cls.footer

    def setUp(self):
        scratch = ROOT / "target" / "doctrine_scratch"
        scratch.mkdir(parents=True, exist_ok=True)
        self.temp = tempfile.TemporaryDirectory(prefix="permanent-status-", dir=scratch)
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.ledger = replace(rotation.LIVE_STATUS, threshold=len(self.valid.encode()) - 500)
        self.path = self.root / self.ledger.path
        self.predecessor = {
            "commit": "c" * 40, "blob": "b" * 40,
            "bytes": len(self.valid.encode()), "lines": self.valid.count("\n"),
            "entries": 2, "sha256": hashlib.sha256(self.valid.encode()).hexdigest(),
            "text": self.valid,
        }
        for context in (
            patch.object(rotation, "ROOT", self.root),
            patch.object(rotation, "LIVE_STATUS", self.ledger),
            patch.dict(rotation.LEDGERS, {"live-status": self.ledger}),
            patch.object(rotation, "entry_size_p90", return_value=(100, 50, 60)),
            patch.object(rotation, "head_identity", return_value=self.predecessor),
        ):
            context.start()
            self.addCleanup(context.stop)

    def invoke(self, arguments):
        out, err = StringIO(), StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            result = rotation.main(arguments)
        return result, out.getvalue(), err.getvalue()

    def assert_refused_without_write(self, text):
        self.path.write_text(text)
        before = self.path.read_bytes()
        for arm in ("--plan", "--check", "--apply"):
            with self.subTest(arm=arm):
                self.path.write_bytes(before)
                args = ["--ledger", "live-status", arm]
                if arm in ("--apply", "--plan"):
                    args.append("PEER-COLLAB.4.3.2.2.2.3.21.1")
                result, _, error = self.invoke(args)
                self.assertEqual(result, 1)
                self.assertIn("LEDGER-STATUS: REFUSED:", error)
                self.assertEqual(self.path.read_bytes(), before)
        self.path.write_bytes(before)
        with redirect_stderr(StringIO()):
            self.assertEqual(rotation.apply(self.ledger, "OWNER"), 1)
        self.assertEqual(self.path.read_bytes(), before)
        with self.assertRaises(ValueError):
            rotation.plan(self.ledger, text, 100, leaf='CONTROL.1')

    def test_snapshot_embedded_between_records_refuses_all_arms(self):
        first, second = self.records.split("## 2026-10-05", 1)
        self.assert_refused_without_write("# L\n\n" + first + self.snapshot
                                          + "## 2026-10-05" + second + self.footer)

    def test_missing_snapshot_refuses_all_arms(self):
        self.assert_refused_without_write("# L\n\n" + self.records + self.footer)

    def test_missing_live_status_file_refuses_check(self):
        result, _, error = self.invoke(["--ledger", "live-status", "--check"])
        self.assertEqual(result, 1)
        self.assertIn("LIVE_STATUS.md is missing", error)
        self.assertFalse(self.path.exists())

    def test_duplicate_snapshot_refuses_all_arms(self):
        self.assert_refused_without_write("# L\n\n" + self.snapshot + self.snapshot
                                          + self.records + self.footer)

    def test_snapshot_after_notice_refuses_all_arms(self):
        self.assert_refused_without_write("# L\n\n" + self.records + self.footer + self.snapshot)

    def test_missing_table_refuses_all_arms(self):
        self.assert_refused_without_write("# L\n\n## Current status\n\nprose only\n\n"
                                          + self.records + self.footer)

    def test_duplicate_table_refuses_all_arms(self):
        self.assert_refused_without_write("# L\n\n" + self.snapshot
                                          + "\n".join(self.rows) + "\n\n"
                                          + self.records + self.footer)

    def test_table_without_area_rows_refuses_all_arms(self):
        self.assert_refused_without_write("# L\n\n## Current status\n\n"
                                          + "\n".join(self.rows[:2]) + "\n\n"
                                          + self.records + self.footer)

    def test_valid_rotation_preserves_complete_section_and_reconstructs(self):
        self.path.write_text(self.valid)
        result, planned, error = self.invoke(["--ledger", "live-status", "--plan", "OWNER"])
        self.assertEqual((result, error), (0, ""))
        self.assertIn("would retire 1 record(s)", planned)
        self.assertEqual(self.path.read_text(), self.valid)
        cut = self.valid.index("## 2026-10-05")
        foot = self.valid.index(rotation.FOOTER_START)
        result, output, error = self.invoke(["--ledger", "live-status", "--apply", "OWNER"])
        self.assertEqual((result, error), (0, ""))
        post = self.path.read_text()
        self.assertEqual(int(re.search(r'leaving ([0-9]+) B', planned)[1]), len(post.encode()))
        self.assertIn("**thirty-seventh rotation** (`OWNER`", post)
        self.assertIn("1 record(s) retired, 1 kept", output)
        self.assertEqual(post[:post.index("## 2026-10-06")],
                         self.valid[:self.valid.index("## 2026-10-06")])
        self.assertEqual([line for line in post.splitlines() if line.startswith("|")], self.rows)
        rebuilt = post[:post.index(rotation.FOOTER_START)] + self.valid[cut:foot] + self.valid[foot:]
        self.assertEqual(rebuilt.encode(), self.valid.encode())
        self.assertEqual(self.invoke(["--ledger", "live-status", "--check"])[0], 0)

    def test_candidate_snapshot_mutation_refuses_before_write(self):
        self.path.write_text(self.valid)
        before = self.path.read_bytes()
        # The truncated section still has a valid table: only exact whole-section
        # preservation can detect loss of its final area row.
        bad_cut = self.valid.index(self.rows[-1])
        with patch.object(rotation, "plan", return_value=(bad_cut, ["## 2026-10-05 — earlier"], 0)):
            with redirect_stdout(StringIO()), redirect_stderr(StringIO()) as error:
                self.assertEqual(rotation.apply(self.ledger, "OWNER"), 1)
        self.assertIn("rotation changed the permanent Current status section", error.getvalue())
        self.assertIn("LEDGER-STATUS: REFUSED:", error.getvalue())
        self.assertEqual(self.path.read_bytes(), before)

    def test_public_continuation_crosses_99_100_101_without_changing_the_snapshot(self):
        text = self.valid.replace('**thirty-sixth rotation**', '**ninety-ninth rotation**')
        for expected, previous in (('100th', 'ninety-ninth'), ('101st', '100th')):
            self.path.write_text(text)
            predecessor = dict(self.predecessor, text=text, bytes=len(text.encode()),
                               lines=text.count('\n'), entries=len(rotation.headings(text)),
                               sha256=hashlib.sha256(text.encode()).hexdigest())
            # Restore two dated records for the second transition; each source
            # still authenticates the complete private preimage for that call.
            if len(rotation.headings(text)) == 1:
                text = text.replace(rotation.FOOTER_START,
                                    '## 2026-10-04 — older\n\nbody\n\n' + rotation.FOOTER_START)
                self.path.write_text(text)
                predecessor.update(text=text, bytes=len(text.encode()), lines=text.count('\n'),
                                   entries=2, sha256=hashlib.sha256(text.encode()).hexdigest())
            with patch.object(rotation, 'head_identity', return_value=predecessor):
                status, output, error = self.invoke(['--ledger', 'live-status', '--apply', 'OWNER'])
            self.assertEqual((status, error), (0, ''))
            post = self.path.read_text()
            self.assertIn(f'**{expected} rotation**', post)
            self.assertIn(f'It carries the {previous} rotation', post)
            self.assertIn(f'rotated ({expected})', output)
            self.assertEqual(rotation.permanent_section(self.ledger, post), self.snapshot)
            text = post

    def test_malformed_or_ambiguous_ordinal_chain_refuses_before_any_write(self):
        for label in ('100st', '00100th', '99th', '100TH', 'first-second'):
            invalid = self.valid.replace('**thirty-sixth rotation**', f'**{label} rotation**')
            for bootstrap in ([], ['--bootstrap']):
                with self.subTest(label=label, bootstrap=bootstrap):
                    self.path.write_text(invalid)
                    before = self.path.read_bytes()
                    status, _, error = self.invoke(['--ledger', 'live-status', '--apply', 'OWNER', *bootstrap])
                    self.assertEqual(status, 1)
                    self.assertIn('LEDGER-ROTATION: REFUSED:', error)
                    self.assertEqual(self.path.read_bytes(), before)
        for invalid in (self.valid + '\n**first rotation**\n',
                        re.sub(r'\*\*thirty-sixth rotation\*\*', 'damaged label', self.valid)):
            for bootstrap in ([], ['--bootstrap']):
                with self.subTest(damaged=invalid[-70:], bootstrap=bootstrap):
                    self.path.write_text(invalid)
                    before = self.path.read_bytes()
                    status, _, error = self.invoke(['--ledger', 'live-status', '--apply', 'OWNER', *bootstrap])
                    self.assertEqual(status, 1)
                    self.assertIn('LEDGER-ROTATION: REFUSED:', error)
                    self.assertEqual(self.path.read_bytes(), before)

    def test_first_public_rotation_requires_bootstrap_and_preserves_the_snapshot(self):
        text = self.valid[:self.valid.index(rotation.FOOTER_START)]
        predecessor = dict(self.predecessor, text=text, bytes=len(text.encode()),
                           lines=text.count('\n'), sha256=hashlib.sha256(text.encode()).hexdigest())
        with patch.object(rotation, 'head_identity', return_value=predecessor):
            self.path.write_text(text)
            status, _, error = self.invoke(['--ledger', 'live-status', '--apply', 'OWNER'])
            self.assertEqual(status, 1)
            self.assertIn('use --bootstrap', error)
            self.assertEqual(self.path.read_text(), text)
            status, planned, error = self.invoke(['--ledger', 'live-status', '--plan', 'OWNER', '--bootstrap'])
            self.assertEqual((status, error), (0, ''))
            self.assertEqual(self.path.read_text(), text)
            status, _, error = self.invoke(['--ledger', 'live-status', '--apply', 'OWNER', '--bootstrap'])
        self.assertEqual((status, error), (0, ''))
        post = self.path.read_text()
        self.assertIn('**first rotation**', post)
        self.assertIn('NO earlier rotation notice', post)
        self.assertEqual(int(re.search(r'leaving ([0-9]+) B', planned)[1]), len(post.encode()))
        self.assertEqual(rotation.permanent_section(self.ledger, post), self.snapshot)

    def test_other_ledgers_keep_existing_plan_behavior(self):
        text = "# L\n\n" + self.records + self.snapshot + self.footer
        for original in (rotation.CHANGELOG, rotation.DEV_NOTES):
            with self.subTest(ledger=original.path):
                ledger = replace(original, threshold=len(text.encode()) - 500)
                predecessor = dict(self.predecessor, text=text, bytes=len(text.encode()),
                                   lines=text.count('\n'), sha256=hashlib.sha256(text.encode()).hexdigest())
                cut, retired, _ = rotation.plan(ledger, text, 100, leaf='CONTROL.1', pred=predecessor)
                self.assertEqual(text[cut:cut + len("## 2026-10-05")], "## 2026-10-05")
                self.assertEqual(retired, ["## 2026-10-05 — earlier"])
                self.assertEqual(rotation.permanent_section(ledger, text), "")

    def test_changed_retired_body_and_newline_bytes_refuse_without_write(self):
        for old, new in (('b' * 1500, 'UNIQUE_UNCOMMITTED_BODY_' + 'x' * 1476),
                         ('b' * 1500 + '\n\n', 'b' * 1500 + '\r\n\r\n'),
                         ('PREVIOUS-OWNER', 'UNCOMMITTED-OWNER'),
                         ('b' * 1500, 'b' * 1500 + '\n\nUncommitted source prose.')):
            with self.subTest(change=new[-45:]):
                text = self.valid.replace(old, new)
                self.path.write_bytes(text.encode())
                before = self.path.read_bytes()
                status, _, error = self.invoke(['--ledger', 'live-status', '--apply', 'CONTROL.1'])
                self.assertEqual(status, 1)
                self.assertIn('complete retired source bytes', error)
                self.assertEqual(self.path.read_bytes(), before)

    def test_changed_kept_body_remains_exact_while_unchanged_old_record_retires(self):
        text = self.valid.replace('a' * 1500, 'KEPT_UNCOMMITTED_BODY_' + 'a' * 1479)
        self.path.write_bytes(text.encode())
        status, _, error = self.invoke(['--ledger', 'live-status', '--apply', 'CONTROL.1'])
        self.assertEqual((status, error), (0, ''))
        prefix = text[:text.index('## 2026-10-05')].encode()
        self.assertTrue(self.path.read_bytes().startswith(prefix))
        self.assertIn(b'KEPT_UNCOMMITTED_BODY_', self.path.read_bytes())

    def test_impossible_actual_rendered_runway_refuses_before_write(self):
        self.path.write_text(self.valid)
        before = self.path.read_bytes()
        ledger = replace(self.ledger, threshold=1)
        with patch.object(rotation, 'LIVE_STATUS', ledger), patch.dict(rotation.LEDGERS, {'live-status': ledger}):
            status, _, error = self.invoke(['--ledger', 'live-status', '--apply', 'CONTROL.1'])
        self.assertEqual(status, 1)
        self.assertIn('actual rendered headroom', error)
        self.assertEqual(self.path.read_bytes(), before)

    def test_legacy_tail_boundary_ignores_the_same_phrase_in_kept_prose(self):
        text = self.valid.replace('a' * 1500, 'A kept paragraph warns about.\n' + 'a' * 1465)
        text = text.rstrip() + '\nLegacy notice warns about.\n\nKEPT TAIL\n'
        self.path.write_bytes(text.encode())
        predecessor = dict(self.predecessor, text=text, bytes=len(text.encode()),
                           lines=text.count('\n'), sha256=hashlib.sha256(text.encode()).hexdigest())
        ledger = replace(self.ledger, threshold=len(text.encode()) + 10000)
        with patch.object(rotation, 'head_identity', return_value=predecessor), \
                patch.object(rotation, 'LIVE_STATUS', ledger), \
                patch.dict(rotation.LEDGERS, {'live-status': ledger}):
            status, _, error = self.invoke(['--ledger', 'live-status', '--apply', 'CONTROL.1'])
        self.assertEqual((status, error), (0, ''))
        post = self.path.read_bytes()
        self.assertTrue(post.startswith(text[:text.index('## 2026-10-05')].encode()))
        self.assertTrue(post.endswith(b'\n\nKEPT TAIL\n'))
        self.assertNotIn(b'## 2026-10-05', post)
        self.assertEqual(post.count(rotation.FOOTER_START.encode()), 1)

    def test_missing_apply_owner_refuses_before_history_or_write(self):
        self.path.write_text(self.valid)
        before = self.path.read_bytes()
        for suffix in ([], ['--bootstrap'], ['--plan']):
            with self.subTest(suffix=suffix), \
                    patch.object(rotation, 'entry_size_p90', side_effect=AssertionError('history reached')), \
                    patch.object(rotation, 'head_identity', side_effect=AssertionError('source reached')):
                status, _, error = self.invoke(['--ledger', 'live-status', '--apply', *suffix])
                self.assertEqual(status, 2)
                self.assertIn('--apply requires an explicit owning task-tree leaf', error)
                self.assertEqual(self.path.read_bytes(), before)

    def test_native_source_failure_refuses_both_public_entries_without_write(self):
        self.path.write_text(self.valid)
        before = self.path.read_bytes()
        for mode in ('--plan', '--apply'):
            # Override only the mocked source provider; the real new provider
            # translates its failed Git read before the planner/writer proceeds.
            with patch.object(rotation, 'head_identity', new=SOURCE_HEAD_IDENTITY), \
                    patch.object(rotation, 'git_bytes', side_effect=OSError('unavailable source')):
                status, _, error = self.invoke(['--ledger', 'live-status', mode, 'CONTROL.1'])
            self.assertEqual(status, 1)
            self.assertIn('predecessor source unavailable', error)
            self.assertEqual(self.path.read_bytes(), before)

    def test_zero_and_one_record_public_rotation_refuses_without_write(self):
        first = self.records[:self.records.index("## 2026-10-05")]
        for count, records in ((0, ""), (1, first)):
            text = "# L\n\n" + self.snapshot + records + self.footer
            self.path.write_text(text)
            before = self.path.read_bytes()
            for arm in ("--plan", "--apply"):
                with self.subTest(records=count, arm=arm):
                    self.path.write_bytes(before)
                    args = ["--ledger", "live-status", arm]
                    if arm in ("--apply", "--plan"):
                        args.append("OWNER")
                    result, _, error = self.invoke(args)
                    self.assertEqual(result, 1)
                    self.assertIn("LEDGER-ROTATION: REFUSED:", error)
                    self.assertIn("at least two dated records", error)
                    self.assertEqual(self.path.read_bytes(), before)
            error = StringIO()
            with redirect_stderr(error):
                self.assertEqual(rotation.apply(self.ledger, "OWNER"), 1)
            self.assertIn("LEDGER-ROTATION: REFUSED:", error.getvalue())
            self.assertEqual(self.path.read_bytes(), before)

    def test_small_page_check_passes_and_all_ledgers_refuse_unsafe_cut(self):
        first = self.records[:self.records.index("## 2026-10-05")]
        for records in ("", first):
            text = "# L\n\n" + self.snapshot + records + self.footer
            self.path.write_text(text)
            self.assertEqual(self.invoke(["--ledger", "live-status", "--check"])[0], 0)
            for ledger in rotation.LEDGERS.values():
                with self.subTest(records=bool(records), ledger=ledger.path):
                    with self.assertRaisesRegex(ValueError, "at least two dated records"):
                        rotation.plan(ledger, text, 100, leaf='CONTROL.1')


if __name__ == "__main__":
    unittest.main()
