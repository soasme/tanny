---------------------------------- MODULE Ir ----------------------------------
(* The operators of the Temporal IR (temporal-typing docs/ir.md §6) whose
   TLA+ meaning differs from TLA+'s own. A failure is an Assert whose message
   starts "tanny|runtime|". *)
EXTENDS Integers, Sequences, FiniteSets, TLC

\* none, and the value of a local not yet assigned
CONSTANTS None, Undef

IrFail(msg) == Assert(FALSE, "tanny|runtime|" \o msg)

\* every operator evaluates every argument; a TLA+ operator only those it
\* reads. Strict(x, e) is e, once x is evaluated.
Strict(x, e) == LET y == x IN IF y = y THEN e ELSE e

IrLocal(v) == LET x == v IN IF x = Undef THEN IrFail("a local is read before it is assigned") ELSE x

IrIn(v, lo, hi) == LET x == v IN IF lo <= x /\ x <= hi THEN x ELSE IrFail("integer overflow")
IrWrap(v, lo, hi) == lo + ((v - lo) % (hi - lo + 1))
\* An integer past what TLC holds: evaluated, it is the overflow tanny reports as unsupported.
IrPast == 2147483647 + 1

IrPow(a, n) == LET x == a IN
               IF n < 0 THEN IrFail("a negative exponent") ELSE IF n = 0 THEN Strict(x, 1) ELSE x ^ n
IrAbs(a) == IF a < 0 THEN -a ELSE a
IrMin(a, b) == IF b < a THEN b ELSE a
IrMax(a, b) == IF b > a THEN b ELSE a

IrDivFloor(a, b) == IF b = 0 THEN IrFail("division by zero")
                    ELSE IF b > 0 THEN a \div b ELSE (-a) \div (-b)
IrModFloor(a, b) == a - b * IrDivFloor(a, b)
IrDivTrunc(a, b) == IF b = 0 THEN IrFail("division by zero")
                    ELSE LET q == IrAbs(a) \div IrAbs(b) IN IF (a < 0) = (b < 0) THEN q ELSE -q
IrRemTrunc(a, b) == a - b * IrDivTrunc(a, b)

\* sequences, indexed from 0
IrAt(s, i) == IF 0 <= i /\ i < Len(s) THEN s[i + 1] ELSE IrFail("index out of range")
IrNorm(i, n) == IF i < 0 THEN i + n ELSE i
IrAtPy(s, i) == IrAt(s, IrNorm(i, Len(s)))
IrSet(s, i, v) == IF 0 <= i /\ i < Len(s) THEN [s EXCEPT ![i + 1] = v] ELSE IrFail("index out of range")
IrSetPy(s, i, v) == IrSet(s, IrNorm(i, Len(s)), v)
IrSlice(s, lo, hi) == IF 0 <= lo /\ lo <= hi /\ hi <= Len(s)
                      THEN IF lo = hi THEN <<>> ELSE SubSeq(s, lo + 1, hi)
                      ELSE IrFail("slice out of range")
IrClamp(i, n) == IF i < 0 THEN IrMax(i + n, 0) ELSE IrMin(i, n)
IrSlicePy(s, lo, hi) == LET a == IF lo = None THEN 0 ELSE IrClamp(lo, Len(s))
                            b == IF hi = None THEN Len(s) ELSE IrClamp(hi, Len(s)) IN
                        IF a >= b THEN <<>> ELSE SubSeq(s, a + 1, b)
IrFirst(s) == IF Len(s) = 0 THEN IrFail("an empty sequence has no first element") ELSE s[1]
IrLast(s) == IF Len(s) = 0 THEN IrFail("an empty sequence has no last element") ELSE s[Len(s)]
IrDropLast(s) == IF Len(s) = 0 THEN IrFail("pop from an empty sequence") ELSE SubSeq(s, 1, Len(s) - 1)
IrDropFirst(s) == IF Len(s) = 0 THEN IrFail("shift from an empty sequence") ELSE Tail(s)
IrContains(s, v) == Strict(v, \E k \in 1..Len(s) : s[k] = v)
IrCount(s, v) == Strict(v, Cardinality({k \in 1..Len(s) : s[k] = v}))
IrIndexOf(s, v) == IF IrContains(s, v)
                   THEN (CHOOSE k \in 1..Len(s) : s[k] = v /\ \A j \in 1..k - 1 : s[j] # v) - 1
                   ELSE -1
IrReverse(s) == [k \in 1..Len(s) |-> s[Len(s) - k + 1]]
IrSort(s) == SortSeq(s, LAMBDA a, b : a < b)
IrRange(a, b) == [k \in 1..IrMax(b - a, 0) |-> a + k - 1]
IrRepeat(s, n) == Strict(n, IF Len(s) = 0 \/ n <= 0 THEN <<>>
                            ELSE [k \in 1..Len(s) * n |-> s[((k - 1) % Len(s)) + 1]])
IrZip(a, b) == [k \in 1..IrMin(Len(a), Len(b)) |-> <<a[k], b[k]>>]
IrEnumerate(s) == [k \in 1..Len(s) |-> <<k - 1, s[k]>>]
IrElems(s) == {s[k] : k \in 1..Len(s)}
RECURSIVE IrConcatAll(_)
IrConcatAll(ss) == IF ss = <<>> THEN <<>> ELSE Head(ss) \o IrConcatAll(Tail(ss))
RECURSIVE IrSum(_)
IrSum(s) == IF s = <<>> THEN 0 ELSE Head(s) + IrSum(Tail(s))
IrSeqMin(s) == IF Len(s) = 0 THEN IrFail("min of an empty sequence") ELSE CHOOSE x \in IrElems(s) : \A y \in IrElems(s) : x <= y
IrSeqMax(s) == IF Len(s) = 0 THEN IrFail("max of an empty sequence") ELSE CHOOSE x \in IrElems(s) : \A y \in IrElems(s) : x >= y
\* SANY takes no operator parameter under RECURSIVE: the recursion is inside
IrFold(s, acc, F(_, _)) ==
    LET RECURSIVE Go(_, _)
        Go(t, a) == IF t = <<>> THEN a ELSE Go(Tail(t), F(a, Head(t)))
    IN Go(s, acc)

\* sets
RECURSIVE IrSetSum(_)
IrSetSum(S) == IF S = {} THEN 0 ELSE LET x == CHOOSE x \in S : TRUE IN x + IrSetSum(S \ {x})
IrSetMin(S) == IF S = {} THEN IrFail("min of an empty set") ELSE CHOOSE x \in S : \A y \in S : x <= y
IrSetMax(S) == IF S = {} THEN IrFail("max of an empty set") ELSE CHOOSE x \in S : \A y \in S : x >= y
IrSorted(S) == [k \in 1..Cardinality(S) |-> CHOOSE x \in S : Cardinality({y \in S : y < x}) = k - 1]
IrRemove(S, v) == IF v \in S THEN S \ {v} ELSE IrFail("the value is not in the set")

\* maps: functions
IrEmpty == [x \in {} |-> 0]
IrGet(m, k) == IF k \in DOMAIN m THEN m[k] ELSE IrFail("the key is not in the map")
IrGetOr(m, k, d) == Strict(d, IF k \in DOMAIN m THEN m[k] ELSE d)
IrPut(m, k, v) == (k :> v) @@ m
IrDel(m, k) == IF k \in DOMAIN m THEN [x \in DOMAIN m \ {k} |-> m[x]] ELSE IrFail("the key is not in the map")
IrRemoveKey(m, k) == [x \in DOMAIN m \ {k} |-> m[x]]
IrItems(m) == {<<k, m[k]>> : k \in DOMAIN m}
RECURSIVE IrListed(_)
IrListed(S) == IF S = {} THEN <<>> ELSE LET x == CHOOSE x \in S : TRUE IN <<x>> \o IrListed(S \ {x})
IrValues(m) == LET ks == IrListed(DOMAIN m) IN [i \in 1..Len(ks) |-> m[ks[i]]]

\* variants: their tag and fields
IrField(v, tag, i) == IF v.tag = tag THEN v.of[i] ELSE IrFail("the value is not " \o tag)

\* a loop that has not stopped by then is reported, never followed without end
Turns == 1000
IrLoop(line) == IrFail("the loop at line " \o ToString(line) \o " has not stopped in " \o ToString(Turns) \o " turns")
================================================================================
