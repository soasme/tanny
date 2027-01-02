----------------------------- MODULE ReactQueue -----------------------------
(***************************************************************************)
(* The queue of state updates of one instance, with priorities.            *)
(*                                                                         *)
(* A render processes the updates of the lanes it renders, in the order    *)
(* they were made. Once it skips one, that update and every later one stay *)
(* queued, on top of the state before the skipped one, and are applied     *)
(* again by the later render. So the final state is the one every update   *)
(* gives in order, whatever was rendered first.                            *)
(***************************************************************************)
EXTENDS Integers, Sequences

CONSTANT Apply(_, _, _)

\* "$force" only makes the component render: an external store changed.
\* "$optimistic" is kept by the render, not the state.
ApplyUpdate(state, u) ==
    IF u.fn \in {"$force", "$optimistic"} THEN state
    ELSE [state EXCEPT ![u.hook] =
              IF u.fn = "set" THEN u.arg ELSE Apply(u.fn, @, u.arg)]

(* A queued update is an update with a lane: "sync", "default",           *)
(* "transition", or "done" for one that an earlier render applied.        *)
RECURSIVE Fold(_, _, _)
Fold(acc, q, lanes) ==
    IF q = <<>> THEN acc
    ELSE LET u == Head(q)
             in == u.lane \in lanes \cup {"done"}
             skip == ~in
             keep == skip \/ acc.queue # <<>>
         IN Fold([state |-> IF in THEN ApplyUpdate(acc.state, u) ELSE acc.state,
                  base |-> IF skip /\ acc.queue = <<>> THEN acc.state ELSE acc.base,
                  queue |-> IF ~keep THEN acc.queue
                            ELSE Append(acc.queue,
                                        IF in THEN [u EXCEPT !.lane = "done"] ELSE u),
                  processed |-> acc.processed \/ u.lane \in lanes],
                 Tail(q), lanes)

\* The state a render of `lanes` shows, and what stays queued for later.
Process(base, q, lanes) ==
    LET acc == Fold([state |-> base, base |-> base, queue |-> <<>>,
                     processed |-> FALSE], q, lanes)
    IN [acc EXCEPT !.base = IF acc.queue = <<>> THEN acc.state ELSE @]
=============================================================================
