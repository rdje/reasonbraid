-- 0119_site_host_place_action.sql — PHASE-8.5.3.2.2 (REASONBRAID-DOC-0212):
-- placing a host in a declared region becomes a named site-operator capability.
--
-- Migration 0118 gave a host a region and made dispatch route from the site's
-- home region to it. Where a host sits decides where its nodes' work may go, so
-- placing one is site configuration, the shape `region_declare` has.
-- `tests/site_authority.rs::every_site_action_the_code_authorizes_can_be_granted`
-- fails if this list and `site_authority::Action` disagree.
ALTER TABLE public.site_boundaries DROP CONSTRAINT site_boundaries_actions_check;
ALTER TABLE public.site_boundaries ADD CONSTRAINT site_boundaries_actions_check CHECK (
    array_ndims(actions) = 1 AND cardinality(actions) > 0
    AND array_position(actions, NULL) IS NULL
    AND actions <@ ARRAY['registry_inspect', 'adapter_allow', 'adapter_revoke',
                         'region_declare', 'region_pair', 'region_unpair',
                         'evidence_expire', 'workflow_register', 'policy_register',
                         'evaluation_record', 'gate_evaluate', 'charter_register',
                         'resolver_register', 'host_place']::TEXT[]
);

ALTER TABLE public.site_grants DROP CONSTRAINT site_grants_actions_check;
ALTER TABLE public.site_grants ADD CONSTRAINT site_grants_actions_check CHECK (
    array_ndims(actions) = 1 AND cardinality(actions) > 0
    AND array_position(actions, NULL) IS NULL
    AND actions <@ ARRAY['registry_inspect', 'adapter_allow', 'adapter_revoke',
                         'region_declare', 'region_pair', 'region_unpair',
                         'evidence_expire', 'workflow_register', 'policy_register',
                         'evaluation_record', 'gate_evaluate', 'charter_register',
                         'resolver_register', 'host_place']::TEXT[]
);
