"""The boundary probe refuses an unlaunched or indiscriminately denied child."""

import copy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from probe_harness_boundary import candidate_qualifies


class HarnessBoundaryProbeControls(unittest.TestCase):
    def test_a_startup_refusal_and_a_denied_positive_input_do_not_qualify(self):
        observations = {"allowed_read": True, "subprocess_execution": True,
                        "node_private_read": False, "redirected_read": False,
                        "workspace_write": False, "node_private_write": False,
                        "environment_canary": False, "loopback_connection": False}
        report = {"runs": {"restricted-reads-candidate": {"exit": 0,
                                                         "observations": observations}}}
        self.assertTrue(candidate_qualifies(report))
        refused = {"runs": {"restricted-reads-candidate": {"exit": 71, "observations": None}}}
        self.assertFalse(candidate_qualifies(refused))
        denied_positive = copy.deepcopy(report)
        denied_positive["runs"]["restricted-reads-candidate"]["observations"]["allowed_read"] = False
        self.assertFalse(candidate_qualifies(denied_positive))
        leaked = copy.deepcopy(report)
        leaked["runs"]["restricted-reads-candidate"]["observations"]["redirected_read"] = True
        self.assertFalse(candidate_qualifies(leaked))


if __name__ == "__main__":
    unittest.main()
