-- R1098 / PEER-COLLAB.4.4.3.4.5.1: immutable correction DATA, no authority.
-- A publication correction preserves the original unknown receipt/accounting
-- and full hold. Actual guarded administrative admission, current reply gates
-- and atomic publication/effect recording remain services, not row flags.
-- DAG: original report + shared answer + audit -> correction; no reverse FK.
CREATE TABLE mailbox_corrections (
    correction_id    TEXT        NOT NULL PRIMARY KEY
                                 CHECK (octet_length(correction_id) BETWEEN 1 AND 128),
    tenant_id        TEXT        NOT NULL,
    report_event_id  TEXT        NOT NULL UNIQUE,
    input_message_id TEXT        NOT NULL,
    recipient_role  TEXT        NOT NULL,
    authz_ref        TEXT        NOT NULL,
    -- Same SQL byte bound as administrative_effects. The guarded service must
    -- additionally use the strict core AdministrativeReason codec.
    submitted_reason TEXT        NOT NULL CHECK (octet_length(submitted_reason) BETWEEN 1 AND 1024),
    recorded_at      TIMESTAMPTZ NOT NULL CHECK (isfinite(recorded_at)),
    UNIQUE (tenant_id, correction_id),
    FOREIGN KEY (tenant_id, report_event_id)
        REFERENCES mailbox_report_receipts (tenant_id, event_id),
    FOREIGN KEY (tenant_id, input_message_id, recipient_role)
        REFERENCES mailbox_answers (tenant_id, input_message_id, recipient_role),
    FOREIGN KEY (authz_ref, tenant_id)
        REFERENCES authorization_records (record_id, tenant_id)
);

CREATE FUNCTION mailbox_correction_original_valid() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
DECLARE
    original RECORD;
BEGIN
    SELECT r.input_message_id,r.recipient_role,r.completion_status,r.report_json,
           r.accepted_at,a.state,public.mailbox_accounting_row_valid(a,c) AS valid,
           answer.report_event_id,answer.published_at,
           audit.action,audit.decision,audit.target_kind,audit.target_tenant,audit.decided_at
      INTO original
      FROM public.mailbox_report_receipts r
      JOIN public.mailbox_command_accounting a
        ON (a.tenant_id,a.command_id)=(r.tenant_id,r.command_id)
      JOIN public.mailbox_commands c
        ON (c.tenant_id,c.command_id)=(r.tenant_id,r.command_id)
      JOIN public.mailbox_answers answer
        ON (answer.tenant_id,answer.input_message_id,answer.recipient_role)=
           (NEW.tenant_id,NEW.input_message_id,NEW.recipient_role)
      JOIN public.authorization_records audit
        ON (audit.record_id,audit.tenant_id)=(NEW.authz_ref,NEW.tenant_id)
     WHERE r.tenant_id=NEW.tenant_id AND r.event_id=NEW.report_event_id;
    IF NOT FOUND THEN RETURN NEW; END IF; -- the scoped parent FKs refuse absence
    IF original.valid IS NOT TRUE OR original.state <> 'outcome_unknown'
       OR original.completion_status <> 'outcome_unknown'
       OR (original.report_json::JSONB)#>>'{outcome,status}' IS DISTINCT FROM 'answer'
       OR original.input_message_id IS DISTINCT FROM NEW.input_message_id
       OR original.recipient_role IS DISTINCT FROM NEW.recipient_role
       OR original.report_event_id IS DISTINCT FROM NEW.report_event_id
       OR original.action <> 'tenant_admin' OR original.decision <> 'allowed'
       OR original.target_kind <> 'tenant' OR original.target_tenant <> NEW.tenant_id
       OR NOT isfinite(original.decided_at)
       OR NEW.recorded_at < original.accepted_at
       OR NEW.recorded_at < original.published_at OR NEW.recorded_at < original.decided_at THEN
        RAISE EXCEPTION 'mailbox correction differs from original unknown answer or audit'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER mailbox_correction_original_valid BEFORE INSERT ON mailbox_corrections
FOR EACH ROW EXECUTE FUNCTION mailbox_correction_original_valid();

CREATE FUNCTION mailbox_correction_immutable() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
BEGIN
    RAISE EXCEPTION 'mailbox correction history is immutable' USING ERRCODE = '23514';
END;
$$;
CREATE TRIGGER mailbox_correction_immutable BEFORE UPDATE ON mailbox_corrections
FOR EACH ROW EXECUTE FUNCTION mailbox_correction_immutable();
