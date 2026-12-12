"""temporal_typing imported under `if TYPE_CHECKING:`, or in a `try` whose
`except ImportError:` stands in for it, as a library that keeps it optional
does. tanny read only a module's top-level statements, found no model, and
printed nothing (#8); it reads them as a type checker does.

Expected:
    checking_model: FAIL contract checking
    trying_model: FAIL contract trying
    kept_model: PASS
"""

import typing
from typing import Annotated

if typing.TYPE_CHECKING:
    from temporal_typing import Ensures, Model
else:
    try:
        from temporal_typing import Ensures, Model
    except ImportError:
        Ensures = Model = lambda *a, **k: None

try:
    from temporal_typing import Requires
except (ModuleNotFoundError, ImportError):
    Requires = None


def checking(n: int) -> Annotated[int, Ensures(lambda n, result: result == n)]:
    return n * 2


def trying(n: int) -> Annotated[int, Ensures(lambda n, result: result < n)]:
    return n


# a Requires read is kept: without it, n == 0 fails
def kept(n: int) -> Annotated[int, Requires(lambda n: n >= 1), Ensures(lambda n, result: result >= 1)]:
    return n


checking_model = Model(checking, domains={int: range(4)})
trying_model = Model(trying, domains={int: range(4)})
kept_model = Model(kept, domains={int: range(4)})
