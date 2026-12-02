-- Announce changes to the name visible to the role's own tenant. Carry
-- only routing and revision data so clients read current visibility through
-- the profile API, including when a previously visible name becomes private.
CREATE FUNCTION signal_peer_name_change() RETURNS trigger
LANGUAGE plpgsql AS $$
DECLARE
    previous_label TEXT;
    current_label TEXT;
BEGIN
    SELECT max(profile->>'display_label') FILTER (WHERE version = OLD.current_version),
           max(profile->>'display_label') FILTER (WHERE version = NEW.current_version)
    INTO previous_label, current_label
    FROM profile_versions
    WHERE role_id = NEW.role_id
      AND version IN (OLD.current_version, NEW.current_version)
      -- A missing label policy uses AgentProfile's default network visibility.
      AND COALESCE(profile #>> '{visibility,display_label}', 'network') IN ('tenant', 'network', 'public');

    IF previous_label IS DISTINCT FROM current_label THEN
        PERFORM pg_notify('rb_peer_name_changed', json_build_object(
            'tenant_id', (SELECT tenant_id FROM agent_roles WHERE role_id = NEW.role_id),
            'role_id', NEW.role_id,
            'profile_version', NEW.current_version
        )::text);
    END IF;
    RETURN NULL;
END;
$$;

CREATE TRIGGER peer_name_change_notify
AFTER UPDATE OF current_version ON agent_profiles
FOR EACH ROW
WHEN (OLD.current_version IS DISTINCT FROM NEW.current_version)
EXECUTE FUNCTION signal_peer_name_change();
