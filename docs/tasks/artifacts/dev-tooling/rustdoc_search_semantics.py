"""Compare every decoded native search row under an explicit ID bijection."""
from collections import defaultdict
import copy, hashlib, json
from pathlib import Path
BASE = Path(__file__).resolve().parents[4] / 'target/dev_tooling/docs_confirmation/browser_search'
BEFORE = json.loads((BASE / 'prior_index.json').read_text())
AFTER = json.loads((BASE / 'fresh_index.json').read_text())

def verify(a, b):
    assert a['count'] == b['count'] and a['census'] == b['census']
    assert a['crates'] == b['crates']
    n = a['count']
    old = a['columns']
    new = b['columns']
    assert set(old) == set(new)
    assert all((len(column) == n for column in old.values()))
    assert all((len(column) == n for column in new.values()))
    assert old['names'] == new['names']
    buckets = []
    for columns in (old, new):
        groups = defaultdict(list)
        for i, (name, path) in enumerate(zip(columns['names'], columns['paths'])):
            groups[json.dumps([name, path], sort_keys=True)].append(i)
        buckets.append(groups)
    left, right = buckets
    assert left.keys() == right.keys()
    p = {}
    for key, ids in left.items():
        candidates = right[key]
        assert len(ids) == len(candidates)
        fixed = set(ids) & set(candidates)
        p.update(((i, i) for i in fixed))
        p.update(zip(sorted(set(ids) - fixed), sorted(set(candidates) - fixed)))
    assert set(p) == set(range(n)) and set(p.values()) == set(range(n))

    def canonical(value, permutation):
        if isinstance(value, list):
            return [canonical(v, permutation) for v in value]
        if not isinstance(value, dict):
            return value
        # Native shared-metadata readback has two zero-detail encodings.
        # Only these exact forms collapse; inverted memberships stay checked.
        if set(value) == {'functionSignature', 'paramNames', 'elemCount'}:
            empty = {'inputs': [], 'output': [], 'where_clause': []}
            if value['elemCount'] == 0 and value['paramNames'] == [] and (value['functionSignature'] in (None, empty)):
                return {'functionSignature': None, 'paramNames': [], 'elemCount': 0}
        if set(value) == {'$bitmap'}:
            return {'$bitmap': sorted((permutation.get(i, i) for i in value['$bitmap']))}
        if set(value) == {'$map'}:
            pairs = [[permutation.get(k, k) if type(k) is int else k, canonical(v, permutation)] for k, v in value['$map']]
            return {'$map': sorted(pairs, key=lambda pair: json.dumps(pair[0]))}
        return {k: permutation.get(v, v) if k == 'id' and type(v) is int else canonical(v, permutation) for k, v in value.items()}
    for i in range(n):
        j = p[i]
        assert old['paths'][i] == new['paths'][j], ('path', i, j)
        assert old['descriptions'][i] == new['descriptions'][j], ('description', i, j)
        entry = copy.deepcopy(old['entries'][i])
        if entry is not None:
            for field in ('krate', 'modulePath', 'exactModulePath', 'parent', 'traitParent'):
                if entry[field] is not None:
                    entry[field] = p[entry[field]]
        assert entry == new['entries'][j], ('entry', i, j, entry, new['entries'][j])
        if canonical(old['functions'][i], p) != canonical(new['functions'][j], {}):
            (BASE / 'first_function_mismatch.json').write_text(json.dumps(dict(id=i, name=old['names'][i], permutation={k: v for k, v in p.items() if k != v}, before=canonical(old['functions'][i], p), after=canonical(new['functions'][j], {})), indent=2) + '\n')
            raise AssertionError(('function', i, j))
        assert canonical(old['types'][i], p) == canonical(new['types'][j], {}), ('type', i, j)
    assert a['queries'] == b['queries'], 'public search result differences'
    no_info = [i for i in range(n) if old['functions'][i] != new['functions'][p[i]] and canonical(old['functions'][i], p) == {'functionSignature': None, 'paramNames': [], 'elemCount': 0}]
    memberships = []
    for columns, ids in ((old, set(no_info)), (new, {p[i] for i in no_info})):
        counts = {i: 0 for i in ids}
        for item in columns['types']:
            if item is None:
                continue
            for bitmap in item['invertedFunctionInputsIndex'] + item['invertedFunctionOutputIndex']:
                for i in ids.intersection(bitmap['$bitmap']):
                    counts[i] += 1
        memberships.append(counts)
    assert {p[i]: count for i, count in memberships[0].items()} == memberships[1]
    (BASE / 'no_information_memberships.json').write_text(json.dumps(memberships, indent=2) + '\n')
    (BASE / 'no_information_rows.json').write_text(json.dumps(no_info) + '\n')
    return {i: j for i, j in p.items() if i != j}
permutation = verify(BEFORE, AFTER)
print('permuted IDs', permutation)
faults = []
for label in ('path', 'parent', 'signature', 'bitmap', 'description', 'query', 'missing_name'):
    candidate = copy.deepcopy(AFTER)
    columns = candidate['columns']
    if label == 'path':
        i = next((i for i, v in enumerate(columns['paths']) if v is not None))
        columns['paths'][i]['modulePath'] += '::corrupt'
    elif label == 'parent':
        i = next((i for i, v in enumerate(columns['entries']) if v is not None))
        columns['entries'][i]['parent'] = 0
    elif label == 'signature':
        i = next((i for i, v in enumerate(columns['functions']) if v is not None))
        columns['functions'][i]['paramNames'].append('corrupt')
    elif label == 'bitmap':
        for data in columns['types']:
            if data is None:
                continue
            bitmaps = data['invertedFunctionInputsIndex'] + data['invertedFunctionOutputIndex']
            target = next((v for v in bitmaps if v['$bitmap']), None)
            if target is not None:
                target['$bitmap'].pop()
                break
        else:
            raise AssertionError('no bitmap fault site')
    elif label == 'description':
        i = next((i for i, v in enumerate(columns['descriptions']) if v))
        columns['descriptions'][i] += 'corrupt'
    elif label == 'query':
        candidate['queries']['TenantId']['others'][0]['href'] = 'absent.html'
    else:
        columns['names'].pop()
    try:
        verify(BEFORE, candidate)
    except AssertionError:
        faults.append(label)
    else:
        raise AssertionError('missed semantic corruption ' + label)
result = dict(returncode=0, all_rows_semantically_equal=True, ids=BEFORE['count'], census=BEFORE['census'], permutation=permutation, all_reference_remapping_exact=True, ordered_query_tables_equal=len(BEFORE['queries']), crates=BEFORE['crates'], copied_faults_refused=faults, prior_dump_sha256=hashlib.sha256((BASE / 'prior_index.json').read_bytes()).hexdigest(), fresh_dump_sha256=hashlib.sha256((BASE / 'fresh_index.json').read_bytes()).hexdigest(), no_information_rows=json.loads((BASE / 'no_information_rows.json').read_text()), no_information_type_memberships_preserved=True, scope='complete decoded search columns under explicit ID bijection and native absent/empty no-information equivalence;all recorded engine query tables; no full browser/remote claim')
(BASE / 'semantic_verified.json').write_text(json.dumps(result, indent=2) + '\n')
print(json.dumps(result, indent=2))
