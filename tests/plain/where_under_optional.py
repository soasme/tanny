"""A parameter's Where under Optional is read by no one, so it is refused.

Expected:
    ERROR unsupported
"""

from typing import Annotated, Literal, Optional
from temporal_typing import Where
free = 2
def take(who: Optional[Annotated[Literal["a","b"], Where(lambda v: v == "a")]]):
    global free
    if who == "b" and free > 0:
        free -= 1
