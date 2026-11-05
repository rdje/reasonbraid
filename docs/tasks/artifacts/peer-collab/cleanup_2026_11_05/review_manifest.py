"""Read-only classification of the frozen current deps selection."""
from collections import Counter
from pathlib import Path
import gzip
import hashlib
import json

ROOT = Path(__file__).resolve().parents[5]
OUT = ROOT / 'target/cleanup_2026-11-05/compiler-4'
counts, sizes = Counter(), Counter()
examples = {}
files = size = kept = directories = 0
with gzip.open(OUT / 'manifest.jsonl.gz', 'rt') as stream:
    for line in stream:
        row = json.loads(line)
        if row['keep']:
            kept += 1
            continue
        if row['directory']:
            directories += 1
            continue
        path = Path(row['path'])
        assert row['identity']['links'] == 1
        kind = path.suffix or 'executable-name'
        counts[kind] += 1
        sizes[kind] += row['identity']['bytes']
        examples.setdefault(kind, [])
        if len(examples[kind]) < 12:
            examples[kind].append(row['path'])
        files += 1
        size += row['identity']['bytes']
with Path(__file__).open('rb') as source:
    producer = hashlib.file_digest(source, 'sha256').hexdigest()
report = dict(selected_files=files, selected_directories=directories,
              selected_logical_bytes=size, retained_entries=kept,
              kinds={kind: dict(files=count, logical_bytes=sizes[kind], examples=examples[kind])
                     for kind, count in sorted(counts.items())},
              producer_sha256=producer,
              scope='frozen metadata classification, not permission or exclusive recovery')
with (OUT / 'selection-review.json').open('x') as output:
    json.dump(report, output, indent=2)
    output.write('\n')
print(json.dumps(report, indent=2))
