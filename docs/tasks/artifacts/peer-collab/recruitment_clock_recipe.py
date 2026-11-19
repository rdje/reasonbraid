#!/usr/bin/env python3
"""Recover the original finite directory-consent clock controls from authored source."""
from pathlib import Path
import sys

from recruitment_close_guard_recipe import replace_one
import recruitment_fixture_recipe as driver

ROOT = Path(__file__).resolve().parents[4]
FIXTURE = 'crates/reasonbraid-server/tests/support/recruitment_open_clock_coordination.rs'
MODULE = 'recruitment_open_clock_baseline'


def experiment_source(authored):
    text = replace_one(authored.decode(),
        '//! Ordinary guarded-open controls adapted from the immutable historical producer.\n',
        '//! Temporary public baseline for directory consent after open serialization.\n')
    for name in ('past_expiry', 'finite_pair', 'set_expiry'):
        text = replace_one(text, f'pub(super) async fn {name}(', f'async fn {name}(')
    return replace_one(text, 'open clock coordination', 'open clock baseline').encode()


CONFIGURATION = dict(base_unit='REASONBRAID-REPAIR-0725', authored_unit='REASONBRAID-REPAIR-0730',
                     fixture=FIXTURE, module=MODULE, transform=experiment_source)


def generate(root, destination):
    return driver.generate(root, destination, **CONFIGURATION)


if __name__ == '__main__':
    raise SystemExit(driver.main(ROOT, sys.argv[1:], Path(__file__).name, **CONFIGURATION))
