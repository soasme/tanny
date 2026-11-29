------------------------------- MODULE Lowering -------------------------------
(* How tanny lowers a body (crates/tanny-translate/src/body.rs), against what
   Python means by it: a machine running one statement at a time.

   A body works on x, in 0..2, and ends as "go" (it ran to its end), "ret",
   "raise", "assert", or "loop": a while loop that has not stopped.
     inc              x := (x + 1) % 3
     ret, raise       return, raise
     assert           assert x != 0
     brk, cnt         break, continue, in a loop
     if(c, t, e)      c is "zero" (x == 0) or "nonzero"
     while(c, b)      c is "nonzero" or "true"
     for(b)           for _ in range(2)
   tests/tla/check.py plants bugs in the lowering, each of which the check
   must find. *)
EXTENDS Integers, Sequences

Test(c, x) == CASE c = "zero" -> x = 0 [] c = "nonzero" -> x # 0 [] c = "true" -> TRUE

-------------------------------------------------------------------------------
(* The lowering: a statement maps a record [o, x] to the record it ends in,
   and a block threads the record through its statements. *)

\* x has 3 values: a while loop whose test holds 4 times has met one twice,
\* and runs for ever; Py.tla's Turns is the same bound, for any state
Turns == 4

\* stmt() says whether a statement may stop the body: all but an assignment
MayStop(s) == s.k # "inc"

RECURSIVE Block(_, _, _, _), Stmt(_, _), While(_, _, _), For(_, _, _)

\* block(): after a statement that may stop, each next one runs only on "go"
Block(b, i, r, guarded) ==
  IF i > Len(b) THEN r
  ELSE LET e == IF guarded THEN (IF r.o # "go" THEN r ELSE Stmt(b[i], r)) ELSE Stmt(b[i], r)
       IN Block(b, i + 1, e, guarded \/ MayStop(b[i]))

Run(b, r) == Block(b, 1, r, FALSE)

\* a loop's turn ended: "brk" leaves it, "go" and "cnt" turn again
Turned(r, again(_)) ==
  IF r.o = "brk" THEN [r EXCEPT !.o = "go"]
  ELSE IF r.o \in {"go", "cnt"} THEN again([r EXCEPT !.o = "go"])
  ELSE r

While(s, w, n) ==
  IF w.o # "go" \/ ~Test(s.c, w.x) THEN w
  ELSE IF n = Turns THEN [w EXCEPT !.o = "loop"]
  ELSE Turned(Run(s.b, w), LAMBDA r : While(s, r, n + 1))

For(s, w, i) ==
  IF w.o # "go" \/ i > 2 THEN w
  ELSE Turned(Run(s.b, w), LAMBDA r : For(s, r, i + 1))

Stmt(s, r) ==
  CASE s.k = "inc" -> [r EXCEPT !.x = (@ + 1) % 3]
    [] s.k \in {"ret", "raise", "brk", "cnt"} -> [r EXCEPT !.o = s.k]
    [] s.k = "assert" -> IF r.x # 0 THEN r ELSE [r EXCEPT !.o = "assert"]
    [] s.k = "if" -> IF Test(s.c, r.x) THEN Run(s.t, r) ELSE Run(s.e, r)
    [] s.k = "while" -> While(s, r, 0)
    [] s.k = "for" -> For(s, r, 1)

Lowered(p, x) == Run(p, [o |-> "go", x |-> x])

-------------------------------------------------------------------------------
(* Python: a stack of frames, the innermost first, each the statements left
   of a block and, for a loop's, <<the loop>> (else <<>>) and the turns a for
   has left. A loop's frame with no statements left takes its next turn, or
   ends. *)

Frame(code, loop, left) == [code |-> code, loop |-> loop, left |-> left]

RECURSIVE Unwind(_), Rewind(_)
\* break: leave the frames up to the innermost loop's, and it
Unwind(fs) == IF Head(fs).loop # <<>> THEN Tail(fs) ELSE Unwind(Tail(fs))
\* continue: leave the frames above the innermost loop's, at its next turn
Rewind(fs) == IF Head(fs).loop # <<>> THEN <<[Head(fs) EXCEPT !.code = <<>>]>> \o Tail(fs) ELSE Rewind(Tail(fs))

\* enough steps for every body here that stops: the longest takes more than
\* 30 (Fuel == 30 fails the check) and at most 40
Fuel == 60

RECURSIVE Machine(_, _, _)
Machine(fs, x, fuel) ==
  IF fuel = 0 THEN [o |-> "loop", x |-> x]
  ELSE IF fs = <<>> THEN [o |-> "go", x |-> x]
  ELSE LET f == Head(fs)
           below == Tail(fs)
       IN IF f.code = <<>> THEN
            IF f.loop = <<>> THEN Machine(below, x, fuel - 1)
            ELSE IF f.loop[1].k = "while" THEN
              IF Test(f.loop[1].c, x) THEN Machine(<<[f EXCEPT !.code = f.loop[1].b]>> \o below, x, fuel - 1)
              ELSE Machine(below, x, fuel - 1)
            ELSE IF f.left > 0 THEN Machine(<<[f EXCEPT !.code = f.loop[1].b, !.left = @ - 1]>> \o below, x, fuel - 1)
            ELSE Machine(below, x, fuel - 1)
          ELSE
            LET s == Head(f.code)
                rest == <<[f EXCEPT !.code = Tail(f.code)]>> \o below
            IN CASE s.k = "inc" -> Machine(rest, (x + 1) % 3, fuel - 1)
                 [] s.k \in {"ret", "raise"} -> [o |-> s.k, x |-> x]
                 [] s.k = "assert" -> IF x # 0 THEN Machine(rest, x, fuel - 1) ELSE [o |-> "assert", x |-> x]
                 [] s.k = "brk" -> Machine(Unwind(rest), x, fuel - 1)
                 [] s.k = "cnt" -> Machine(Rewind(rest), x, fuel - 1)
                 [] s.k = "if" -> Machine(<<Frame(IF Test(s.c, x) THEN s.t ELSE s.e, <<>>, 0)>> \o rest, x, fuel - 1)
                 [] s.k = "while" -> Machine(<<Frame(<<>>, <<s>>, 0)>> \o rest, x, fuel - 1)
                 [] s.k = "for" -> Machine(<<Frame(<<>>, <<s>>, 2)>> \o rest, x, fuel - 1)

Python(p, x) == Machine(<<Frame(p, <<>>, 0)>>, x, Fuel)

\* the same end; a loop that does not stop fails, whatever x it holds
Agree(p, x) ==
  LET a == Lowered(p, x)
      b == Python(p, x)
  IN a.o = b.o /\ (a.o = "loop" \/ a.x = b.x)

-------------------------------------------------------------------------------
(* The bodies checked: every one of these shapes. *)

Atoms(inLoop) == {[k |-> "inc"], [k |-> "ret"], [k |-> "raise"], [k |-> "assert"]}
                 \cup (IF inLoop THEN {[k |-> "brk"], [k |-> "cnt"]} ELSE {})
Ifs(inLoop) == {[k |-> "if", c |-> c, t |-> <<a>>, e |-> e] :
                  c \in {"zero", "nonzero"}, a \in Atoms(inLoop), e \in {<<>>, <<[k |-> "inc"]>>}}
Simple(inLoop) == Atoms(inLoop) \cup Ifs(inLoop)
UpTo2(S) == {<<>>} \cup {<<a>> : a \in S} \cup {<<a, b>> : a, b \in S}
Loops(B) == {[k |-> "while", c |-> c, b |-> b] : c \in {"nonzero", "true"}, b \in B}
            \cup {[k |-> "for", b |-> b] : b \in B}

Inner == Loops({<<a>> : a \in Simple(TRUE)})
Statements == Simple(FALSE)
              \cup Loops(UpTo2(Simple(TRUE)))
              \cup Loops({<<l>> : l \in Inner} \cup {<<l, a>> : l \in Inner, a \in Atoms(TRUE)})
Bodies == {<<s>> : s \in Statements} \cup {<<s, a>> : s \in Statements, a \in Atoms(FALSE)}
================================================================================
