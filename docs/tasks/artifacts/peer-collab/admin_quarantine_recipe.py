#!/usr/bin/env python3
"""Recover the original four R0750 quarantine cases from authored source."""
from pathlib import Path
import re
import sys

import recruitment_fixture_recipe as driver

ROOT = Path(__file__).resolve().parents[4]
MAIN = 'crates/reasonbraid-server/tests/administrative_effects.rs'
FIXTURE = driver.SUPPORT + 'admin_quarantine_retirement.rs'
MODULE = 'admin_quarantine_retirement'


def experiment_source(authored):
    text = authored.decode()
    terminal = '\n// Shared holders discriminate accidental over-serialization: quarantine changes\n'
    if text.count(terminal) != 1:
        raise ValueError('exact later Shared-holder control boundary required')
    return text[:text.index(terminal)].encode()


def without_new_file_index(patch):
    """The historical publisher kept the main index but omitted the new-file index."""
    name = driver.SUPPORT + MODULE + '.rs'
    header = f'diff --git a/{name} b/{name}\nnew file mode 100644\n'.encode()
    if patch.count(header) != 1:
        raise ValueError('exact one original new-module header required')
    before, tail = patch.split(header)
    index, separator, body = tail.partition(b'\n')
    if not separator or not re.fullmatch(rb'index 00000000\.\.[0-9a-f]{8}', index):
        raise ValueError('exact native new-module index required before historical formatting')
    return before + header + body


CONFIGURATION = dict(base_unit='REASONBRAID-DOC-0284', authored_unit='REASONBRAID-REPAIR-0750',
                     fixture=FIXTURE, module=MODULE, transform=experiment_source,
                     placement='append', blank_context=True, main_source=MAIN,
                     patch_transform=without_new_file_index)


def generate(root, destination):
    return driver.generate(root, destination, **CONFIGURATION)


if __name__ == '__main__':
    raise SystemExit(driver.main(ROOT, sys.argv[1:], Path(__file__).name, **CONFIGURATION))
