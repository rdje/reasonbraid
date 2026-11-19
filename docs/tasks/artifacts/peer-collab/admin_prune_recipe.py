#!/usr/bin/env python3
"""Recover DOC0299's original four prune cases from authored R0757 source."""
from pathlib import Path
import re
import sys

import recruitment_fixture_recipe as driver

ROOT = Path(__file__).resolve().parents[4]
MAIN = 'crates/reasonbraid-server/tests/administrative_effects.rs'
FIXTURE = driver.SUPPORT + 'admin_prune_retirement.rs'
MODULE = 'admin_prune_retirement'


def experiment_source(authored):
    text = authored.decode()
    terminal = '\nasync fn hold_shared(pool: &PgPool, tenant: TenantId) -> HeldTarget {\n'
    if text.count(terminal) != 1:
        raise ValueError('exact later prune Shared-holder boundary required')
    return text[:text.index(terminal)].encode()


def historical_headers(patch):
    """Match the original difflib publisher without changing any source payload."""
    main_header = f'diff --git a/{MAIN} b/{MAIN}\n'.encode()
    module_header = f'diff --git a/{FIXTURE} b/{FIXTURE}\nnew file mode 100644\n'.encode()
    if not patch.startswith(main_header) or patch.count(module_header) != 1:
        raise ValueError('exact original two-file headers required')
    main, module = patch[len(main_header):].split(module_header)
    rendered = []
    for section, index_pattern, hunk in (
            (main, rb'index [0-9a-f]{8}\.\.[0-9a-f]{8} 100644', b'@@ -1983,3 +1983,6 @@'),
            (module, rb'index 00000000\.\.[0-9a-f]{8}', b'@@ -0,0 +1,660 @@')):
        index, separator, body = section.partition(b'\n')
        if not separator or not re.fullmatch(index_pattern, index):
            raise ValueError('exact native index required before historical formatting')
        if sum(line.startswith(b'@@ ') for line in body.splitlines()) != 1:
            raise ValueError('exact one original hunk per source required')
        body, count = re.subn(rb'(?m)^' + re.escape(hunk) + rb'[^\n]*\n', hunk + b'\n', body)
        if count != 1:
            raise ValueError('exact original hunk range required')
        rendered.append(body)
    return main_header + rendered[0] + module_header + rendered[1]


CONFIGURATION = dict(base_unit='REASONBRAID-DOC-0298', authored_unit='REASONBRAID-REPAIR-0757',
                     fixture=FIXTURE, module=MODULE, transform=experiment_source,
                     placement='append', blank_context=True, main_source=MAIN,
                     patch_transform=historical_headers)


def generate(root, destination):
    return driver.generate(root, destination, **CONFIGURATION)


if __name__ == '__main__':
    raise SystemExit(driver.main(ROOT, sys.argv[1:], Path(__file__).name, **CONFIGURATION))
