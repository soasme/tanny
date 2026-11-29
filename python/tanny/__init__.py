"""tanny checks Python's temporal typing. The checker is the ``tanny``
executable this package installs; ``find_tanny_bin()`` gives its path."""

from __future__ import annotations

import os
import sys
import sysconfig

__all__ = ["find_tanny_bin"]


def find_tanny_bin() -> str:
    """The path of the ``tanny`` executable installed with this package."""
    exe = "tanny" + (sysconfig.get_config_var("EXE") or "")
    for scheme in (sysconfig.get_preferred_scheme("user"), None):
        scripts = sysconfig.get_path("scripts", scheme) if scheme else sysconfig.get_path("scripts")
        path = os.path.join(scripts, exe)
        if os.path.isfile(path):
            return path
    path = os.path.join(os.path.dirname(sys.executable), exe)
    if os.path.isfile(path):
        return path
    raise FileNotFoundError(f"no {exe} beside this Python")
