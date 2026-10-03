"""The pair probe must discriminate cryptographic coherence and reader stage."""

from pathlib import Path
import shutil
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import probe_identity_pair as pair


class IdentityPairProbeTests(unittest.TestCase):
    def test_signatures_distinguish_a_mixed_pair_from_each_coherent_pair(self):
        parent = pair.ROOT / "target" / "identity-pair-probe-tests"
        parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=parent) as workspace:
            old, new = (Path(workspace) / name for name in ("old", "new"))
            pair.generate_pair(old)
            pair.generate_pair(new)
            self.assertTrue(pair.pair_verifies(old))
            self.assertTrue(pair.pair_verifies(new))
            certificate = (new / "cert.der").read_bytes()
            shutil.copyfile(old / "cert.der", new / "cert.der")
            self.assertFalse(pair.pair_verifies(new))
            (new / "cert.der").write_bytes(certificate)
            self.assertTrue(pair.pair_verifies(new))

    def test_reader_stage_requires_positive_handshake_transport_evidence(self):
        self.assertTrue(pair.reader_attempted_handshake(
            'Error: Channel(Http(reqwest::Error { url: "http://127.0.0.1:9/v1/nodes/handshake" }))'))
        for output in (
            "Error: cannot parse key",
            "rb-node: could not load the workload certificate: mixed pair",
            'Error: Channel(Http(reqwest::Error { url: "http://127.0.0.1:9/v1/nodes/enroll" }))',
            "Error: connection refused",
        ):
            self.assertFalse(pair.reader_attempted_handshake(output), output)


if __name__ == "__main__":
    unittest.main()
