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
import threading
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
        # one connection, used from the event loop and from worker threads (ingest indexes in asyncio.to_thread):
        # every method takes this lock, so a search never runs inside another thread's half-written transaction
        self._lock = threading.RLock()
        self.conn = sqlite3.connect(self.db_path, check_same_thread=False)
        self.conn.execute("PRAGMA journal_mode=WAL")
        self.conn.execute("""CREATE TABLE IF NOT EXISTS labels(scope TEXT, doc TEXT, page INTEGER, label TEXT, PRIMARY KEY(scope, doc, page))""")
        self.conn.execute("""CREATE TABLE IF NOT EXISTS docs(
            id INTEGER PRIMARY KEY, scope TEXT, doc TEXT, page INTEGER, chunk INTEGER, text TEXT, hash TEXT, emb BLOB,
            src TEXT, label TEXT)""")
        # 2026-11-10: src = content hash of the file the rows come from, label = the printed page number. Rows were
        # keyed by (scope, file name) only, so two different files with one name replaced each other. An index made
        # before this gets the columns added; its rows keep src NULL ("source unknown") and their labels table.
        cols = {r[1] for r in self.conn.execute("PRAGMA table_info(docs)").fetchall()}
        for col in ("src", "label"):
            if col not in cols:
                self.conn.execute(f"ALTER TABLE docs ADD COLUMN {col} TEXT")
        self.conn.execute("CREATE INDEX IF NOT EXISTS docs_scope ON docs(scope, doc)")
        self.conn.execute("CREATE VIRTUAL TABLE IF NOT EXISTS fts USING fts5(text, scope UNINDEXED, doc UNINDEXED, page UNINDEXED, chunk UNINDEXED, content='docs', content_rowid='id', tokenize='unicode61 remove_diacritics 0')")
        self.conn.execute("""CREATE TRIGGER IF NOT EXISTS docs_ai AFTER INSERT ON docs BEGIN
            INSERT INTO fts(rowid, text, scope, doc, page, chunk) VALUES (new.id, new.text, new.scope, new.doc, new.page, new.chunk); END""")
        self.conn.execute("""CREATE TRIGGER IF NOT EXISTS docs_ad AFTER DELETE ON docs BEGIN
            INSERT INTO fts(fts, rowid, text, scope, doc, page, chunk) VALUES('delete', old.id, old.text, old.scope, old.doc, old.page, old.chunk); END""")
        self.conn.commit()

    # ---------------- write ----------------
    def add_document(self, scope: str, doc: str, pages: List[str], replace: bool = True, labels: Optional[List[str]] = None,
                     src: str = "") -> int:
        """pages: list of page texts (index = page-1). labels: printed page numbers (optional). src: the file's content
        hash. replace removes the earlier rows of this file (same scope, name and src) and rows of that name whose
        source is unknown; rows of another file with the same name stay. Returns number of chunks."""
        src = src or ""
        with self._lock:
            if replace:
                self._delete(scope, doc, src)
            n = 0
            rows = []
            use_labels = bool(labels) and len(labels) == len(pages)
            for pi, ptxt in enumerate(pages, 1):
                lab = str(labels[pi - 1]) if use_labels else None
                for ci, ch in enumerate(chunk_text(ptxt)):
                    h = hashlib.md5(ch.encode()).hexdigest()
                    rows.append((scope, doc, pi, ci, ch, h, None, src, lab))
                    n += 1
            self.conn.executemany("INSERT INTO docs(scope, doc, page, chunk, text, hash, emb, src, label) VALUES (?,?,?,?,?,?,?,?,?)", rows)
            self.conn.commit()
            if self.embed_url and rows:
                self._embed_missing(scope, doc)
        return n

    def _delete(self, scope: str, doc: str, src: Optional[str]) -> None:
        """src None: every file of that name. Otherwise that file's rows and the rows of unknown source."""
        if src is None:
            self.conn.execute("DELETE FROM docs WHERE scope=? AND doc=?", (scope, doc))
        else:
            self.conn.execute("DELETE FROM docs WHERE scope=? AND doc=? AND COALESCE(src,'') IN (?, '')", (scope, doc, src))
        # the old labels table belongs to the rows of unknown source, which are gone now
        self.conn.execute("DELETE FROM labels WHERE scope=? AND doc=?", (scope, doc))

    def remove_document(self, scope: str, doc: str, src: Optional[str] = None) -> None:
        """Without src: every file of that name in the scope. With src: only the file with that content hash."""
        with self._lock:
            if src:
                self.conn.execute("DELETE FROM docs WHERE scope=? AND doc=? AND src=?", (scope, doc, src))
            else:
                self._delete(scope, doc, None)
            self.conn.commit()

    def has_document(self, scope: str, doc: str, src: str) -> bool:
        """True when the file with this name and content hash is indexed in the scope."""
        with self._lock:
            return self.conn.execute("SELECT 1 FROM docs WHERE scope=? AND doc=? AND src=? LIMIT 1",
                                     (scope, doc, src or "")).fetchone() is not None

    def list_documents(self, scope: str) -> List[Tuple[str, int]]:
        """(name, chunks) per indexed file; two files with one name are two entries."""
        with self._lock:
            cur = self.conn.execute("SELECT doc, COUNT(*) FROM docs WHERE scope=? GROUP BY doc, COALESCE(src,'') "
                                    "ORDER BY doc, COALESCE(src,'')", (scope,))
            return [(r[0], r[1]) for r in cur.fetchall()]

    # ---------------- read ----------------
    def search(self, scope: str, query: str, k: int = 8, use_embeddings: bool = True) -> List[Dict[str, Any]]:
        q = _fts_query(query)
        if not q:
            return []
        with self._lock:
            return self._search(scope, query, q, k, use_embeddings)

    def _search(self, scope: str, query: str, q: str, k: int, use_embeddings: bool) -> List[Dict[str, Any]]:
        keys = ["id", "doc", "page", "chunk", "text", "src", "label", "bm25"]
        cur = self.conn.execute(
            "SELECT d.id, d.doc, d.page, d.chunk, d.text, d.src, d.label, bm25(fts) AS score FROM fts JOIN docs d ON d.id = fts.rowid "
            "WHERE fts MATCH ? AND d.scope=? ORDER BY score LIMIT ?", (q, scope, max(k * 4, 20)))
        rows = [dict(zip(keys, r)) for r in cur.fetchall()]
        if not rows:
            # fallback: substring LIKE on the longest query word (Tamil/typos)
            words = [w for w in sorted(re.findall(r"\w+", query), key=len, reverse=True) if len(w) >= 3][:2]
            for w in words:        # a full scan of the scope's rows: short words are left out (audit 2026-11-07 F36)
                cur = self.conn.execute("SELECT id, doc, page, chunk, text, src, label, 0.0 FROM docs WHERE scope=? AND text LIKE ? LIMIT ?", (scope, f"%{w}%", k))
                rows += [dict(zip(keys, r)) for r in cur.fetchall()]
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
            r["src"] = r["src"] or ""
            if r["label"] is None:      # no printed number stored with the row: the old labels table, else the PDF page
                lab = None
                if not r["src"]:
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
