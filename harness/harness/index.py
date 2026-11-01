"""Local search index: SQLite FTS5 (BM25) first, optional embeddings second.

Perplexity's own Projects experiment: grep/exploration beat pure vector search
(0.867 vs ~0.39 retrieval). So BM25 is the default path; embeddings
(pplx-embed-v2-0.6B / Qwen3-Embedding via an OpenAI-compatible /embeddings
endpoint) are optional and used for re-ranking the BM25 candidates.
"""
from __future__ import annotations

import hashlib
import http.client
import json
import math
import re
import sqlite3
import urllib.parse
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple

from .config import settings

_WS = re.compile(r"\s+")


def chunk_text(text: str, size: int = 900, overlap: int = 150) -> List[str]:
    text = _WS.sub(" ", text or "").strip()
    if not text:
        return []
    out = []
    i = 0
    while i < len(text):
        out.append(text[i:i + size])
        i += size - overlap
    return out


class Index:
    def __init__(self, db_path: Optional[str] = None, embed_url: str = "", embed_model: str = ""):
        self.db_path = db_path or settings().paths.index_db
        Path(self.db_path).parent.mkdir(parents=True, exist_ok=True)
        self.embed_url = embed_url
        self.embed_model = embed_model
        self.conn = sqlite3.connect(self.db_path, check_same_thread=False)
        self.conn.execute("PRAGMA journal_mode=WAL")
        self._labels: Dict[Tuple[str, str], List[str]] = {}
        self.conn.execute("""CREATE TABLE IF NOT EXISTS labels(scope TEXT, doc TEXT, page INTEGER, label TEXT, PRIMARY KEY(scope, doc, page))""")
        self.conn.execute("""CREATE TABLE IF NOT EXISTS docs(
            id INTEGER PRIMARY KEY, scope TEXT, doc TEXT, page INTEGER, chunk INTEGER, text TEXT, hash TEXT, emb BLOB)""")
        self.conn.execute("CREATE INDEX IF NOT EXISTS docs_scope ON docs(scope, doc)")
        self.conn.execute("CREATE VIRTUAL TABLE IF NOT EXISTS fts USING fts5(text, scope UNINDEXED, doc UNINDEXED, page UNINDEXED, chunk UNINDEXED, content='docs', content_rowid='id', tokenize='unicode61 remove_diacritics 0')")
        self.conn.execute("""CREATE TRIGGER IF NOT EXISTS docs_ai AFTER INSERT ON docs BEGIN
            INSERT INTO fts(rowid, text, scope, doc, page, chunk) VALUES (new.id, new.text, new.scope, new.doc, new.page, new.chunk); END""")
        self.conn.execute("""CREATE TRIGGER IF NOT EXISTS docs_ad AFTER DELETE ON docs BEGIN
            INSERT INTO fts(fts, rowid, text, scope, doc, page, chunk) VALUES('delete', old.id, old.text, old.scope, old.doc, old.page, old.chunk); END""")
        self.conn.commit()

    # ---------------- write ----------------
    def add_document(self, scope: str, doc: str, pages: List[str], replace: bool = True, labels: Optional[List[str]] = None) -> int:
        """pages: list of page texts (index = page-1). labels: printed page numbers (optional). Returns number of chunks."""
        if labels and len(labels) == len(pages):
            self._labels[(scope, doc)] = labels
        if replace:
            self.conn.execute("DELETE FROM docs WHERE scope=? AND doc=?", (scope, doc))
        n = 0
        rows = []
        for pi, ptxt in enumerate(pages, 1):
            for ci, ch in enumerate(chunk_text(ptxt)):
                h = hashlib.md5(ch.encode()).hexdigest()
                rows.append((scope, doc, pi, ci, ch, h, None))
                n += 1
        self.conn.executemany("INSERT INTO docs(scope, doc, page, chunk, text, hash, emb) VALUES (?,?,?,?,?,?,?)", rows)
        if labels and len(labels) == len(pages):
            self.conn.execute("DELETE FROM labels WHERE scope=? AND doc=?", (scope, doc))
            self.conn.executemany("INSERT INTO labels(scope, doc, page, label) VALUES (?,?,?,?)",
                                  [(scope, doc, i, lab) for i, lab in enumerate(labels, 1)])
        self.conn.commit()
        if self.embed_url and rows:
            self._embed_missing(scope, doc)
        return n

    def remove_document(self, scope: str, doc: str) -> None:
        self.conn.execute("DELETE FROM docs WHERE scope=? AND doc=?", (scope, doc))
        self.conn.commit()

    def list_documents(self, scope: str) -> List[Tuple[str, int]]:
        cur = self.conn.execute("SELECT doc, COUNT(*) FROM docs WHERE scope=? GROUP BY doc ORDER BY doc", (scope,))
        return [(r[0], r[1]) for r in cur.fetchall()]

    # ---------------- read ----------------
    def search(self, scope: str, query: str, k: int = 8, use_embeddings: bool = True) -> List[Dict[str, Any]]:
        q = _fts_query(query)
        if not q:
            return []
        cur = self.conn.execute(
            "SELECT d.id, d.doc, d.page, d.chunk, d.text, bm25(fts) AS score FROM fts JOIN docs d ON d.id = fts.rowid "
            "WHERE fts MATCH ? AND d.scope=? ORDER BY score LIMIT ?", (q, scope, max(k * 4, 20)))
        rows = [{"id": r[0], "doc": r[1], "page": r[2], "chunk": r[3], "text": r[4], "bm25": r[5]} for r in cur.fetchall()]
        if not rows:
            # fallback: substring LIKE on the longest query word (Tamil/typos)
            words = sorted(re.findall(r"\w+", query), key=len, reverse=True)[:2]
            for w in words:
                cur = self.conn.execute("SELECT id, doc, page, chunk, text FROM docs WHERE scope=? AND text LIKE ? LIMIT ?", (scope, f"%{w}%", k))
                rows += [{"id": r[0], "doc": r[1], "page": r[2], "chunk": r[3], "text": r[4], "bm25": 0.0} for r in cur.fetchall()]
                if rows:
                    break
        if use_embeddings and self.embed_url and rows:
            qv = self._embed([query])
            if qv:
                qv = qv[0]
                for r in rows:
                    ev = self._get_emb(r["id"])
                    r["cos"] = _cos(qv, ev) if ev else 0.0
                rows.sort(key=lambda r: (-(r.get("cos", 0.0)), r["bm25"]))
        out = rows[:k]
        for r in out:
            lab = self.conn.execute("SELECT label FROM labels WHERE scope=? AND doc=? AND page=?", (scope, r["doc"], r["page"])).fetchone()
            r["label"] = lab[0] if lab else str(r["page"])
        return out

    # ---------------- embeddings (optional) ----------------
    def _embed(self, texts: List[str]) -> Optional[List[List[float]]]:
        if not self.embed_url:
            return None
        try:
            u = urllib.parse.urlparse(self.embed_url)
            conn = http.client.HTTPConnection(u.hostname, u.port or 80, timeout=120)
            body = json.dumps({"model": self.embed_model, "input": texts})
            conn.request("POST", (u.path.rstrip("/") or "/v1") + "/embeddings", body=body, headers={"Content-Type": "application/json"})
            payload = json.loads(conn.getresponse().read().decode())
            conn.close()
            return [d["embedding"] for d in payload.get("data", [])]
        except Exception:
            return None

    def _embed_missing(self, scope: str, doc: str) -> None:
        cur = self.conn.execute("SELECT id, text FROM docs WHERE scope=? AND doc=? AND emb IS NULL", (scope, doc))
        rows = cur.fetchall()
        for i in range(0, len(rows), 32):
            batch = rows[i:i + 32]
            vecs = self._embed([t for _, t in batch])
            if not vecs:
                return
            for (rid, _), v in zip(batch, vecs):
                self.conn.execute("UPDATE docs SET emb=? WHERE id=?", (json.dumps(v).encode(), rid))
        self.conn.commit()

    def _get_emb(self, rid: int) -> Optional[List[float]]:
        r = self.conn.execute("SELECT emb FROM docs WHERE id=?", (rid,)).fetchone()
        if r and r[0]:
            return json.loads(r[0].decode())
        return None


def _fts_query(q: str) -> str:
    words = [w for w in re.findall(r"[\w஀-௿]+", q) if len(w) > 1]
    if not words:
        return ""
    return " OR ".join(f'"{w}"' for w in words[:12])


def _cos(a: List[float], b: List[float]) -> float:
    num = sum(x * y for x, y in zip(a, b))
    da = math.sqrt(sum(x * x for x in a)) or 1.0
    db = math.sqrt(sum(y * y for y in b)) or 1.0
    return num / (da * db)
