"""Streamed-text repetition detector (fix H, reused by parser fix J).

Port of Gemini CLI's content-loop detection (google-gemini/gemini-cli,
packages/core/src/services/loopDetectionService.ts: checkContentLoop, truncateAndUpdate,
analyzeContentChunksForLoop, isLoopDetectedForChunk, resetContentTracking):
the same 50-character chunk seen 10 times, close together (average gap <= 5 chunks), with at most
floor(10/2) distinct periods between the occurrences. Not analysed inside ``` code blocks, and the
tracking resets when a list / table / heading / blockquote / fence / divider chunk arrives.

One detector per model call (Gemini resets it per turn). It only reports; the owner of the reasoning
stream (orchestrator, through the reasoning_stall guard, or the page parser) decides what to do.
"""
from __future__ import annotations

import hashlib
import re
from typing import Dict, List

CONTENT_LOOP_THRESHOLD = 10
CONTENT_CHUNK_SIZE = 50
MAX_HISTORY_LENGTH = 5000

_TABLE = re.compile(r"(^|\n)\s*(\|.*\||[|+-]{3,})")
_LIST_BULLET = re.compile(r"(^|\n)\s*[*-+]\s")
_LIST_NUM = re.compile(r"(^|\n)\s*\d+\.\s")
_HEADING = re.compile(r"(^|\n)#+\s")
_QUOTE = re.compile(r"(^|\n)>\s")
_DIVIDER = re.compile(r"^[+-_=*─-╿]+\Z")     # the character class is copied as written upstream


class RepetitionDetector:
    def __init__(self) -> None:
        self.history = ""
        self.stats: Dict[str, List[int]] = {}
        self.last_index = 0
        self.in_code_block = False
        self.hit = ""                                  # the repeated chunk once a loop is found

    # ---------------------------------------------------------------- public
    def feed(self, content: str) -> bool:
        """Add streamed text; True when a repetition loop is detected (stays True afterwards)."""
        if self.hit:
            return True
        if not content:
            return False
        fences = content.count("```")
        if (fences or _TABLE.search(content) or _LIST_BULLET.search(content) or _LIST_NUM.search(content)
                or _HEADING.search(content) or _QUOTE.search(content) or _DIVIDER.match(content)):
            self._reset()
        was_in_code = self.in_code_block
        if fences % 2:
            self.in_code_block = not self.in_code_block
        if was_in_code or self.in_code_block or _DIVIDER.match(content):
            return False
        self.history += content
        self._truncate()
        return self._analyse()

    # ---------------------------------------------------------------- internals
    def _reset(self) -> None:
        self.history = ""
        self.stats.clear()
        self.last_index = 0

    def _truncate(self) -> None:
        if len(self.history) <= MAX_HISTORY_LENGTH:
            return
        cut = len(self.history) - MAX_HISTORY_LENGTH
        self.history = self.history[cut:]
        self.last_index = max(0, self.last_index - cut)
        for h in list(self.stats):
            idx = [i - cut for i in self.stats[h] if i - cut >= 0]
            if idx:
                self.stats[h] = idx
            else:
                del self.stats[h]

    def _analyse(self) -> bool:
        while self.last_index + CONTENT_CHUNK_SIZE <= len(self.history):
            chunk = self.history[self.last_index:self.last_index + CONTENT_CHUNK_SIZE]
            if self._is_loop(chunk, hashlib.sha256(chunk.encode("utf-8")).hexdigest()):
                self.hit = chunk
                return True
            self.last_index += 1
        return False

    def _is_loop(self, chunk: str, h: str) -> bool:
        idx = self.stats.get(h)
        if idx is None:
            self.stats[h] = [self.last_index]
            return False
        if self.history[idx[0]:idx[0] + CONTENT_CHUNK_SIZE] != chunk:      # hash collision
            return False
        idx.append(self.last_index)
        if len(idx) < CONTENT_LOOP_THRESHOLD:
            return False
        recent = idx[-CONTENT_LOOP_THRESHOLD:]
        if (recent[-1] - recent[0]) / (CONTENT_LOOP_THRESHOLD - 1) > CONTENT_CHUNK_SIZE * 5:
            return False
        periods = {self.history[recent[i]:recent[i + 1]] for i in range(len(recent) - 1)}
        return len(periods) <= CONTENT_LOOP_THRESHOLD // 2
