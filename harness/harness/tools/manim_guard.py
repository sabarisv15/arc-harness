"""The static check every render_animation scene passes before it runs (and again inside manim_run.py).

The scene is model-written Python that runs on the user's laptop, so it may only describe an animation: imports are
limited to manim, math, random and numpy; nothing that opens files, runs code, reaches the network or walks object
internals (dunder attributes, getattr) is allowed. Same idea as Python's own restricted-execution practice (an AST
allowlist before exec, as RestrictedPython does), kept small for one job. Stdlib only: it is imported by the harness
and by the runner in the manim venv.
"""
from __future__ import annotations

import ast
from typing import List

ALLOWED_MODULES = {"manim", "math", "random", "numpy"}
BAD_NAMES = {
    "open", "exec", "eval", "compile", "__import__", "globals", "locals", "vars", "getattr", "setattr", "delattr",
    "input", "breakpoint", "help", "exit", "quit", "memoryview", "classmethod", "staticmethod", "type", "object",
    "__builtins__", "__subclasses__", "__mro__", "__bases__", "__class__", "__globals__", "__code__", "__closure__",
    "__dict__", "importlib", "builtins", "sys", "os", "subprocess", "ctypes", "socket",
    # manim names that read files or change the renderer's settings (output folder, quality)
    "config", "tempconfig", "ImageMobject", "SVGMobject", "Code", "VideoMobject",
}
BAD_ATTRS = {
    "add_sound", "load", "save", "savez", "savez_compressed", "savetxt", "loadtxt", "genfromtxt", "fromfile", "tofile",
    "memmap", "ctypeslib", "lib", "DataSource", "system", "popen", "file_writer", "renderer", "render",
    # PY-01: frame, generator, coroutine, async-generator, traceback, code, and format introspection attributes
    "gi_frame", "gi_code", "gi_yieldfrom", "gi_running",
    "cr_frame", "cr_code", "cr_await", "cr_running",
    "ag_frame", "ag_code", "ag_await", "ag_running",
    "f_back", "f_globals", "f_locals", "f_builtins", "f_code", "f_trace",
    "tb_frame", "tb_next", "co_code", "co_consts",
    "func_globals", "func_code", "im_func", "im_self",
    "mro", "format", "format_map",
    "__subclasses__", "__mro__", "__bases__", "__class__", "__builtins__", "__globals__", "__code__", "__closure__",
    "__dict__", "__import__", "__loader__", "__spec__", "__init_subclass__", "__reduce__", "__reduce_ex__",
}
NO_LATEX = {"Tex", "MathTex", "SingleStringMathTex", "BulletedList", "Title", "DecimalMatrix", "IntegerMatrix", "Matrix"}


def check_scene(code: str, scene: str) -> List[str]:
    """Problems found (empty list = allowed). Messages are written for the model to fix its code."""
    try:
        tree = ast.parse(code)
    except SyntaxError as e:
        return [f"line {e.lineno}: syntax error: {e.msg}"]
    out: List[str] = []
    found_scene = False
    top_level_nodes = set(tree.body)
    for n in ast.walk(tree):
        line = getattr(n, "lineno", "?")
        if isinstance(n, ast.Import):
            if n not in top_level_nodes:
                out.append(f"line {line}: nested import is not allowed")
            for a in n.names:
                if a.name.split(".")[0] not in ALLOWED_MODULES:
                    out.append(f"line {line}: import {a.name} is not allowed (only manim, math, random, numpy)")
        elif isinstance(n, ast.ImportFrom):
            if n not in top_level_nodes:
                out.append(f"line {line}: nested from-import is not allowed")
            if (n.module or "").split(".")[0] not in ALLOWED_MODULES or n.level:
                out.append(f"line {line}: from {n.module} import is not allowed (only manim, math, random, numpy)")
        elif isinstance(n, (ast.GeneratorExp, ast.Yield, ast.YieldFrom, ast.AsyncFunctionDef, ast.Await, ast.AsyncFor, ast.AsyncWith)):
            out.append(f"line {line}: generators/coroutines are not allowed in a scene")
        elif isinstance(n, ast.Name):
            if n.id in BAD_NAMES or n.id.startswith("__"):
                out.append(f"line {line}: {n.id} is not allowed in a scene")
            elif n.id in NO_LATEX:
                out.append(f"line {line}: {n.id} needs LaTeX, which is not installed; use Text (formulas as plain "
                           f"text such as 'V = I × R', 'πr²')")
        elif isinstance(n, ast.Attribute):
            if n.attr.startswith("_"):
                out.append(f"line {line}: attribute .{n.attr} is not allowed")
            elif n.attr in BAD_ATTRS:
                out.append(f"line {line}: .{n.attr} is not allowed in a scene")
        elif isinstance(n, ast.Constant) and isinstance(n.value, str) and "__" in n.value:
            out.append(f"line {line}: strings with '__' are not allowed")
        elif isinstance(n, (ast.Global, ast.Nonlocal)):
            out.append(f"line {line}: global/nonlocal is not allowed")
        elif isinstance(n, ast.ClassDef) and n.name == scene:
            found_scene = True
    if not found_scene:
        out.append(f"no class named {scene} (write `class {scene}(Scene):` with a construct(self) method)")
    return out[:12]
