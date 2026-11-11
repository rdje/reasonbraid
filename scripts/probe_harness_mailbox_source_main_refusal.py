#!/usr/bin/env python3
"""Actual unchanged-main TLS/reflection refusals; no internal receipt invention."""
import json
import os
import sys
from probe_harness_mailbox_source_main import TLS_CASES, _run_case


def run():
    cases=[_run_case(case) for case in TLS_CASES]
    return {'scope':'actual-fixed-source-main-tls-reflection-refusals',
            'diagnostic_qualified':all(value['diagnostic_qualified'] is True for value in cases),'cases':cases}


if __name__=='__main__':
    if len(sys.argv)!=1:raise SystemExit('fixed source-main TLS refusal diagnostic accepts no selectors')
    os.umask(0o077)
    result=run();print(json.dumps(result,indent=2,sort_keys=True));raise SystemExit(0 if result['diagnostic_qualified'] else 1)
