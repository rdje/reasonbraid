"""Controls for authenticated Claude in the maintained multi-peer trial."""

import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "deploy"))

from probe_claude_mailbox_wake import prepare_claude_fixture
import probe_multi_peer_mailbox as probe


class ClaudeResultSession:
    identity = "original-session"

    def __init__(self, *, model=probe.CLAUDE_MODEL, content=(), identity=identity, result="marker"):
        self.frames = (
            {"type": "assistant", "message": {"model": model, "content": content}},
            {"type": "result", "subtype": "success", "session_id": identity, "result": result},
        )

    def wait_frame(self, predicate, *, timeout):
        return next(frame for frame in self.frames if predicate(frame))


class AuthenticatedClaudeTests(unittest.TestCase):
    def setUp(self):
        self.target = probe.local_directory(ROOT, "target")

    def test_requires_the_original_session_model_and_remembered_marker(self):
        probe.authenticated_claude_result(ClaudeResultSession(), "marker")
        for values, reason in (
            ({"model": "claude-haiku-5"}, "unexpected model"),
            ({"content": [{"type": "tool_use"}]}, "attempted a tool call"),
            ({"identity": "replacement-session"}, "original Sonnet session"),
            ({"result": "another marker"}, "exact history check"),
        ):
            with self.subTest(values=values), self.assertRaisesRegex(RuntimeError, reason):
                probe.authenticated_claude_result(ClaudeResultSession(**values), "marker")

    def test_authenticated_launch_does_not_configure_the_fixture_provider(self):
        with TemporaryDirectory(dir=self.target, prefix="multi-peer-claude-command-") as temporary:
            work = Path(temporary)
            profile = work / "profile"
            profile.mkdir(mode=0o700)
            command, _, environment, _ = prepare_claude_fixture("claude", work, None, config_dir=profile)
            self.assertEqual(environment["CLAUDE_CONFIG_DIR"], str(profile))
            self.assertFalse((work / "state").exists())
        self.assertNotIn("ANTHROPIC_API_KEY", environment)
        self.assertNotIn("ANTHROPIC_BASE_URL", environment)
        self.assertNotIn("--debug-file", command)

    def test_requires_a_signed_in_private_profile_before_the_trial(self):
        with TemporaryDirectory(dir=self.target, prefix="multi-peer-claude-profile-") as temporary:
            profile = Path(temporary)
            account = subprocess.CompletedProcess([], 0, stdout=json.dumps({"loggedIn": True}).encode())
            with (
                patch.object(probe, "CLAUDE_PROFILE", profile),
                patch.object(probe.shutil, "which", return_value="claude"),
                patch.object(probe.subprocess, "run", return_value=account) as run,
            ):
                self.assertEqual(probe.claude_auth_profile(), profile)
                self.assertEqual(run.call_args.args[0], ["claude", "auth", "status"])
                environment = run.call_args.kwargs["env"]
                self.assertEqual(environment["CLAUDE_CONFIG_DIR"], str(profile))
                self.assertFalse(any(name.startswith("ANTHROPIC_") for name in environment))
                run.return_value = subprocess.CompletedProcess([], 1, stdout=b'{"loggedIn":false}')
                with self.assertRaisesRegex(RuntimeError, "Sign in with Claude Code"):
                    probe.claude_auth_profile()
