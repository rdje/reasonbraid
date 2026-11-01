#!/usr/bin/env python3
"""Compare the selected receipt control's serde_json Debug snapshot assertion.

Owner: PEER-COLLAB.4.4.4.3.2.2. Read-only diagnostic for retained native output.
Parses Debug tokens without evaluating code or altering participant strings.
"""
import json
from pathlib import Path
import sys


class DebugValue:
    def __init__(self, text):
        self.text, self.at = text, 0

    def space(self):
        while self.at < len(self.text) and self.text[self.at].isspace():
            self.at += 1

    def take(self, token):
        self.space()
        if not self.text.startswith(token, self.at):
            raise ValueError(f"expected {token!r} at {self.at}")
        self.at += len(token)

    def string(self):
        self.space()
        value, end = json.JSONDecoder().raw_decode(self.text, self.at)
        if not isinstance(value, str):
            raise ValueError("expected quoted string")
        self.at = end
        return value

    def value(self):
        self.space()
        if self.text.startswith('String(', self.at):
            self.take('String(')
            value = self.string()
            self.take(')')
            return value
        for prefix in ('Number(', 'Bool('):
            if self.text.startswith(prefix, self.at):
                self.take(prefix)
                end = self.text.index(')', self.at)
                value = json.loads(self.text[self.at:end])
                self.at = end + 1
                return value
        if self.text.startswith('Null', self.at):
            self.take('Null')
            return None
        if self.text.startswith(('Array [', '['), self.at):
            self.take('Array [' if self.text.startswith('Array [', self.at) else '[')
            result = []
            self.space()
            while not self.text.startswith(']', self.at):
                if result:
                    self.take(',')
                result.append(self.value())
                self.space()
            self.take(']')
            return result
        self.take('Object {')
        result = {}
        self.space()
        while not self.text.startswith('}', self.at):
            if result:
                self.take(',')
            key = self.string()
            self.take(':')
            if key in result:
                raise ValueError("duplicate object key")
            result[key] = self.value()
            self.space()
        self.take('}')
        return result


def differences(left, right, path='$'):
    if type(left) is not type(right):
        yield path, left, right
    elif isinstance(left, dict):
        if left.keys() != right.keys():
            yield path + '.keys', sorted(left), sorted(right)
        for key in sorted(left.keys() & right.keys()):
            yield from differences(left[key], right[key], path + '.' + key)
    elif isinstance(left, list):
        if len(left) != len(right):
            yield path + '.length', len(left), len(right)
        for i, (a, b) in enumerate(zip(left, right)):
            yield from differences(a, b, f'{path}[{i}]')
    elif left != right:
        yield path, left, right


def main():
    if len(sys.argv) != 2:
        raise SystemExit("usage: diagnose_receipt_snapshot.py NATIVE_LOG")
    sides = {}
    for line in Path(sys.argv[1]).read_text().splitlines():
        for name in ('left', 'right'):
            if line.lstrip().startswith(name + ':'):
                if name in sides:
                    raise ValueError('more than one snapshot assertion')
                parser = DebugValue(line.split(':', 1)[1])
                sides[name] = parser.value()
                parser.space()
                if parser.at != len(parser.text):
                    raise ValueError('unparsed suffix')
    if set(sides) != {'left', 'right'}:
        raise ValueError('missing assertion sides')
    result = list(differences(sides['left'], sides['right']))
    for value in sides.values():
        value[3].sort(key=lambda row: row['command_id'])
    by_command = list(differences(sides['left'], sides['right']))
    print(json.dumps({'differences': result,
                      'accounting_sorted_differences': by_command},
                     indent=2, ensure_ascii=False))


if __name__ == '__main__':
    main()
