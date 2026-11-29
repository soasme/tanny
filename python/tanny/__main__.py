import os
import subprocess
import sys

from tanny import find_tanny_bin

if __name__ == "__main__":
    tanny = find_tanny_bin()
    if sys.platform == "win32":
        sys.exit(subprocess.run([tanny, *sys.argv[1:]]).returncode)
    os.execvp(tanny, [tanny, *sys.argv[1:]])
