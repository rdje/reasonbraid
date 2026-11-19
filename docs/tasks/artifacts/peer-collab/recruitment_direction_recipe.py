#!/usr/bin/env python3
"""Recover the selected-foreign-offer direction baseline from authored source."""
from pathlib import Path
import sys

import recruitment_fixture_recipe as driver

ROOT = Path(__file__).resolve().parents[4]
FIXTURE = 'crates/reasonbraid-server/tests/support/recruitment_open_direction_coordination.rs'
MODULE = 'recruitment_open_direction_baseline'


def experiment_source(authored):
    text = authored.decode()
    for checked, original, count in (
            ('//! Ordinary guarded-open controls adapted from the immutable historical producer.\n',
             "//! Temporary public baseline at a selected foreign offer's INSERT boundary.\n", 1),
            ('open_direction_coordination_pause', 'open_direction_baseline_pause', 5),
            ('wait.query.contains("INSERT INTO recruitment_offers")',
             'wait.query.starts_with("INSERT INTO recruitment_offers")', 1),
            ('open direction coordination', 'open direction baseline', 1)):
        if text.count(checked) != count:
            raise ValueError('exact authored direction transformation extent required')
        text = text.replace(checked, original)
    # WriterFirst has a third, unchanged zero-admission assertion. Only the
    # two held earlier-open branches had visible admissions in the original.
    for branch in ('Order::Live', 'Order::OpenFirst(side)'):
        checked = (f'        {branch} => {{\n'
                   '            assert_eq!(during.effects, (0, 0));\n'
                   '            assert_eq!(during.invitations, (0, 0));\n')
        if text.count(checked) != 1:
            raise ValueError('one exact authored held-open admission branch required')
        text = text.replace(checked, checked.replace('invitations, (0, 0)', 'invitations, (1, 0)'))
    return text.encode()


CONFIGURATION = dict(base_unit='REASONBRAID-REPAIR-0726', authored_unit='REASONBRAID-REPAIR-0730',
                     fixture=FIXTURE, module=MODULE, transform=experiment_source)


def generate(root, destination):
    return driver.generate(root, destination, **CONFIGURATION)


if __name__ == '__main__':
    raise SystemExit(driver.main(ROOT, sys.argv[1:], Path(__file__).name, **CONFIGURATION))
