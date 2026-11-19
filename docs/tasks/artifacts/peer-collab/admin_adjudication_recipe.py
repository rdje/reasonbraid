#!/usr/bin/env python3
"""Recover DOC0305's original adjudication cases from authored R0759 source."""
import argparse
from pathlib import Path
import re

import recruitment_fixture_recipe as driver

ROOT = Path(__file__).resolve().parents[4]
MAIN = 'crates/reasonbraid-server/tests/administrative_effects.rs'
FIXTURE = driver.SUPPORT + 'admin_adjudication_retirement.rs'
MODULE = 'admin_adjudication_retirement_baseline'


def experiment_source(authored):
    text = authored.decode()
    terminal = '\nasync fn hold_shared(pool: &PgPool, tenant: TenantId) -> HeldTarget {\n'
    if text.count(terminal) != 1:
        raise ValueError('exact later adjudication Shared-holder boundary required')
    return text[:text.index(terminal)].encode()


def historical_index_width(patch):
    """The original Git publisher used seven-character blob abbreviations."""
    main_header = f'diff --git a/{MAIN} b/{MAIN}\n'.encode()
    name = driver.SUPPORT + MODULE + '.rs'
    module_header = f'diff --git a/{name} b/{name}\nnew file mode 100644\n'.encode()
    if not patch.startswith(main_header) or patch.count(module_header) != 1:
        raise ValueError('exact original two-file headers required')
    main, module = patch[len(main_header):].split(module_header)
    rendered = []
    for section, pattern, mode in (
            (main, rb'index ([0-9a-f]{8})\.\.([0-9a-f]{8}) 100644', b' 100644'),
            (module, rb'index (00000000)\.\.([0-9a-f]{8})', b'')):
        index, separator, body = section.partition(b'\n')
        match = re.fullmatch(pattern, index)
        if not separator or match is None:
            raise ValueError('exact eight-character native index required before historical formatting')
        rendered.append(b'index ' + match[1][:7] + b'..' + match[2][:7] + mode + b'\n' + body)
    return main_header + rendered[0] + module_header + rendered[1]


CONFIGURATION = dict(
    base_unit='REASONBRAID-DOC-0304 (leaf PEER-COLLAB.4.3.2.2.2.3.20.6.4.4.4.3.2):',
    authored_unit='REASONBRAID-REPAIR-0759 (leaf PEER-COLLAB.4.3.2.2.2.3.20.6.4.5.2):',
    fixture=FIXTURE, module=MODULE, transform=experiment_source,
    placement='append', blank_context=True, main_source=MAIN,
    patch_transform=historical_index_width)


def generate(root, destination, *, source_history='HEAD'):
    return driver.generate(root, destination, source_history=source_history, **CONFIGURATION)


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source-history', default='HEAD', metavar='FULL_COMMIT',
                        help='explicit available authored history; leaves the current HEAD unchanged')
    parser.add_argument('output', metavar='target/FRESH/baseline.patch')
    arguments = parser.parse_args(arguments)
    return driver.main(ROOT, [arguments.output], Path(__file__).name,
                       source_history=arguments.source_history, **CONFIGURATION)


if __name__ == '__main__':
    raise SystemExit(main())
