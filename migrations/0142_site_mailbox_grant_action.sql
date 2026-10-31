-- R1117 / PEER-COLLAB.4.4.3.7.3.2.1: explicit mailbox Handle issuer capability.
-- expand-safe: append one site action, retaining all old scope values.
-- No authority is seeded; current/future default boundaries/grants are unchanged.
ALTER TABLE public.site_boundaries DROP CONSTRAINT site_boundaries_actions_check;
-- expand-safe: widened replacement retains every old boundary action and predicate.
ALTER TABLE public.site_boundaries ADD CONSTRAINT site_boundaries_actions_check CHECK (
    array_ndims(actions) = 1 AND cardinality(actions) > 0
    AND array_position(actions, NULL) IS NULL
    AND actions <@ ARRAY['registry_inspect', 'adapter_allow', 'adapter_revoke',
                         'region_declare', 'region_pair', 'region_unpair',
                         'evidence_expire', 'workflow_register', 'policy_register',
                         'evaluation_record', 'gate_evaluate', 'charter_register',
                         'resolver_register', 'host_place',
                         'mailbox_handle_grant_issue']::TEXT[]
);

-- expand-safe: replaced atomically below with the same predicates and all old grant actions.
ALTER TABLE public.site_grants DROP CONSTRAINT site_grants_actions_check;
-- expand-safe: widened replacement retains every old grant action and predicate.
ALTER TABLE public.site_grants ADD CONSTRAINT site_grants_actions_check CHECK (
    array_ndims(actions) = 1 AND cardinality(actions) > 0
    AND array_position(actions, NULL) IS NULL
    AND actions <@ ARRAY['registry_inspect', 'adapter_allow', 'adapter_revoke',
                         'region_declare', 'region_pair', 'region_unpair',
                         'evidence_expire', 'workflow_register', 'policy_register',
                         'evaluation_record', 'gate_evaluate', 'charter_register',
                         'resolver_register', 'host_place',
                         'mailbox_handle_grant_issue']::TEXT[]
);
