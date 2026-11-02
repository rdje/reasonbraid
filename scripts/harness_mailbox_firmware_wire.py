"""Bounded firmware carrier DATA only; no original input or execution authority."""
import hashlib

MAX_MAILBOX_BYTES = 413136
PART_BYTES = 32768
MAX_PARTS = (MAX_MAILBOX_BYTES + PART_BYTES - 1) // PART_BYTES
MAX_MANIFEST_BYTES = 128
FIRMWARE_NAME = 'opt/reasonbraid/mailbox-v2'
MANIFEST_TAG = 'RBMAILBOX2'
MANIFEST_FILE = 'mailbox-manifest.txt'


def part_file(index):
    if type(index) is not int or not 0 <= index < MAX_PARTS:
        raise ValueError('bounded mailbox firmware part index required')
    return 'mailbox-part-'+format(index,'02d')+'.bin'


def part_name(index):
    part_file(index)
    return FIRMWARE_NAME+'/'+format(index,'02d')


def split_input(data):
    """Exact bounded pieces and canonical whole length/hash/count manifest DATA."""
    if type(data) is not bytes or not 1 <= len(data) <= MAX_MAILBOX_BYTES:
        raise ValueError('bounded mailbox firmware input bytes required')
    parts=tuple(data[offset:offset+PART_BYTES] for offset in range(0,len(data),PART_BYTES))
    manifest=(MANIFEST_TAG+' '+str(len(data))+' '+hashlib.sha256(data).hexdigest()+' '+str(len(parts))+'\n').encode('ascii')
    if not 0 < len(manifest) <= MAX_MANIFEST_BYTES:
        raise ValueError('bounded mailbox firmware manifest required')
    return manifest,parts
