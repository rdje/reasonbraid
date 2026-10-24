"""Check the three exact retained prune DELETE predicates at the named checkpoint."""
from pathlib import Path
import hashlib
import json
import re

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/peer_prune_r0757/repair'
raw = (ROOT / 'crates/reasonbraid-server/src/authority/node_admin.rs').read_bytes()
start = raw.index(b'            let at = tx.database_now()', raw.index(b'pub(crate) async fn prune_node_inbox_in_one_transaction'))
end = raw.index(b'/// The per-command operation', start)
body = raw[start:end]
assert len(body) == 7653
assert hashlib.sha256(body).hexdigest() == '9da559adbb4df759fc552781f305ac9c6a780ad6e876f5e5bc7dcccfbd01459b'
# This bounded, hash-pinned Rust source uses continued strings and trailing commas.
queries = re.findall(rb'sqlx::query\(\s*"(DELETE FROM node_inbox(?:\\.|[^"\\])*)"\s*,?\s*\)', body, re.S)
assert len(queries) == 3, 'refuse incomplete parsing rather than reporting zero predicates'
queries = [re.sub(rb'\\\n\s*', b' ', query).decode() for query in queries]
assert all('quarantined_at IS NULL' in query and 'offered_at' not in query for query in queries)
assert 'acknowledged_at IS NOT NULL' in queries[0]
assert all('acknowledged_at IS NULL' in query for query in queries[1:])
assert "g.status = 'active'" in queries[1] and 'g.expires_at <= $3' in queries[1]
assert "g.status <> 'active'" in queries[2]
assert 'g.revoked_at IS NOT NULL' in queries[2] and 'g.revoked_at <= $3' in queries[2]
report = dict(body_bytes=len(body), body_sha256=hashlib.sha256(body).hexdigest(),
              delete_queries=queries, query_count=3, offered_at_occurrences=0,
              qualifier=dict(bytes=Path(__file__).stat().st_size, sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest()),
              scope='three exact prune DELETE predicates; source contract, no new native offered-row outcome')
(OUT / 'retention_source_census.json').write_text(json.dumps(report, indent=2) + '\n')
print('Three exact DELETE predicates qualify receipt/grant-clock classes; zero offered_at predicates in this bounded source')
