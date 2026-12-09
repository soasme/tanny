----------------------------- MODULE MCByContract -----------------------------
(* Every call: each precondition, domain and postcondition over Values. *)
EXTENDS ByContract

VARIABLES pre, domain, allowed

Init == pre \in BOOLEAN /\ domain \in SUBSET Values /\ allowed \in SUBSET Values
Next == UNCHANGED <<pre, domain, allowed>>

Agrees == Agree(pre, domain, allowed)
================================================================================
