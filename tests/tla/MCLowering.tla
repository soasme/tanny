------------------------------ MODULE MCLowering ------------------------------
(* Every body of Lowering's shapes, from every x: lowered as tanny does, it
   ends as Python ends it. *)
EXTENDS Lowering

VARIABLES body, x

Init == body \in Bodies /\ x \in 0..2
Next == UNCHANGED <<body, x>>

Agrees == Agree(body, x)
================================================================================
