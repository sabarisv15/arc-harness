import json,sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os; LOG=os.environ.get('MOCK_LOG','/tmp/arcmate-conn-e2e/mock.log')
class H(BaseHTTPRequestHandler):
    def log_message(self,*a): pass
    def handle_any(self):
        n=int(self.headers.get('content-length') or 0); b=self.rfile.read(n).decode() if n else ''
        p=self.path.split('/bot',1)[-1].split('/',1)[-1] if '/bot' in self.path else self.path.rsplit('/',1)[-1]
        with open(LOG,'a') as f: f.write(json.dumps({"m":p,"body":b})+"\n")
        r={"ok":True}
        if p.startswith('getMe'): r["result"]={"username":"arcmate_test_bot"}
        elif p.startswith('getUpdates'): r["result"]=[]
        elif p.startswith('sendMessage'): r["result"]={"message_id":77}
        elif p=='auth.test': r["team"]="ArcTeam"
        elif p=='chat.postMessage': r["ts"]="1.2"
        d=json.dumps(r).encode(); self.send_response(200); self.send_header('content-type','application/json'); self.send_header('content-length',str(len(d))); self.end_headers(); self.wfile.write(d)
    do_GET=handle_any; do_POST=handle_any
ThreadingHTTPServer(('127.0.0.1',int(sys.argv[1])),H).serve_forever()
