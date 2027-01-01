"""A write before an early return stays: poke is a step, and look sees it.

Expected:
    FAIL assertion
"""

seen = False
done = True


def poke():
    global seen
    seen = True
    if done:
        return


def look():
    assert not seen
