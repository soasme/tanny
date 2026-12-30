---------------------------------- MODULE Py ----------------------------------
(* Python's meaning of the operators whose TLA+ meaning differs: what tanny's
   translation of Python calls. A failure Python raises is an Assert whose
   message starts "tanny|runtime|". *)
EXTENDS Integers, Sequences, FiniteSets, TLC

\* Python's None, and the value of a local not yet assigned
CONSTANTS None, Undef

PyFail(msg) == Assert(FALSE, "tanny|runtime|" \o msg)

\* Python evaluates every argument of a call; a TLA+ operator only those it
\* reads. Strict(x, e) is e, once x is evaluated, failing as Python would.
\* An argument is passed by name, evaluated where it is read: each is bound
\* once, with LET, where it is read twice.
Strict(x, e) == LET y == x IN IF y = y THEN e ELSE e

\* an integer that may be None: Python fails on None where it computes
PyNotNone(v) == LET x == v IN IF x = None THEN PyFail("an operation on None") ELSE x

PyLocal(v) == LET x == v IN IF x = Undef THEN PyFail("a local variable is read before it is assigned") ELSE x

\* x ** n, for n >= 0: TLA+ leaves 0^0 undefined, Python makes it 1
PyPow(a, n) == LET x == a IN IF n = 0 THEN Strict(x, 1) ELSE x ^ n

\* a, b = t: as many values as names, or Python's ValueError
PyUnpack(t, n) == IF Len(t) = n THEN t ELSE PyFail("cannot unpack " \o ToString(Len(t)) \o " values into " \o ToString(n) \o " names")

\* The turns of a while loop tanny follows: one that has not stopped by then
\* is reported, never followed without end (checker.md §4.3).
Turns == 1000
PyLoop(line) == PyFail("the while loop at line " \o ToString(line) \o " has not stopped in " \o ToString(Turns) \o " turns")

PyMin2(a, b) == IF b < a THEN b ELSE a
PyMax2(a, b) == IF b > a THEN b ELSE a
PyAbs(a) == IF a < 0 THEN -a ELSE a

\* // floors and % takes the divisor's sign
PyDiv(a, b) == IF b = 0 THEN PyFail("integer division or modulo by zero")
               ELSE IF b > 0 THEN a \div b ELSE (-a) \div (-b)
PyMod(a, b) == a - b * PyDiv(a, b)

\* sequences, indexed from 0, negative from the end
PyNorm(i, n) == IF i < 0 THEN i + n ELSE i
PyIx(s, i) == LET j == PyNorm(i, Len(s)) IN
              IF 0 <= j /\ j < Len(s) THEN s[j + 1] ELSE PyFail("index out of range")
PySetIx(s, i, v) == LET j == PyNorm(i, Len(s)) IN
                    IF 0 <= j /\ j < Len(s) THEN [s EXCEPT ![j + 1] = v] ELSE PyFail("assignment index out of range")
PyClamp(i, n) == IF i < 0 THEN PyMax2(i + n, 0) ELSE PyMin2(i, n)
PySlice(s, lo, hi) == LET a == PyClamp(lo, Len(s))
                          b == PyClamp(hi, Len(s)) IN
                      IF a >= b THEN <<>> ELSE SubSeq(s, a + 1, b)
PyIn(x, s) == Strict(x, \E k \in 1..Len(s) : s[k] = x)
PyCount(s, x) == Strict(x, Cardinality({k \in 1..Len(s) : s[k] = x}))
PyIndex(s, x) == IF PyIn(x, s) THEN (CHOOSE k \in 1..Len(s) : s[k] = x /\ \A j \in 1..k - 1 : s[j] /= x) - 1
                 ELSE PyFail("value is not in the sequence")
PyRange(a, b) == [k \in 1..PyMax2(b - a, 0) |-> a + k - 1]
PyRange3(a, b, c) == IF c = 0 THEN PyFail("range() arg 3 must not be zero")
                     ELSE LET n == IF c > 0 THEN PyMax2(PyDiv(b - a + c - 1, c), 0)
                                          ELSE PyMax2(PyDiv(a - b - c - 1, -c), 0)
                          IN [k \in 1..n |-> a + (k - 1) * c]
PyTimes(s, n) == Strict(n, IF Len(s) = 0 \/ n <= 0 THEN <<>>
                           ELSE [k \in 1..Len(s) * n |-> s[((k - 1) % Len(s)) + 1]])
PyPop(s) == IF Len(s) = 0 THEN PyFail("pop from empty list") ELSE SubSeq(s, 1, Len(s) - 1)
PyLast(s) == IF Len(s) = 0 THEN PyFail("pop from empty list") ELSE s[Len(s)]
PySeqRemove(s, x) == IF PyIn(x, s) THEN LET k == CHOOSE k \in 1..Len(s) : s[k] = x /\ \A j \in 1..k - 1 : s[j] /= x
                                        IN SubSeq(s, 1, k - 1) \o SubSeq(s, k + 1, Len(s))
                     ELSE PyFail("list.remove(x): x not in list")
PyReversed(s) == [k \in 1..Len(s) |-> s[Len(s) - k + 1]]
PyEnumerate(s) == [k \in 1..Len(s) |-> <<k - 1, s[k]>>]
PyZip(a, b) == [k \in 1..PyMin2(Len(a), Len(b)) |-> <<a[k], b[k]>>]
RECURSIVE PyConcat(_)
PyConcat(ss) == IF ss = <<>> THEN <<>> ELSE Head(ss) \o PyConcat(Tail(ss))
PyElems(s) == {s[k] : k \in 1..Len(s)}
RECURSIVE PySum(_)
PySum(s) == IF s = <<>> THEN 0 ELSE Head(s) + PySum(Tail(s))
RECURSIVE PySumSet(_)
PySumSet(S) == IF S = {} THEN 0 ELSE LET x == CHOOSE x \in S : TRUE IN x + PySumSet(S \ {x})
PyMinSet(S) == IF S = {} THEN PyFail("min() arg is an empty sequence") ELSE CHOOSE x \in S : \A y \in S : x <= y
PyMaxSet(S) == IF S = {} THEN PyFail("max() arg is an empty sequence") ELSE CHOOSE x \in S : \A y \in S : x >= y
\* a set as the sequence sorted() gives
PySorted(S) == [k \in 1..Cardinality(S) |-> CHOOSE x \in S : Cardinality({y \in S : y < x}) = k - 1]
PySortSeq(s) == SortSeq(s, LAMBDA a, b : a < b)

\* dicts: functions
PyKey(d, k) == IF k \in DOMAIN d THEN d[k] ELSE PyFail("KeyError")
PyGet(d, k, default) == Strict(default, IF k \in DOMAIN d THEN d[k] ELSE default)
PyPut(d, k, v) == (k :> v) @@ d
PyDel(d, k) == IF k \in DOMAIN d THEN [x \in DOMAIN d \ {k} |-> d[x]] ELSE PyFail("KeyError")
PyValues(d) == {d[k] : k \in DOMAIN d}
\* a dict's values, each as often as it is one: in an order of no meaning
RECURSIVE PyListed(_)
PyListed(S) == IF S = {} THEN <<>> ELSE LET x == CHOOSE x \in S : TRUE IN <<x>> \o PyListed(S \ {x})
PyBag(d) == LET ks == PyListed(DOMAIN d) IN [i \in 1..Len(ks) |-> d[ks[i]]]
PyItems(d) == {<<k, d[k]>> : k \in DOMAIN d}
PyEmpty == [x \in {} |-> 0]
PyDiscard(S, x) == S \ {x}
PyRemove(S, x) == IF x \in S THEN S \ {x} ELSE PyFail("KeyError")
================================================================================
