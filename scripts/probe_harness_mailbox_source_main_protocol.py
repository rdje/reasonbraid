#!/usr/bin/env python3
"""Fixed actual main protocol refusals; no no-use/refund or Node authority."""
import json
import os
import sys

from probe_harness_mailbox_source_main import PROTOCOL_CASES, _run_case


def run():
    reports=[_run_case(case) for case in PROTOCOL_CASES]
    return {'scope':'actual-fixed-source-main-protocol-refusals',
            'diagnostic_qualified':all(value['diagnostic_qualified'] is True for value in reports),
            'cases':reports}


if __name__=='__main__':
    if len(sys.argv)!=1:raise SystemExit('fixed source-main protocol diagnostic accepts no selectors')
    os.umask(0o077)
    result=run();print(json.dumps(result,indent=2,sort_keys=True));raise SystemExit(0 if result['diagnostic_qualified'] else 1)
