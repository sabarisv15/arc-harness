import http.client, json, sys, uuid
sys.path.insert(0, "/home/HAI")
sid = "smoke_pip_" + uuid.uuid4().hex[:4]
body = {"model": "arcnave", "stream": False, "session_id": sid, "workspace": sid, "effort": "standard", "web": True, "memory": False,
        "messages": [{"role": "user", "content": "In bash: pip install --user youtube-transcript-api, then python3 -c 'import youtube_transcript_api; print(\"import ok\")'. Also run: soffice --headless --version. Report both outputs exactly."}]}
c = http.client.HTTPConnection("127.0.0.1", 8900, timeout=600)
c.request("POST", "/v1/chat/completions", body=json.dumps(body).encode(), headers={"Content-Type": "application/json", "Authorization": "Bearer gaia", "X-User": "owner"})
r = c.getresponse(); d = json.loads(r.read()); print(r.status, d["choices"][0]["message"]["content"][-500:])
