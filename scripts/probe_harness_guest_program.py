#!/usr/bin/env python3
"""Actual fixed metadata placement of bounded generated synthetic content."""

import json
import sys

from harness_private_store import Refused
import harness_guest_placement as placement
import harness_guest_program as program
from probe_harness_guest_layers import load_layers

INPUT = b'reasonbraid guest permitted input\n'


def probe(base_work,tar_work,apk_work,private_relative):
    generated=program.Program(INPUT,private_relative,profile=program.PROFILE_ID)
    layers,sources=load_layers(base_work,tar_work,apk_work)
    plan=placement.Placement(layers,generated.entries,profile=program.PROFILE_ID)
    return {'scope':'native-retained-metadata-and-fixed-synthetic-program','program':generated.receipt(),
            'placement':plan.receipt(),'retained_sources':sources,'output_files_created':0,
            'vm_children':0,'provider_calls':0,'image_qualified':False,'launch_qualified':False}


if __name__=='__main__':
    if len(sys.argv)!=5:raise Refused('three qualified metadata directories and trusted relative canary required')
    print(json.dumps(probe(*sys.argv[1:]),indent=2))
