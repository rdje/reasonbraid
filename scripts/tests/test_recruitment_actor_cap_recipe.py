"""Original actor experiment and appended registration controls for recruitment_actor_cap_recipe.py."""
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'docs/tasks/artifacts/peer-collab'))
import recruitment_actor_cap_recipe as recipe
import recruitment_fixture_recipe as driver


class ActorCapRecipeControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.fixture = driver.GitSources(ROOT, driver.resolve(ROOT, 'REASONBRAID-REPAIR-0732')).read(recipe.FIXTURE)

    def test_original_three_controls_and_order_independent_last_slot_assertion_survive(self):
        body = recipe.experiment_source(self.fixture)
        self.assertEqual(len(body.splitlines()), 313)
        self.assertEqual(body.count(b'#[tokio::test]'), 3)
        self.assertIn(b'statuses.sort();', body)
        self.assertIn(b'assert_eq!(statuses, [200, 429]', body)
        self.assertIn(b'distinct_cross_tenant_actors_keep_separate_allowances', body)
        self.assertIn(b'reasonbraid_server::create_grant', body)
        self.assertIn(b'second_wait.blockers.contains(&blocker) || second_wait.blockers.contains(&first_wait.pid)', body)
        self.assertNotIn(b'actor_refusals', body)
        self.assertNotIn(b'distinct_actors_in_distinct_tenants_reach_inserts_concurrently', body)

    def test_changed_or_ambiguous_authored_seams_refuse(self):
        for source in (b'// actual second actor-lock wait\n' + self.fixture,
                       self.fixture.replace(b'struct Refusal {', b'struct Other {'),
                       self.fixture.replace(b'async fn distinct_actors_in_distinct_tenants_reach_inserts_concurrently()',
                                            b'async fn other()')):
            with self.subTest(source_bytes=len(source)), self.assertRaises(ValueError):
                recipe.experiment_source(source)

    def test_append_placement_preserves_the_original_prefix_and_requires_complete_source(self):
        profiles = b'use std::net::SocketAddr;\nmod existing;\n'
        before, after = driver.source_images(profiles, b'fn original() {}\n', recipe.MODULE,
                                             lambda raw: raw, placement='append')
        self.assertEqual(before, {driver.PROFILES: profiles})
        self.assertEqual(after[driver.PROFILES], profiles + (
            b'\n#[path = "support/recruitment_open_actor_cap.rs"]\nmod recruitment_open_actor_cap;\n'))
        for source, placement in [(profiles.rstrip(), 'append'), (profiles, 'unknown')]:
            with self.subTest(placement=placement), self.assertRaises(ValueError):
                driver.source_images(source, b'', recipe.MODULE, lambda raw: raw, placement=placement)


if __name__ == '__main__':
    unittest.main()
