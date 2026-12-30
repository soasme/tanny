"""match/case over bool | None distinguishes None, True, and False.

Expected:
    PASS
"""

opt: bool | None = None


def cycle():
    global opt
    match opt:
        case None:
            opt = True
        case True:
            opt = False
        case False:
            opt = None
    assert opt is None or opt in (True, False)
