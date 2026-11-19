#!/usr/bin/env python3
"""Recover DOC0302's original seven window cases from authored R0758 source."""
from pathlib import Path
import sys

import recruitment_fixture_recipe as driver

ROOT = Path(__file__).resolve().parents[4]
MAIN = 'crates/reasonbraid-server/tests/node_inbox.rs'
FIXTURE = driver.SUPPORT + 'prune_window.rs'
MODULE = 'prune_window'


def experiment_source(authored):
    text = authored.decode()
    terminal = '\n#[tokio::test]\nasync fn h_supported_bc_window()'
    if text.count(terminal) != 1 or 'async fn i_store_boundary_codec()' not in text[text.index(terminal):]:
        raise ValueError('exact later BC/binary-codec controls required')
    text = text[:text.index(terminal)].rstrip() + '\n'
    text = driver.replace_one(text,
        '//! Matched prune-window controls, promoted from DOC0302 for R0758.',
        '//! Temporary matched HTTP window controls for DOC0302; archive before running.')
    helper = 'fn assert_receipts_and_state('
    tests = '#[tokio::test]\nasync fn a_negative()'
    if text.count(helper) != 1 or text.count(tests) != 1:
        raise ValueError('exact later state helper and first original test required')
    start, end = text.index(helper), text.index(tests)
    if end <= start:
        raise ValueError('later state helper must precede original tests')
    text = text[:start] + text[end:]
    text = driver.replace_one(text, '    assert_receipts_and_state(&observation, desired_status);\n', '')
    begin = '    let observation = '
    end = ';\n    println!("PRUNE_WINDOW_JSON {observation}");\n'
    if text.count(begin) != 1 or text.count(end) != 1:
        raise ValueError('exact promoted observation binding/print required')
    start, stop = text.index(begin), text.index(end)
    payload = text[start + len(begin):stop]
    if not payload.startswith('json!({"case":') or not payload.endswith('"recovered": recovered})'):
        raise ValueError('complete original observation payload required')
    text = text[:start] + '    println!(\n        "PRUNE_WINDOW_JSON {}",\n        ' + payload + '\n    );\n' + text[stop + len(end):]
    return text.encode()


CONFIGURATION = dict(base_unit='REASONBRAID-DOC-0301', authored_unit='REASONBRAID-REPAIR-0758',
                     fixture=FIXTURE, module=MODULE, transform=experiment_source,
                     main_source=MAIN, blank_context=True)


def generate(root, destination):
    return driver.generate(root, destination, **CONFIGURATION)


if __name__ == '__main__':
    raise SystemExit(driver.main(ROOT, sys.argv[1:], Path(__file__).name, **CONFIGURATION))
