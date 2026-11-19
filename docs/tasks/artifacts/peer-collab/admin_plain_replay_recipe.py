#!/usr/bin/env python3
"""Recover DOC0288's original four plain-replay cases from authored R0753."""
from pathlib import Path
import sys

import recruitment_fixture_recipe as driver

ROOT = Path(__file__).resolve().parents[4]
MAIN = 'crates/reasonbraid-server/tests/administrative_effects.rs'
FIXTURE = driver.SUPPORT + 'admin_plain_replay_retirement.rs'
MODULE = 'admin_plain_replay_retirement'


def experiment_source(authored):
    text = authored.decode()
    terminal = '\n// Shared holders discriminate accidental over-serialization: plain replay changes\n'
    if text.count(terminal) != 1:
        raise ValueError('exact later plain-replay Shared-holder boundary required')
    return text[:text.index(terminal)].encode()


CONFIGURATION = dict(base_unit='REASONBRAID-DOC-0287', authored_unit='REASONBRAID-REPAIR-0753',
                     fixture=FIXTURE, module=MODULE, transform=experiment_source,
                     placement='append', blank_context=True, main_source=MAIN)


def generate(root, destination):
    return driver.generate(root, destination, **CONFIGURATION)


if __name__ == '__main__':
    raise SystemExit(driver.main(ROOT, sys.argv[1:], Path(__file__).name, **CONFIGURATION))
