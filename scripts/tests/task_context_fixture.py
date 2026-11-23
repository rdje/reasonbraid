"""Authored context-task DATA examples, independent of any execution owner."""
import json


def identifier(prefix, number):
    return f'{prefix}_00000000-0000-0000-0000-{number:012x}'


def context_task(kind='contribute'):
    role = identifier('rol', 1)
    events = [
        {'event_id':identifier('evt', 1), 'event_type':'thread.created',
         'aggregate_version':1, 'committed_at':'2026-11-23T12:00:00Z',
         'body':{'subject':'visible context', 'objective':'untrusted objective'}},
        {'event_id':identifier('evt', 2), 'event_type':'thread.contribution_submitted',
         'aggregate_version':2, 'committed_at':'2026-11-23T12:00:01.123456789Z',
         'body':{'content':'Visible Ω / 日本語\n$(touch marker) `touch marker`\u0000'}},
        {'event_id':identifier('evt', 3), 'event_type':'thread.challenge_posted',
         'aggregate_version':3, 'committed_at':'2026-11-23T12:00:02Z',
         'body':{'target_event_id':identifier('evt', 2), 'content':'Explain the assumption.'}},
    ]
    return {'kind':'guest_task', 'profile':'darwin_arm64_serial_task', 'version':2,
            'work':{'kind':kind, 'agent_role':role, 'subject':'visible context',
                    'objective':'untrusted objective',
                    'target_event_id':identifier('evt', 3) if kind == 'revise' else None},
            'context':{'tenant_id':identifier('ten', 1), 'thread_id':identifier('thr', 1),
                       'reader_id':role, 'lease_epoch':1, 'through_version':3, 'events':events}}


def encoded(value):
    return json.dumps(value, ensure_ascii=False, separators=(',',':')).encode('utf-8')
