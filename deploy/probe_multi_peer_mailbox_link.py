"""Loopback HTTP relay with controlled faults for one test peer."""

from contextlib import contextmanager, suppress
from http.client import HTTPConnection, HTTPException
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import socket
from threading import Lock, Thread
from urllib.parse import urlsplit, urlunsplit


_EVENTS = "/v1/messages/events"
_SEND = "/v1/messages"
_HOP_HEADERS = {"connection", "keep-alive", "transfer-encoding", "host", "content-length"}


def disconnect(stream):
    with suppress(OSError):
        stream.shutdown(socket.SHUT_RDWR)


class MailboxLink:
    def __init__(self):
        self.lock = Lock()
        self.blocked = False
        self.streams = set()
        self.duplicated_hints = 0
        self.drop_ack = None
        self.drop_send_recipient = None
        self.dropped_receipt = None

    def block_streams(self):
        with self.lock:
            self.blocked = True
            streams = list(self.streams)
        for downstream, upstream in streams:
            disconnect(downstream)
            disconnect(upstream)
        return len(streams)

    def restore_streams(self):
        with self.lock:
            self.blocked = False

    def lose_ack_reply(self, message):
        with self.lock:
            self.drop_ack = f"/v1/messages/{message}/ack"
            self.dropped_receipt = None

    def hold_send_replies(self, recipient):
        with self.lock:
            self.drop_send_recipient = recipient
            self.dropped_receipt = None

    def restore_send_replies(self):
        with self.lock:
            self.drop_send_recipient = None

    def duplicate_count(self):
        with self.lock:
            return self.duplicated_hints

    def lost_receipt(self):
        with self.lock:
            return self.dropped_receipt

    @contextmanager
    def subscribe(self, downstream, upstream):
        streams = (downstream, upstream)
        with self.lock:
            allowed = not self.blocked
            if allowed:
                self.streams.add(streams)
        try:
            yield allowed
        finally:
            with self.lock:
                self.streams.discard(streams)


@contextmanager
def relay(onboarding):
    upstream = urlsplit(onboarding)
    if upstream.scheme != "http" or upstream.hostname != "127.0.0.1" or not upstream.port:
        raise ValueError("The mailbox test relay requires a private loopback HTTP server")
    link = MailboxLink()

    class Handler(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def log_message(self, *_):
            pass

        def do_GET(self):
            self.forward()

        def do_POST(self):
            self.forward()

        def forward(self):
            path = urlsplit(self.path)
            if path.scheme or path.netloc or not path.path.startswith("/"):
                self.send_error(400)
                return
            connection = HTTPConnection(upstream.hostname, upstream.port, timeout=16)
            try:
                connection.connect()
                if self.command == "GET" and path.path == _EVENTS:
                    with link.subscribe(self.connection, connection.sock) as allowed:
                        if allowed:
                            self.forward_stream(self.request_upstream(connection))
                        else:
                            self.send_error(503, "Fixture stream is unavailable")
                else:
                    self.forward_response(self.request_upstream(connection), path.path)
            except (OSError, HTTPException):
                disconnect(self.connection)
            finally:
                connection.close()

        def request_upstream(self, connection):
            length = int(self.headers.get("Content-Length", 0))
            headers = {key: value for key, value in self.headers.items() if key.lower() not in _HOP_HEADERS}
            connection.request(self.command, self.path, self.rfile.read(length) if length else None, headers)
            return connection.getresponse()

        def start_response(self, response, length=None):
            self.send_response_only(response.status)
            for key, value in response.getheaders():
                if key.lower() not in _HOP_HEADERS:
                    self.send_header(key, value)
            if length is None:
                self.send_header("Transfer-Encoding", "chunked")
            else:
                self.send_header("Content-Length", str(length))
            self.send_header("Connection", "close")
            self.end_headers()

        def forward_response(self, response, path):
            body = response.read()
            lose_reply = False
            with link.lock:
                if self.command == "POST" and path == link.drop_ack and response.status == 200:
                    link.dropped_receipt = json.loads(body)
                    link.drop_ack = None
                    lose_reply = True
                elif (self.command == "POST" and path == _SEND and response.status in (200, 201)
                      and link.drop_send_recipient is not None):
                    receipt = json.loads(body)
                    if receipt["recipient_role"] == link.drop_send_recipient:
                        if link.dropped_receipt is None:
                            link.dropped_receipt = receipt
                        lose_reply = True
            if lose_reply:
                disconnect(self.connection)
                return
            self.start_response(response, len(body))
            self.wfile.write(body)

        def forward_stream(self, response):
            if response.status != 200:
                self.forward_response(response, _EVENTS)
                return
            self.start_response(response)
            frame = []
            while line := response.readline():
                frame.append(line)
                if line not in (b"\n", b"\r\n"):
                    continue
                data = b"".join(frame)
                chunk = f"{len(data):x}\r\n".encode("ascii") + data + b"\r\n"
                self.wfile.write(chunk)
                if any(line.rstrip() == b"event: mailbox_changed" for line in frame):
                    self.wfile.write(chunk)
                    with link.lock:
                        link.duplicated_hints += 1
                self.wfile.flush()
                frame.clear()
            self.wfile.write(b"0\r\n\r\n")
            self.wfile.flush()

    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        thread = Thread(target=server.serve_forever, kwargs={"poll_interval": 0.1})
        thread.start()
        try:
            downstream = urlunsplit(upstream._replace(netloc=f"127.0.0.1:{server.server_port}"))
            yield downstream, link
        finally:
            link.block_streams()
            server.shutdown()
            thread.join(timeout=3)
            if thread.is_alive():
                raise RuntimeError("The mailbox test relay did not stop")
