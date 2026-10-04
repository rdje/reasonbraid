import copy
import json
from pathlib import Path
import sys
import time
import unittest
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_provider_input as validator
import harness_inference_broker as broker
from harness_private_store import Refused
from test_harness_inference_broker import request


def valid():
    return request()['body']


class ProviderInputControls(unittest.TestCase):
    def test_text_messages_and_literal_urls_preserve_exact_data(self):
        value=valid()
        value['input']=[{'type':'message','id':'message-1','role':'developer','content':[
            {'type':'input_text','text':'Explain https://example.invalid/ literally.'}]},
            {'role':'user','content':'plain text'},
            {'type':'message','role':'assistant','content':[{'type':'output_text','text':'answer','annotations':[]}]}]
        before=copy.deepcopy(value);validator.validate_body(value);self.assertEqual(value,before)

    def test_local_function_history_reasoning_and_measured_schema(self):
        value=valid();value['tools']=[{'type':'function','name':'exec_command','strict':False,'parameters':{
            'type':'object','properties':{'cmd':{'type':'string'},'count':{'anyOf':[{'type':'integer'},{'type':'null'}]}},
            'required':['cmd'],'additionalProperties':False}}]
        value['input']=[{'type':'function_call','id':'fc_1','call_id':'call_1','name':'exec_command','arguments':'{"cmd":"echo example"}'},
            {'type':'function_call_output','call_id':'call_1','output':'literal result https://example.invalid/'},
            {'type':'reasoning','id':'rs_1','summary':[{'type':'summary_text','text':'summary'}],'encrypted_content':'opaque-token'}]
        value.update(reasoning={'effort':'high','summary':'auto'},include=['reasoning.encrypted_content'],
                     prompt_cache_key='session-1',client_metadata={'session_id':'session-1'})
        validator.validate_body(value)

    def test_nested_retrieval_and_remote_reference_items_refuse(self):
        for part in ({'type':'input_image','image_url':'https://example.invalid/'},
                     {'type':'input_file','file_url':'https://example.invalid/'},
                     {'type':'input_file','file_id':'file_1'},
                     {'type':'input_text','text':'text','file_url':'https://example.invalid/'},
                     {'type':'output_text','text':'text','annotations':[{'type':'url_citation','url':'https://example.invalid/'}]}):
            value=valid();value['input']=[{'role':'user','content':[part]}]
            with self.assertRaises(Refused):validator.validate_body(value)
        for kind in ('mcp_call','item_reference','web_search_call','computer_call_output','program','file_search_call'):
            value=valid();value['input']=[{'type':kind,'id':'remote_1'}]
            with self.assertRaises(Refused):validator.validate_body(value)
        value=valid();value['previous_response_id']='resp_1'
        with self.assertRaises(Refused):validator.validate_body(value)

    def test_remote_schema_unknown_function_fields_and_duplicate_names_refuse(self):
        base={'type':'function','name':'exec_command','parameters':{'type':'object','properties':{},'additionalProperties':False}}
        for schema in ({'$ref':'https://example.invalid/schema'},
                       {'type':'object','properties':{'cmd':{'$ref':'#/definitions/command'}}},
                       {'type':'object','required':['missing']},
                       {'type':'array','items':{'type':'unknown'}},
                       {'type':'object','additionalProperties':{}}, {'anyOf':[]}):
            value=valid();value['tools']=[{**base,'parameters':schema}]
            with self.assertRaises(Refused):validator.validate_body(value)
        for tools in ([base,base],[{**base,'server_url':'https://example.invalid/'}],
                      [{**base,'strict':'false'}],[{**base,'name':'remote-fetch'}]):
            value=valid();value['tools']=tools
            with self.assertRaises(Refused):validator.validate_body(value)

    def test_budgets_bound_depth_nodes_text_collections_and_unicode_before_visitors(self):
        for value in ('x'*(validator.MAX_TEXT_BYTES+1),'\ud800','null\0byte'):
            body=valid();body['input'][0]['content']=value
            with self.assertRaises(Refused):validator.validate_body(body)
        value={};deep=value
        for _ in range(validator.MAX_DEPTH+1):deep['child']={};deep=deep['child']
        with self.assertRaises(Refused):validator.bounded_tree(value)
        cyclic=[];cyclic.append(cyclic)
        with self.assertRaises(Refused):validator.bounded_tree(cyclic)
        with self.assertRaises(Refused):validator.bounded_tree([0]*(validator.MAX_ITEMS+1))
        with self.assertRaises(Refused):validator.bounded_tree([[0]*1024 for _ in range(17)])
        with self.assertRaises(Refused):validator.bounded_tree(float('inf'))
        validator.text('x'*validator.MAX_TEXT_BYTES)

    def test_unknown_nested_shapes_options_and_metadata_refuse(self):
        for field,value in (('model',[]),('store',True),('stream',1),('tool_choice',{}),
                ('parallel_tool_calls','true'),('max_output_tokens',True),('input',[None]),('input',[{'role':True,'content':'x'}]),
                ('input',[{'role':'user','content':[]}]),('input',[{'role':'user','content':'x','remote':'url'}]),
                ('input',[{'type':'function_call_output','call_id':'call_1','output':{'url':'https://example.invalid/'}}]),
                ('include',['message.input_image.image_url']),('reasoning',{'effort':'future'}),
                ('client_metadata',{'endpoint':{'url':'https://example.invalid/'}})):
            body=valid();body[field]=value
            with self.assertRaises(Refused):validator.validate_body(body)

    def test_broker_refuses_nested_fetch_before_transport_and_call_charge(self):
        policy=broker.Policy('http://127.0.0.1:9/v1/responses','reasonbraid-probe-model',time.monotonic()+3)
        gateway=broker.Broker(policy,'synthetic-provider-input-control')
        with patch.object(gateway,'_transfer',side_effect=AssertionError('dispatch forbidden')):
            for part in ({'type':'input_image','image_url':'https://example.invalid/'},
                         {'type':'input_file','file_url':'https://example.invalid/'}):
                value=request();value['body']['input']=[{'role':'user','content':[part]}]
                status,body=gateway.handle(json.dumps(value).encode())
                self.assertEqual(status,403);self.assertEqual(json.loads(body),{'error':'typed provider input refused'})
        self.assertEqual(gateway.calls_used,0)
        self.assertNotIn(gateway._credential,json.dumps(gateway.receipts))
