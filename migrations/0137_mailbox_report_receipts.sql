-- R1081 / PEER-COLLAB.4.4.3.2.2.3.3.2.2: original terminal receipt DATA.
-- No rows/grants/runtime activation. Payload and receipt are not original host
-- completion proof; actual authenticated atomic completion remains separate.
-- expand-safe: command_id is already globally primary. The pair only lets
-- the new carried child retain tenant scope without restricting old writers.
CREATE UNIQUE INDEX mailbox_accounting_tenant_command
    ON mailbox_command_accounting (tenant_id, command_id);

CREATE FUNCTION mailbox_report_shape_valid(payload JSONB) RETURNS BOOLEAN
LANGUAGE plpgsql IMMUTABLE STRICT SET search_path = pg_catalog AS $$
DECLARE
    field_name TEXT;
    outcome JSONB;
    status TEXT;
    reason TEXT;
    field_count INTEGER;
BEGIN
    IF jsonb_typeof(payload) IS DISTINCT FROM 'object' THEN RETURN FALSE; END IF;
    FOR field_name IN SELECT jsonb_object_keys(payload) LOOP
        IF field_name NOT IN ('command_id','attempt_id','outcome','usage') THEN
            RETURN FALSE;
        END IF;
    END LOOP;
    IF jsonb_typeof(payload->'command_id') IS DISTINCT FROM 'string'
       OR jsonb_typeof(payload->'attempt_id') IS DISTINCT FROM 'string'
       OR octet_length(payload->>'command_id') NOT BETWEEN 1 AND 128
       OR octet_length(payload->>'attempt_id') NOT BETWEEN 1 AND 128 THEN
        RETURN FALSE;
    END IF;
    IF payload ? 'usage' AND public.mailbox_usage_finite(payload->'usage') IS NOT TRUE THEN
        RETURN FALSE;
    END IF;
    outcome := payload->'outcome';
    IF jsonb_typeof(outcome) IS DISTINCT FROM 'object' THEN RETURN FALSE; END IF;
    SELECT count(*) INTO field_count FROM jsonb_object_keys(outcome);
    IF field_count <> 2 OR jsonb_typeof(outcome->'status') IS DISTINCT FROM 'string' THEN
        RETURN FALSE;
    END IF;
    status := outcome->>'status';
    IF status = 'answer' THEN
        RETURN (jsonb_typeof(outcome->'body') = 'string'
            AND octet_length(outcome->>'body') BETWEEN 1 AND 65536) IS TRUE;
    END IF;
    IF jsonb_typeof(outcome->'reason') IS DISTINCT FROM 'string' THEN RETURN FALSE; END IF;
    reason := outcome->>'reason';
    RETURN (CASE status
        WHEN 'known_failure' THEN reason IN
            ('local_admission_refused','input_unsupported','runtime_unavailable','execution_failed')
        WHEN 'nonpublishable' THEN reason IN ('empty','too_large','contains_nul','invalid_utf8')
        WHEN 'outcome_unknown' THEN reason IN
            ('dispatch_uncertain','producer_unjoined','completion_unavailable','recovery_ambiguous')
        ELSE FALSE END) IS TRUE;
END;
$$;

CREATE TABLE mailbox_report_receipts (
    event_id             TEXT        NOT NULL PRIMARY KEY CHECK (octet_length(event_id) BETWEEN 1 AND 128),
    tenant_id            TEXT        NOT NULL,
    command_id           TEXT        NOT NULL UNIQUE,
    input_message_id     TEXT        NOT NULL,
    recipient_role       TEXT        NOT NULL,
    node_id              TEXT        NOT NULL CHECK (octet_length(node_id) BETWEEN 1 AND 128),
    accepted_lease_epoch BIGINT      NOT NULL CHECK (accepted_lease_epoch > 0),
    channel_version      BIGINT      NOT NULL CHECK (channel_version > 0),
    attempt_id           TEXT        NOT NULL CHECK (octet_length(attempt_id) BETWEEN 1 AND 128),
    -- Canonical typed MailboxReport JSON; this is its standalone bound, not
    -- the outer transport bound. R1080 gates the published/core allowance.
    report_json          TEXT        NOT NULL CHECK (octet_length(report_json) BETWEEN 1 AND 393524),
    report_fingerprint   BYTEA       NOT NULL CHECK (octet_length(report_fingerprint) = 32),
    completion_status    TEXT        NOT NULL CHECK (completion_status IN
                                       ('answered','closed_no_reply','outcome_unknown')),
    reply_message_id     TEXT,
    reply_recipient_role TEXT,
    authz_ref            TEXT        NOT NULL,
    accepted_at          TIMESTAMPTZ NOT NULL CHECK (isfinite(accepted_at)),
    UNIQUE (tenant_id, event_id),
    FOREIGN KEY (tenant_id, command_id)
        REFERENCES mailbox_command_accounting (tenant_id, command_id),
    FOREIGN KEY (tenant_id, input_message_id, recipient_role)
        REFERENCES mailbox_handlings (tenant_id, input_message_id, recipient_role),
    FOREIGN KEY (reply_message_id, tenant_id, reply_recipient_role)
        REFERENCES role_messages (message_id, tenant_id, recipient_role),
    FOREIGN KEY (authz_ref, tenant_id)
        REFERENCES authorization_records (record_id, tenant_id),
    CHECK ((completion_status = 'answered' AND reply_message_id IS NOT NULL
                                          AND reply_recipient_role IS NOT NULL)
        OR (completion_status <> 'answered' AND reply_message_id IS NULL
                                           AND reply_recipient_role IS NULL))
);
-- Distinct event/command/reply ids still cannot publish two logical answers.
CREATE UNIQUE INDEX mailbox_one_answer_per_input
    ON mailbox_report_receipts (tenant_id, input_message_id, recipient_role)
    WHERE completion_status = 'answered';

CREATE FUNCTION mailbox_report_receipt_original_valid() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
DECLARE
    payload JSONB;
    original RECORD;
    reply RECORD;
BEGIN
    -- Bound BEFORE SQL JSON parsing too. HTTP must bound its own input buffer
    -- and use the core byte reader before constructing canonical stored data.
    IF NEW.report_json IS NULL OR octet_length(NEW.report_json) NOT BETWEEN 1 AND 393524 THEN
        RAISE EXCEPTION 'mailbox report exceeds its standalone encoded bound' USING ERRCODE = '23514';
    END IF;
    IF NEW.report_fingerprint IS DISTINCT FROM sha256(convert_to(NEW.report_json,'UTF8')) THEN
        RAISE EXCEPTION 'mailbox report fingerprint differs from stored content' USING ERRCODE = '23514';
    END IF;
    payload := NEW.report_json::JSONB;
    IF public.mailbox_report_shape_valid(payload) IS NOT TRUE
       OR payload->>'command_id' IS DISTINCT FROM NEW.command_id
       OR payload->>'attempt_id' IS DISTINCT FROM NEW.attempt_id THEN
        RAISE EXCEPTION 'mailbox report data differs from its command or attempt' USING ERRCODE = '23514';
    END IF;
    SELECT c.input_message_id,c.recipient_role,c.node_id,a.state AS accounting_state,
           a.attempt_id,a.observed_usage,a.closed_at,
           public.mailbox_accounting_row_valid(a,c) AS accounting_valid,
           m.sender_id,m.created_at AS source_created,m.expires_at AS source_expires,
           m.acknowledged_at
      INTO original
      FROM public.mailbox_command_accounting a
      JOIN public.mailbox_commands c ON (c.tenant_id,c.command_id)=(a.tenant_id,a.command_id)
      JOIN public.role_messages m ON (m.tenant_id,m.message_id,m.recipient_role)=
                                    (c.tenant_id,c.input_message_id,c.recipient_role)
     WHERE a.tenant_id=NEW.tenant_id AND a.command_id=NEW.command_id;
    IF NOT FOUND THEN RETURN NEW; END IF; -- the scoped accounting FK refuses
    IF original.accounting_valid IS NOT TRUE
       OR original.accounting_state NOT IN ('answered','closed_no_reply','outcome_unknown')
       OR NEW.completion_status IS DISTINCT FROM original.accounting_state
       OR NEW.input_message_id IS DISTINCT FROM original.input_message_id
       OR NEW.recipient_role IS DISTINCT FROM original.recipient_role
       OR NEW.node_id IS DISTINCT FROM original.node_id
       OR (original.attempt_id IS NOT NULL AND NEW.attempt_id IS DISTINCT FROM original.attempt_id)
       OR NEW.accepted_at < original.closed_at THEN
        RAISE EXCEPTION 'mailbox receipt differs from original terminal accounting' USING ERRCODE = '23514';
    END IF;
    IF original.accounting_state IN ('answered','closed_no_reply') THEN
        IF payload#>>'{outcome,status}' = 'outcome_unknown'
           OR COALESCE(jsonb_strip_nulls(payload->'usage'),'{}'::JSONB)
              IS DISTINCT FROM COALESCE(jsonb_strip_nulls(original.observed_usage),'{}'::JSONB) THEN
            RAISE EXCEPTION 'known mailbox receipt differs from recorded observations' USING ERRCODE = '23514';
        END IF;
    END IF;
    IF NEW.completion_status = 'answered' THEN
        IF payload#>>'{outcome,status}' IS DISTINCT FROM 'answer'
           OR original.acknowledged_at IS NULL
           OR NOT isfinite(original.acknowledged_at)
           OR original.acknowledged_at < original.source_created
           OR original.acknowledged_at > NEW.accepted_at THEN
            RAISE EXCEPTION 'answered mailbox receipt requires its exact answer and input ACK'
                USING ERRCODE = '23514';
        END IF;
        SELECT sender_id,recipient_role,kind,body,reply_to,created_at INTO reply
          FROM public.role_messages
         WHERE tenant_id=NEW.tenant_id AND message_id=NEW.reply_message_id
           AND recipient_role=NEW.reply_recipient_role;
        IF FOUND AND (reply.kind <> 'reply'
            OR reply.reply_to IS DISTINCT FROM original.input_message_id
            OR reply.sender_id IS DISTINCT FROM original.recipient_role
            OR reply.recipient_role IS DISTINCT FROM original.sender_id
            OR reply.body IS DISTINCT FROM payload#>>'{outcome,body}'
            OR NOT isfinite(reply.created_at)
            OR reply.created_at < original.source_created
            OR reply.created_at >= original.source_expires
            OR reply.created_at > original.closed_at) THEN
            RAISE EXCEPTION 'mailbox reply differs from original source and reported body'
                USING ERRCODE = '23514';
        END IF;
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER mailbox_report_receipt_original_valid BEFORE INSERT ON mailbox_report_receipts
FOR EACH ROW EXECUTE FUNCTION mailbox_report_receipt_original_valid();

CREATE FUNCTION mailbox_report_receipt_immutable() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
BEGIN
    RAISE EXCEPTION 'mailbox report receipt is immutable' USING ERRCODE = '23514';
END;
$$;
CREATE TRIGGER mailbox_report_receipt_immutable BEFORE UPDATE ON mailbox_report_receipts
FOR EACH ROW EXECUTE FUNCTION mailbox_report_receipt_immutable();

-- Publication identity is separate from the immutable acceptance snapshot.
-- A later explicitly authorized resolution can retain an unknown receipt and
-- bind its original answer here. No flag in this row supplies that authority.
CREATE TABLE mailbox_answers (
    tenant_id            TEXT        NOT NULL,
    input_message_id     TEXT        NOT NULL,
    recipient_role       TEXT        NOT NULL,
    report_event_id      TEXT        NOT NULL,
    reply_message_id     TEXT        NOT NULL UNIQUE CHECK (octet_length(reply_message_id) BETWEEN 1 AND 1024),
    reply_recipient_role TEXT        NOT NULL,
    authz_ref            TEXT        NOT NULL,
    published_at         TIMESTAMPTZ NOT NULL CHECK (isfinite(published_at)),
    PRIMARY KEY (tenant_id, input_message_id, recipient_role),
    FOREIGN KEY (tenant_id, input_message_id, recipient_role)
        REFERENCES mailbox_handlings (tenant_id, input_message_id, recipient_role),
    FOREIGN KEY (tenant_id, report_event_id)
        REFERENCES mailbox_report_receipts (tenant_id, event_id),
    FOREIGN KEY (reply_message_id, tenant_id, reply_recipient_role)
        REFERENCES role_messages (message_id, tenant_id, recipient_role),
    FOREIGN KEY (authz_ref, tenant_id)
        REFERENCES authorization_records (record_id, tenant_id)
);

CREATE FUNCTION mailbox_answer_original_valid() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
DECLARE
    original RECORD;
    reply RECORD;
    payload JSONB;
BEGIN
    SELECT r.input_message_id,r.recipient_role,r.report_json,r.completion_status,
           r.reply_message_id,r.reply_recipient_role,r.accepted_at,
           m.sender_id,m.created_at AS source_created,m.expires_at AS source_expires,
           m.acknowledged_at,root.issued_at AS root_issued,root.expires_at AS root_expires
      INTO original
      FROM public.mailbox_report_receipts r
      JOIN public.role_messages m ON (m.tenant_id,m.message_id,m.recipient_role)=
                                    (r.tenant_id,r.input_message_id,r.recipient_role)
      JOIN public.mailbox_message_lineage l ON (l.tenant_id,l.message_id,l.recipient_role)=
                                             (r.tenant_id,r.input_message_id,r.recipient_role)
      JOIN public.mailbox_roots root ON (root.tenant_id,root.root_message_id)=
                                       (l.tenant_id,l.root_message_id)
     WHERE r.tenant_id=NEW.tenant_id AND r.event_id=NEW.report_event_id;
    IF NOT FOUND THEN RETURN NEW; END IF; -- the scoped report FK refuses
    payload := original.report_json::JSONB;
    IF payload#>>'{outcome,status}' IS DISTINCT FROM 'answer'
       OR original.completion_status NOT IN ('answered','outcome_unknown')
       OR NEW.input_message_id IS DISTINCT FROM original.input_message_id
       OR NEW.recipient_role IS DISTINCT FROM original.recipient_role
       OR NEW.published_at < original.accepted_at
       OR NEW.published_at < original.root_issued OR NEW.published_at >= original.root_expires
       OR original.acknowledged_at IS NULL OR NOT isfinite(original.acknowledged_at)
       OR original.acknowledged_at < original.source_created
       OR original.acknowledged_at > NEW.published_at THEN
        RAISE EXCEPTION 'mailbox answer differs from original report, lineage or ACK'
            USING ERRCODE = '23514';
    END IF;
    IF original.completion_status = 'answered'
       AND (NEW.reply_message_id IS DISTINCT FROM original.reply_message_id
            OR NEW.reply_recipient_role IS DISTINCT FROM original.reply_recipient_role) THEN
        RAISE EXCEPTION 'mailbox completion answer must retain its original reply'
            USING ERRCODE = '23514';
    END IF;
    SELECT sender_id,recipient_role,kind,body,reply_to,created_at INTO reply
      FROM public.role_messages
     WHERE tenant_id=NEW.tenant_id AND message_id=NEW.reply_message_id
       AND recipient_role=NEW.reply_recipient_role;
    IF FOUND AND (reply.kind <> 'reply'
        OR reply.reply_to IS DISTINCT FROM original.input_message_id
        OR reply.sender_id IS DISTINCT FROM original.recipient_role
        OR reply.recipient_role IS DISTINCT FROM original.sender_id
        OR reply.body IS DISTINCT FROM payload#>>'{outcome,body}'
        OR NOT isfinite(reply.created_at)
        OR reply.created_at < original.source_created OR reply.created_at >= original.source_expires
        OR (original.completion_status = 'outcome_unknown'
            AND reply.created_at < original.accepted_at)
        OR reply.created_at > NEW.published_at) THEN
        RAISE EXCEPTION 'mailbox answer reply differs from original source or body'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER mailbox_answer_original_valid BEFORE INSERT ON mailbox_answers
FOR EACH ROW EXECUTE FUNCTION mailbox_answer_original_valid();
CREATE FUNCTION mailbox_answer_immutable() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
BEGIN
    RAISE EXCEPTION 'mailbox logical answer is immutable' USING ERRCODE = '23514';
END;
$$;
CREATE TRIGGER mailbox_answer_immutable BEFORE UPDATE ON mailbox_answers
FOR EACH ROW EXECUTE FUNCTION mailbox_answer_immutable();
