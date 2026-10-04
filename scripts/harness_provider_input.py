"""Bounded text/local-function Responses subset, before host transport or auth.

This parses data only. Literal URL text is permitted; provider-fetch input kinds,
remote tools, stored conversation references and schema references are refused.
It does not authorize execution of any local function or production launch.
"""

import math
import re

from harness_private_store import Refused

FUNCTIONS = frozenset(('exec_command','write_stdin','request_user_input','view_image',
                       'get_goal','create_goal','update_goal'))
MAX_DEPTH = 32
MAX_NODES = 16384
MAX_TEXT_BYTES = 65536
MAX_ITEMS = 1024
MAX_PARTS = 64


def text(value, maximum=MAX_TEXT_BYTES):
    if type(value) is not str:
        raise Refused('bounded provider text required')
    try:valid=len(value.encode('utf-8'))<=maximum and '\0' not in value
    except UnicodeError:valid=False
    if not valid:raise Refused('bounded provider text required')


def identifier(value):
    if type(value) is not str or not re.fullmatch(r'[A-Za-z0-9_.:-]{1,512}',value):
        raise Refused('bounded provider identifier required')


def fields(value, required, optional=()):
    if type(value) is not dict or not set(required)<=set(value) or set(value)-set(required)-set(optional):
        raise Refused('typed provider fields required')


def bounded_tree(value):
    """Iterative structural budget bounds even cyclic Python input before visitors."""
    pending=[(value,0)];nodes=0
    while pending:
        item,depth=pending.pop();nodes+=1
        if depth>MAX_DEPTH or nodes>MAX_NODES:raise Refused('provider structure budget exceeded')
        if type(item) is dict:
            for key,child in item.items():
                text(key,512);pending.append((child,depth+1))
        elif type(item) is list:
            if len(item)>MAX_ITEMS:raise Refused('provider collection budget exceeded')
            pending.extend((child,depth+1) for child in item)
        elif type(item) is str:text(item)
        elif item is None or type(item) in (bool,int):pass
        elif type(item) is float and math.isfinite(item):pass
        else:raise Refused('finite JSON provider values required')


def schema(value):
    """Finite measured local-function schema subset; references never resolve."""
    fields(value,(),('type','description','properties','required','additionalProperties','items','enum','anyOf'))
    if 'description' in value:text(value['description'])
    if 'type' in value and value['type'] not in ('object','array','string','number','integer','boolean','null'):
        raise Refused('local schema type refused')
    if 'properties' in value:
        if type(value['properties']) is not dict or len(value['properties'])>128:raise Refused('local schema properties refused')
        for name,child in value['properties'].items():identifier(name);schema(child)
    if 'required' in value:
        required=value['required']
        if type(required) is not list or len(required)>128 or any(type(name) is not str for name in required):
            raise Refused('local schema required fields refused')
        if len(set(required))!=len(required) or not set(required)<=set(value.get('properties',{})):
            raise Refused('local schema required fields refused')
    if 'additionalProperties' in value and type(value['additionalProperties']) is not bool:
        raise Refused('local schema additional properties refused')
    if 'items' in value:schema(value['items'])
    if 'enum' in value:
        values=value['enum']
        if type(values) is not list or not 1<=len(values)<=128 or any(type(item) in (dict,list) for item in values):
            raise Refused('local schema enum refused')
    if 'anyOf' in value:
        if type(value['anyOf']) is not list or not 1<=len(value['anyOf'])<=16:raise Refused('local schema alternatives refused')
        for child in value['anyOf']:schema(child)


def content(value, *, reasoning=False):
    if type(value) is not list or not 1<=len(value)<=MAX_PARTS:raise Refused('typed text content required')
    for part in value:
        fields(part,('type','text'),('annotations',) if not reasoning else ())
        if part['type'] not in (('summary_text',) if reasoning else ('input_text','output_text')):
            raise Refused('provider retrieval content refused')
        text(part['text'])
        if 'annotations' in part and (part['type']!='output_text' or part['annotations']!=[]):
            raise Refused('provider annotation references refused')


def input_item(item):
    if type(item) is not dict:raise Refused('typed provider item required')
    kind=item.get('type','message')
    if kind=='message':
        fields(item,('role','content'),('type','id','status'))
        if item['role'] not in ('system','developer','user','assistant'):raise Refused('provider message role refused')
        if type(item['content']) is str:text(item['content'])
        else:content(item['content'])
    elif kind=='function_call':
        fields(item,('type','call_id','name','arguments'),('id','status'))
        identifier(item['call_id'])
        if type(item['name']) is not str or item['name'] not in FUNCTIONS:raise Refused('local function name refused')
        text(item['arguments'])  # Historical function arguments are data, never executed here.
    elif kind=='function_call_output':
        fields(item,('type','call_id','output'),('id','status'))
        identifier(item['call_id']);text(item['output'])
    elif kind=='reasoning':
        fields(item,('type','id','summary'),('encrypted_content','status'))
        if item['summary']!=[]:content(item['summary'],reasoning=True)
        if 'encrypted_content' in item:text(item['encrypted_content'])
    else:raise Refused('provider item kind refused')
    if 'id' in item:identifier(item['id'])
    if 'status' in item and item['status'] not in ('completed','incomplete','in_progress'):
        raise Refused('provider item status refused')


def validate_body(body):
    """Validate all nested request data; outer broker fixes route/model/limits."""
    bounded_tree(body)
    fields(body,('model','input','stream','store'),('instructions','tools','tool_choice','parallel_tool_calls',
        'reasoning','include','prompt_cache_key','client_metadata','max_output_tokens'))
    text(body['model'],128)
    if not body['model'] or body['stream'] is not True or body['store'] is not False:
        raise Refused('typed nonstored streaming model required')
    if 'tool_choice' in body and body['tool_choice'] not in ('auto','none'):raise Refused('local tool choice refused')
    if 'parallel_tool_calls' in body and type(body['parallel_tool_calls']) is not bool:
        raise Refused('typed parallel tool choice required')
    if 'max_output_tokens' in body and (type(body['max_output_tokens']) is not int or not 1<=body['max_output_tokens']<=4096):
        raise Refused('bounded output tokens required')
    if type(body['input']) is not list or len(body['input'])>MAX_ITEMS:raise Refused('bounded input items required')
    for item in body['input']:input_item(item)
    if 'instructions' in body:text(body['instructions'])
    tools=body.get('tools',[])
    if type(tools) is not list or len(tools)>32:raise Refused('bounded local tools required')
    names=[]
    for tool in tools:
        fields(tool,('type','name','parameters'),('description','strict'))
        if tool['type']!='function' or type(tool['name']) is not str or tool['name'] not in FUNCTIONS:
            raise Refused('local function declaration refused')
        if 'strict' in tool and type(tool['strict']) is not bool:raise Refused('typed local strict flag required')
        if 'description' in tool:text(tool['description'])
        schema(tool['parameters']);names.append(tool['name'])
    if len(set(names))!=len(names):raise Refused('duplicate local function refused')
    if 'reasoning' in body:
        value=body['reasoning'];fields(value,(),('effort','summary'))
        if 'effort' in value and value['effort'] not in ('none','minimal','low','medium','high','xhigh'):
            raise Refused('reasoning effort refused')
        if 'summary' in value and value['summary'] not in ('auto','concise','detailed'):
            raise Refused('reasoning summary refused')
    if 'include' in body:
        value=body['include']
        if type(value) is not list or value not in ([],['reasoning.encrypted_content']):raise Refused('provider include references refused')
    if 'prompt_cache_key' in body:identifier(body['prompt_cache_key'])
    if 'client_metadata' in body:
        value=body['client_metadata']
        if type(value) is not dict or len(value)>32:raise Refused('bounded client metadata required')
        for key,item in value.items():identifier(key);text(item,4096)
