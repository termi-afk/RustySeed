import http.server, socketserver, sys
PORT = int(sys.argv[1])
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass
    def do_GET(self):
        if self.path.startswith("/search"):
            body = (b'<html><a class="eZt8xd" href="/maps/place/abc">Maps</a>'
                    b'<a class="eZt8xd" href="/url?q=seed7">Seed7</a></html>')
            ctype = "text/html"
        elif self.path.startswith("/resolve"):
            body = ("http://127.0.0.1:%d/blob\n" % PORT).encode()
            ctype = "text/plain"
        elif self.path.startswith("/blob"):
            body = b"FAKEVIDEO-BYTES-1234567890\n"
            ctype = "application/octet-stream"
        else:
            self.send_response(404); self.end_headers(); return
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
with socketserver.TCPServer(("127.0.0.1", PORT), H) as s:
    s.serve_forever()
