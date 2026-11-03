"""Native test-only contrast for R1196; no product launch or authority."""
import array
import json
import os
from pathlib import Path
import selectors
import signal
import socket
import subprocess
import sys
import time


ROOT = next(p for p in Path(__file__).resolve().parents if (p / 'CLAUDE.md').is_file())


def exchange(capacity, shutdown, traced=False, retain=False, variant=None, publisher_hold='none',
             stop_before_publish=False):
    assert variant in (None, 'recv', 'osread', 'libc', 'poll')
    assert publisher_hold in ('none', 'adopt', 'exchange')
    sockets, descriptors, producers = [], set(), []
    record = {'capacity': capacity, 'shutdown': shutdown, 'traced': traced,
              'retain': retain, 'variant': variant, 'publisher_hold': publisher_hold,
              'stop_before_publish': stop_before_publish}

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
    child_stopped = False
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
        command = ['python3', '-I', '-B', '-S', receiver_path]
        if variant is not None:
            command = ['python3', '-I', '-B', '-S',
                       str(Path(__file__).relative_to(ROOT).with_name('io_receiver.py')), variant]
        child = subprocess.Popen(
            command,
            cwd=ROOT, stdin=receiver, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
        receiver.close()
        cut = time.monotonic() + 4
        if stop_before_publish:
            child.send_signal(signal.SIGSTOP)
            if child.returncode is not None:
                raise ChildProcessError('receiver exited before controlled stop')
            observed, status = os.waitpid(child.pid, os.WUNTRACED)
            assert observed == child.pid
            if not os.WIFSTOPPED(status):
                child.returncode = os.waitstatus_to_exitcode(status)
                raise ChildProcessError('receiver ended instead of stopping')
            child_stopped = True
        data = b'RB-SERIAL-PIPES-1\n' + bytes((capacity,))
        sent = startup.sendmsg([data], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                         array.array('i', rights))])
        assert sent == len(data)
        startup.shutdown(socket.SHUT_WR)
        close(source_read)
        close(report_write)
        def close_publishers():
            for publisher, _, reply_read, _ in producers:
                publisher.close()
                close(reply_read)

        if publisher_hold == 'none':
            close_publishers()
        if child_stopped:
            child.send_signal(signal.SIGCONT)
            child_stopped = False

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
        if publisher_hold == 'adopt':
            close_publishers()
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
            if child_stopped:
                child.send_signal(signal.SIGCONT)
            try:
                _, stderr = child.communicate(timeout=6)
            except subprocess.TimeoutExpired:
                child.kill()
                _, stderr = child.communicate()
            record.update(child_rc=child.returncode, stderr=stderr.decode(errors='replace'))
            if child.returncode != 0 and record['exchange'] == 'passed':
                record['exchange'] = 'failed child after report'
    return record


def ordinary_pair(shutdown, selector=None):
    writer, reader = socket.socketpair()
    with writer, reader:
        writer.setblocking(False)
        reader.setblocking(False)
        sent = writer.send(b'I\x01')
        if shutdown:
            writer.shutdown(socket.SHUT_WR)
        if selector is None:
            writer.close()
        else:
            assert selector in ('default', 'poll')
            factory = (selectors.DefaultSelector if selector == 'default'
                       else selectors.PollSelector)
            with factory() as ready:
                ready.register(reader, selectors.EVENT_READ)
                assert ready.select(.5)
        return {'ordinary_pair': True, 'shutdown': shutdown, 'sent': sent,
                'selector': selector, 'first_recv': reader.recv(2).hex(),
                'next_recv': reader.recv(1).hex()}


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
