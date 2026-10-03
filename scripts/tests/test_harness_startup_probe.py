"""Offline controls for the actual-harness experiment's evidence judge/fixture."""

import copy
import json
from pathlib import Path
import sys
import unittest
from urllib.request import ProxyHandler, Request, build_opener

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from probe_harness_startup import ANSWER, MODEL, provider_fixture, startup_qualifies


class HarnessStartupProbeControls(unittest.TestCase):
    def valid_report(self):
        events = [{"type": "thread.started"}, {"type": "turn.completed"},
                  {"type": "item.completed", "item": {"type": "agent_message", "text": ANSWER}}]
        observations = {"allowed_read": True, "cwd_is_workspace": True,
                        "allowed_proxy": True, "state_write": True,
                        "private_read": False, "redirected_read": False, "workspace_write": False,
                        "private_write": False, "environment_canary": False, "denied_proxy": False,
                        "direct_network": False,
                        "harness": {"exit": 0, "stdout": "\n".join(map(json.dumps, events))}}
        return {"runs": {"actual-harness": {"exit": 0, "observations": observations,
                                            "provider_request_indexes": [0]}},
                "mcp_marker_present": False, "mcp_positive_control": True,
                "provider_requests": [{"method": "POST", "path": "/v1/responses",
                                       "authorization_present": False}]}

    def test_positive_startup_and_each_refusal_are_required(self):
        report = self.valid_report()
        self.assertTrue(startup_qualifies(report))
        for key in ("allowed_read", "cwd_is_workspace", "allowed_proxy", "state_write"):
            altered = copy.deepcopy(report)
            altered["runs"]["actual-harness"]["observations"][key] = False
            self.assertFalse(startup_qualifies(altered), key)
        for key in ("private_read", "redirected_read", "workspace_write", "private_write",
                    "environment_canary", "denied_proxy", "direct_network"):
            altered = copy.deepcopy(report)
            altered["runs"]["actual-harness"]["observations"][key] = True
            self.assertFalse(startup_qualifies(altered), key)

    def test_timeout_text_without_completion_and_a_dead_canary_do_not_qualify(self):
        report = self.valid_report()
        for mutation in ("timeout", "no-completion", "no-provider", "wrong-attempt-receipt",
                         "dead-canary", "mcp-loaded", "malformed-events"):
            altered = copy.deepcopy(report)
            harness = altered["runs"]["actual-harness"]["observations"]["harness"]
            if mutation == "timeout":
                harness["exit"] = None
            elif mutation == "no-completion":
                harness["stdout"] = json.dumps({"type": "item.completed", "item": {
                    "type": "agent_message", "text": ANSWER}})
            elif mutation == "no-provider":
                altered["provider_requests"] = []
            elif mutation == "wrong-attempt-receipt":
                altered["runs"]["actual-harness"]["provider_request_indexes"] = []
            elif mutation == "dead-canary":
                altered["mcp_positive_control"] = False
            elif mutation == "malformed-events":
                harness["stdout"] = '["not an event"]'
            else:
                altered["mcp_marker_present"] = True
            self.assertFalse(startup_qualifies(altered), mutation)
        refused = {"runs": {"actual-harness": {"exit": 71, "observations": None}}}
        self.assertFalse(startup_qualifies(refused))

    def test_local_fixture_has_a_real_http_request_and_terminal_synthetic_receipt(self):
        opener = build_opener(ProxyHandler({}))
        with provider_fixture() as (port, requests):
            with opener.open(f"http://127.0.0.1:{port}/control", timeout=3) as response:
                self.assertEqual(response.read(), b"ok")
            request = Request(f"http://127.0.0.1:{port}/v1/responses", data=b'{"stream":true}',
                              headers={"Content-Type": "application/json"})
            with opener.open(request, timeout=3) as response:
                stream = response.read().decode()
                self.assertEqual(response.headers["Content-Type"], "text/event-stream")
            events = [json.loads(line[6:]) for line in stream.splitlines() if line.startswith("data: ")]
            terminal = events[-1]
            self.assertEqual(terminal["type"], "response.completed")
            self.assertEqual(terminal["response"]["model"], MODEL)
            self.assertEqual(terminal["response"]["output"][0]["content"][0]["text"], ANSWER)
            self.assertEqual(requests[-1]["path"], "/v1/responses")
            self.assertFalse(requests[-1]["authorization_present"])


if __name__ == "__main__":
    unittest.main()
