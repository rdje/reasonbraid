"""Native test-only contrast for R1196; no product launch or authority."""
import array
import json
import os
from pathlib import Path
import selectors
import socket
import subprocess
import sys
import time


ROOT = next(p for p in Path(__file__).resolve().parents if (p / 'CLAUDE.md').is_file())


def exchange(capacity, shutdown, traced=False, retain=False):
    sockets, descriptors, producers = [], set(), []
    record = {'capacity': capacity, 'shutdown': shutdown, 'traced': traced, 'retain': retain}

    def pipe():
        read, write = os.pipe()
        descriptors.update((read, write))
        for fd in (read, write):
            os.set_blocking(fd, False)
        return read, write

    def close(fd):
        descriptors.remove(fd)
        os.close(fd)

    def pair():
        left, right = socket.socketpair()
        sockets.extend((left, right))
        return left, right

    child = None
    try:
        source_read, source_write = pipe()
        report_read, report_write = pipe()
        rights = [source_read, report_write]
        for _ in range(capacity):
            publisher, producer = pair()
            publisher.setblocking(False)
            producer.setblocking(False)
            reply_read, reply_write = pipe()
            rights.extend((publisher.fileno(), reply_read))
            producers.append((publisher, producer, reply_read, reply_write))
        startup, receiver = pair()
        startup.setblocking(False)
        receiver_path = (str(Path(__file__).relative_to(ROOT).with_name('traced_receiver.py'))
                         if traced else 'scripts/tests/serial_pool_bootstrap_probe.py')
        child = subprocess.Popen(
            ['python3', '-I', '-B', '-S', receiver_path],
            cwd=ROOT, stdin=receiver, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
        receiver.close()
        cut = time.monotonic() + 4
        data = b'RB-SERIAL-PIPES-1\n' + bytes((capacity,))
        sent = startup.sendmsg([data], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                         array.array('i', rights))])
        assert sent == len(data)
        startup.shutdown(socket.SHUT_WR)
        close(source_read)
        close(report_write)
        for publisher, _, reply_read, _ in producers:
            publisher.close()
            close(reply_read)

        def report():
            result = b''
            with selectors.DefaultSelector() as selector:
                selector.register(report_read, selectors.EVENT_READ)
                while len(result) < 5:
                    if time.monotonic() >= cut:
                        raise TimeoutError('report cut')
                    if not selector.select(.01):
                        continue
                    piece = os.read(report_read, 5-len(result))
                    if not piece:
                        raise EOFError('report EOF')
                    result += piece
            return result

        assert report() == b'ADOP' + bytes((capacity,))
        assert os.write(source_write, b'CONTROL') == 7
        for index, (_, producer, _, reply_write) in enumerate(producers, 1):
            if traced:
                print(json.dumps({'send_slot': index, 'fd': producer.fileno(),
                                  'inode': os.fstat(producer.fileno()).st_ino}), flush=True)
            assert producer.send(bytes((73, index))) == 2
            if shutdown:
                producer.shutdown(socket.SHUT_WR)
            if not retain:
                producer.close()
            assert os.write(reply_write, bytes((82, index))) == 2
            close(reply_write)
        assert report() == b'POOL' + bytes((capacity,))
        record['exchange'] = 'passed'
    except BaseException as error:
        record['exchange'] = type(error).__name__ + ': ' + str(error)
    finally:
        for stream in sockets:
            stream.close()
        for fd in tuple(descriptors):
            close(fd)
        if child is not None:
            try:
                _, stderr = child.communicate(timeout=6)
            except subprocess.TimeoutExpired:
                child.kill()
                _, stderr = child.communicate()
            record.update(child_rc=child.returncode, stderr=stderr.decode(errors='replace'))
            if child.returncode != 0 and record['exchange'] == 'passed':
                record['exchange'] = 'failed child after report'
    return record


def ordinary_pair(shutdown):
    writer, reader = socket.socketpair()
    with writer, reader:
        writer.setblocking(False)
        reader.setblocking(False)
        sent = writer.send(b'I\x01')
        if shutdown:
            writer.shutdown(socket.SHUT_WR)
        writer.close()
        return {'ordinary_pair': True, 'shutdown': shutdown, 'sent': sent,
                'first_recv': reader.recv(2).hex(), 'next_recv': reader.recv(1).hex()}


if __name__ == '__main__':
    assert sys.argv[1:] in ([], ['--trace'])
    os.chdir(ROOT)
    for half_close in (False, True):
        print(json.dumps(ordinary_pair(half_close)), flush=True)
    for count in (1, 8):
        for half_close in (False, True):
            print(json.dumps(exchange(count, half_close, sys.argv[1:] == ['--trace'])), flush=True)
        for _ in range(3):
            print(json.dumps(exchange(count, True, sys.argv[1:] == ['--trace'], retain=True)),
                  flush=True)
