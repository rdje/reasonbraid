-- 0121_architecture_decision_can_start_a_thread.sql — SIGNOFF-REPAIR.11.74.3:
-- the built-in `architecture_decision` profile could not start a thread.
--
-- Version 1 (`0032_workflow_profiles.sql`) put `adjudicate` with no
-- `blind_solicit` before it. `workflows::validate_steps` refuses that, and
-- `workflows::resolve` validates on every thread creation, so each create naming
-- the profile was refused `400 invalid_command`, from the commit that shipped
-- both (REASONBRAID-PHASE5-0003, 2026-09-07) until this one.
--
-- Version 2 is ADR-016's *options → constraints → trade-offs → adversarial
-- review* over the step gates that exist: the options are gathered blind (a
-- contribution on `blind_solicit` is withheld from every other reader until the
-- round advances, so no proposal anchors another), `critique` is the adversarial
-- round, `adjudicate` is the only step a `verdict` is accepted on, and `decide`
-- is the owner's.
--
-- ⚠️ An operator may already have appended a version of their own: the registry
-- allows it, and it is the way round a broken built-in. That version is the
-- site's choice and stays the one `resolve` takes, so version 2 is added only
-- where nothing above version 1 exists. Adding it unconditionally would collide
-- with that operator's version 2 and stop the server at its migration, and
-- adding it above theirs would replace their choice for every tenant's next
-- thread, the defect `SIGNOFF-REPAIR.7.1.2.1` closed.
INSERT INTO workflow_profiles (profile_id, version, steps, built_in)
SELECT 'architecture_decision', 2, '["blind_solicit", "critique", "adjudicate", "decide"]', true
WHERE NOT EXISTS (
    SELECT 1 FROM workflow_profiles WHERE profile_id = 'architecture_decision' AND version > 1
);

-- Version 1 is removed rather than kept as history. No thread ever ran on it,
-- because every create naming it was refused, so nothing refers to it, and the
-- registry is meant to hold no profile `validate_steps` refuses. The condition
-- names the exact row and its exact steps, so it can remove nothing else.
DELETE FROM workflow_profiles
WHERE profile_id = 'architecture_decision'
  AND version = 1
  AND steps = '["solicit", "critique", "adjudicate", "decide"]'::JSONB;
