"""Replace one historical adjudication archive while preserving other custody."""
import json
from pathlib import Path
import subprocess
import tempfile

import adjudication_archive_source as source

ARCHIVE_NAME = 'admin_adjudication_retirement_baseline.patch'
SOURCE_FILES = (*source.SOURCE_FILES, 'docs/tasks/artifacts/peer-collab/adjudication_history_source.py')


def prepare_archive(root, destination, receipt=None):
    regeneration = source.prepare(root, receipt)
    entry = source.materialize(root, destination, regeneration)
    return regeneration, entry


def historical_inputs(root, historical, revision, git, archive):
    selected = [name for name in historical if Path(name).name == ARCHIVE_NAME]
    if len(historical) != 22 or len(selected) != 1:
        raise ValueError('twenty-two historical archives with one adjudication entry required')
    selected = selected[0]
    source.archive_path(root, archive)
    expected = {key: archive[key] for key in ('bytes', 'sha256')}
    if historical[selected] != expected:
        raise ValueError('regenerated archive differs from the historical adjudication identity')
    result = {}
    for name, previous in historical.items():
        if name == selected:
            continue
        body = git('show', revision + ':' + name)
        if source.identity(body) != previous or source.identity((root / name).read_bytes()) != previous:
            raise ValueError('other historical archive changed: ' + name)
        result[name] = previous
    if archive['path'] in result:
        raise ValueError('regenerated archive destination collides with another historical entry')
    result[archive['path']] = expected
    return result


def producer_inputs(root, consumer):
    return {name: source.identity((root / name).read_bytes()) for name in (*SOURCE_FILES, consumer)}


def source_only(root, destination, consumer):
    output = source.output_path(root, Path(destination))
    if output.exists() or output.is_symlink():
        raise ValueError('fresh historical archive source receipt required')
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='adjudication-history-'))
    receipt = {'qualified': False, 'work': work.relative_to(root).as_posix(), 'consumer': consumer,
               'scope': 'Archive-only preparation and target custody; no complete historical bank, '
                        'native reconsumption, reference build, Rust or PostgreSQL execution.'}
    try:
        sources = producer_inputs(root, consumer)
        receipt['source_inputs'] = sources
        regeneration, entry = prepare_archive(root, (work / ARCHIVE_NAME).relative_to(root),
            (work / 'archive.json').relative_to(root))
        receipt.update(archive_source=regeneration, bank_archive=entry)
        source.archive_path(root, entry)
        if producer_inputs(root, consumer) != sources:
            raise ValueError('historical archive preparation sources changed')
        receipt['qualified'] = True
    except (OSError, ValueError, AssertionError, subprocess.SubprocessError) as error:
        receipt['error'] = str(error)
        raise
    finally:
        with output.open('x') as stream:
            json.dump(receipt, stream, indent=2)
            stream.write('\n')
    return receipt
