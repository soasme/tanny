------------------------------ MODULE ByContract ------------------------------
(* How tanny takes a call by its contract (crates/tanny-translate/src/lib.rs,
   T::by_contract), against what semantics.md §9 means by it.

   A call has a precondition, true or false of its arguments, and a
   postcondition, the set of results it allows; the model gives the return
   type's domain. tanny quantifies the step over a choice c and gives the
   call one value of it: c where the postcondition allows c, else one it
   allows. The values the call gives over every choice must be those of the
   domain the postcondition allows; a failure stands for tanny's Assert.
   tests/tla/check.py plants bugs, each of which the check must find. *)
EXTENDS Integers

Values == 0..2

\* what the step quantifies the choice over: one value at least, so that
\* a call whose domain allows nothing still fails
Choices(D) == IF D = {} THEN {"none"} ELSE D

\* the value of the call, with c chosen
Call(pre, D, R, c) ==
  IF ~pre THEN "precondition"
  ELSE IF ~\E x \in D : x \in R THEN "contract"
  ELSE IF c \in R THEN c ELSE CHOOSE x \in D : x \in R

Lowered(pre, D, R) == {Call(pre, D, R, c) : c \in Choices(D)}

Python(pre, D, R) ==
  IF ~pre THEN {"precondition"}
  ELSE IF D \cap R = {} THEN {"contract"}
  ELSE D \cap R

Agree(pre, D, R) == Lowered(pre, D, R) = Python(pre, D, R)
================================================================================
