# CHECKLIST — Day 3 (v0.1.2)

Day 2: eval 100%, flips 0/36, resume works, w08 fixed, UI tasks OK. Speed ceiling 95 tok/s = 52 base × 1.8 MTP (attention backend irrelevant).
Tamil: RAG fixes terms present in retrieved text; invented terms + defective ingest text were the gaps.

v0.1.2 adds: Day-2 VM patches merged (sandbox env/binds, html2pdf Tamil→LibreOffice, install sandbox deps + LibreOffice + flashinfer-jit-cache, serve.sh CUDA PATH),
Tamil ingest repair (reading-order extraction instead of -layout, U+FFFD vowel-sign repair, defect-based VLM route, printed page labels),
`tamil-terms` glossary skill (109 TN textbook terms) auto-injected into tutor/student lanes for Tamil questions, [doc p.N] citation rule,
receipt file scan (catches script-written files), receipt shows latest task.

## 0. Update (5 min) — VM is RUNNING with watchdog OFF (billing!). Stop it when done: gcloud compute instances stop ...
```bash
# laptop
gcloud compute scp "C:\Users\HAI\Documents\full stack\arcnave-harness-v0.1.2.tar.gz" arcnave-train-v3:~ --zone asia-south2-a --tunnel-through-iap
# VM  (disk is 99% full: free space first)
df -h / ; pip cache purge; docker system prune -f 2>/dev/null; du -sh /opt/arc/* ~/.cache/huggingface/hub/* | sort -h | tail
tmux kill-server; mv arcnave-harness arcnave-harness-day2; tar xzf arcnave-harness-v0.1.2.tar.gz
mv arcnave-harness-day2/.venv arcnave-harness/.venv; cd arcnave-harness; ./install.sh   # installs sandbox python deps + libreoffice + jit-cache
python3 -m unittest tests.test_harness
tmux new -d -s vllm './serve.sh mtp'; sleep 100; curl -s localhost:8000/v1/models
tmux new -d -s api './run.sh'; sleep 3; curl -s localhost:8080/health
```
- [ ] 21/21, health ok, sandbox bwrap ok, `Using FLASHINFER` in vllm log without manual PATH
- [ ] In sandbox: `curl -s -X POST localhost:8080/v1/chat/completions -H 'Content-Type: application/json' -d '{"model":"arcnave-worker","messages":[{"role":"user","content":"Run python3 -c \"import matplotlib, pptx, docx, openpyxl, numpy; print(1)\" and report"}]}'` → prints 1

## 1. Tamil ingest + RAG re-test (20 min) — the main Day-3 item
```bash
python3 scripts/ingest_folder.py tamil_units syllabus      # re-ingest the two Samacheer unit PDFs with the repaired extractor
grep -c $'\xef\xbf\xbd' data/uploads/*/pages/*.md            # U+FFFD count should be 0 (or near)
head -20 data/uploads/<hash>/pages/003.md                    # columns in reading order? (one paragraph after another, not interleaved)
cat data/uploads/<hash>/manifest.json | python3 -m json.tool | grep -A3 page_labels   # printed page numbers?
```
- [ ] U+FFFD gone, columns in order, route: any pages sent to VLM? (`"route"` list) — if VLM pages > 0, read one: Tamil transcription quality
- [ ] Student lane: s01 (நியூட்டன் 2nd law), s06 (water cycle Tamil), s01b (நிறை vs எடை), + "ஒடுங்குதல் என்றால் என்ன?" → check: textbook terms (நிறை, ஒடுங்குதல், பருப்பொருள்), `[doc p.N]` citations with printed page numbers, no script leak
- [ ] Same 4 questions with NO syllabus index (`/docs?scope=syllabus` empty or use scope "none") → glossary alone fixes terms?
- [ ] Record wrong terms still produced → I extend glossary.csv

## 2. Eval + speed (30 min)
```bash
python3 -m eval.runner --trials 3 --model qwen3.8-27b --out eval/results_day3.json
python3 scripts/bench.py
```
- [ ] still 100% / flip 0; worker avg steps/wall vs Day 2 (receipt `Files touched` now lists chart.png etc.)
- [ ] bench: tok/s unchanged (~95) expected; TTFT

## 3. DFlash2 — the only path to 150+ tok/s (60 min, optional, needs ~30 GB disk)
```bash
# free disk first (old bf16 model in /opt/arc is 53 GB if no longer needed — ASK before deleting)
pip install "vllm[dflash]" 2>/dev/null || pip install git+https://github.com/z-lab/vllm@dflash   # check z-lab/dflash README for the current install line
hf download RadixArk/Qwen3.8-27B-NVFP4-BF16-LMHead; hf download z-lab/Qwen3.8-27B-DFlash2
tmux kill-session -t vllm; tmux new -d -s vllm './serve.sh dflash2'; python3 scripts/bench.py
```
- [ ] tok/s code/prose at low effort; acceptance length in vllm log; if < 130 → note and revert to mtp

## 4. LibreChat demo (15 min)
- [ ] librechat.yaml custom endpoint (README) pointing to http://<vm>:8080/v1 (LibreChat stack already runs on :3080 on this VM) → arcnave-student model → Tamil doubt → answer streams; tool steps show in reasoning block for arcnave-worker

## 5. Stop the VM (billing)
```bash
gcloud compute instances stop arcnave-train-v3 --zone asia-south2-a
```

## Results → CHECKLIST_RESULTS.md "## Day 3" (same format). Attach 3 Tamil answers verbatim.
