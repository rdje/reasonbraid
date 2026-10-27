"""Actual isolated native probe, with exact ownership and pipe negative control."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from probe_guest_reply_fd_transfer import observe


class GuestReplyFdProbeControls(unittest.TestCase):
    def test_reports_actual_receive_disposition_and_drains_only_owned_native_rights(self):
        value = observe()
        self.assertEqual(value['protocol'],1)
        rows = {row['mode']:row for row in value['observations']}
        self.assertEqual(set(rows),{'recv','recvmsg-zero','recvmsg-rights','pipe'})
        for row in rows.values():
            self.assertTrue(row['data_matches'])
            self.assertTrue(row['originals_unchanged'])
            self.assertTrue(row['received_drained'])
            self.assertEqual(row['new_before_receive'],0)
            self.assertIn(row['new_after_receive'],(0,2))
            self.assertLessEqual(row['inheritable_received'],row['new_after_receive'])
        self.assertEqual(rows['recvmsg-rights']['reported_rights'],2)
        self.assertEqual(rows['recvmsg-rights']['new_after_receive'],2)
        self.assertEqual(rows['pipe']['new_after_receive'],0)
        self.assertEqual(rows['pipe']['reported_rights'],0)
        # Plain/zero-buffer recv observations are deliberately not declared safe.
        # The caller consumes each platform's actual result before qualification.
        print(value)


if __name__ == '__main__':
    unittest.main()
