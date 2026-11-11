#!/usr/bin/env python3
"""Actual main pending POST cleanup; original unknown row remains unchanged."""
import json
import os
import sys
from probe_harness_mailbox_source_main import _run_case


def run():
    report=_run_case('cleanup-pending')
    return {'scope':'actual-main-pending-post-cleanup-diagnostic',
        'diagnostic_qualified':report['diagnostic_qualified'],'case':report}


if __name__=='__main__':
    if len(sys.argv)!=1:
        raise SystemExit('fixed main pending-cleanup diagnostic accepts no selectors')
    os.umask(0o077)
    result=run()
    print(json.dumps(result,indent=2,sort_keys=True))
    raise SystemExit(0 if result['diagnostic_qualified'] else 1)
