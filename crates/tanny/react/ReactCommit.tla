---------------------------- MODULE ReactCommit -----------------------------
(***************************************************************************)
(* Internal to React: the commit phase. Which effects run, in what order,  *)
(* and what running them does.                                             *)
(***************************************************************************)
EXTENDS ReactElements, TLC

CONSTANTS ReactMajor, Trace, InitState(_, _), Do(_, _, _, _), Apply(_, _, _)

Queue == INSTANCE ReactQueue

EmptyFn == [x \in {} |-> 0]
Put(f, k, v) == (k :> v) @@ f

RECURSIVE FoldSeq(_, _, _)
FoldSeq(Op(_, _), acc, s) ==
    IF s = <<>> THEN acc
    ELSE LET next == Op(acc, Head(s))
         \* next = next makes TLC work each step out now: a chain of pending
         \* ones overflows its stack over a long run of effects.
         IN IF next = next THEN FoldSeq(Op, next, Tail(s)) ELSE next

RECURSIVE Concat(_)
Concat(ss) == IF ss = <<>> THEN <<>> ELSE Head(ss) \o Concat(Tail(ss))

Trail(s, entry) == IF Trace THEN Append(s, entry) ELSE s

RootPath == <<[k |-> NoKey, i |-> 1]>>

----------------------------------------------------------------------------
(* Commit: from the committed tree and the rendered one, the effects to    *)
(* run, as operations. One kind of effect runs all its cleanups, then all  *)
(* its setups.                                                             *)

Survives(old, new, p) == p \in DOMAIN new /\ new[p].gen = old[p].gen

IsRef(fx) == fx.tag \in {"ref", "ref+cleanup"}

IsClass(type, props) == "$class" \in DOMAIN InitState(type, props)

Op(run, path, node, fx, ctx, deps) ==
    [run |-> run, kind |-> fx.kind, id |-> fx.id, deps |-> deps, ctx |-> ctx,
     tag |-> fx.tag, path |-> path,
     \* A ref callback is the code of the component that rendered the element.
     type |-> IF IsRef(fx) THEN node.el.props.owner ELSE node.type,
     key |-> IF IsRef(fx) THEN node.el.props.key ELSE node.key]

FxOps(path, node, kind, run, Keep(_), Ctx(_), Deps(_)) ==
    LET mine == SelectSeq(node.fx, LAMBDA f : f.kind = kind /\ Keep(f))
    IN [n \in 1..Len(mine) |-> Op(run, path, node, mine[n], Ctx(mine[n]), Deps(mine[n]))]

\* The cleanups of a subtree that goes away (gone), or that is hidden: parent
\* first. Insertion effects stay while hidden, and go with the layout effects:
\* in React 19 each component's before its layout effects, in React 18 in hook
\* order and, in what Suspense was hiding, not at all.
RECURSIVE Subtree(_, _, _, _)
Subtree(old, path, kind, gone) ==
    LET node == old[path]
        \* Under a hidden Activity only insertion effects are set up.
        on(f) == IF f.kind = "insertion"
                 THEN /\ gone /\ kind = "layout"
                      /\ ~(ReactMajor = 18 /\ node.hidden)
                 ELSE f.kind = kind /\ ~node.off /\ ~(node.hidden /\ kind = "layout")
        live == SelectSeq(node.fx, on)
        mine == IF ReactMajor = 18 THEN live
                ELSE SelectSeq(live, LAMBDA f : f.kind = "insertion")
                     \o SelectSeq(live, LAMBDA f : f.kind # "insertion")
    IN [n \in 1..Len(mine) |->
            Op("cleanup", path, node, mine[n], mine[n].ctx, mine[n].deps)]
       \o Concat([n \in 1..Len(node.kids) |-> Subtree(old, node.kids[n], kind, gone)])

Drop(old, path, kind) == Subtree(old, path, kind, TRUE)

RECURSIVE Cleanups(_, _, _, _)
Cleanups(old, new, path, kind) ==
    LET node == new[path]
        known == path \in DOMAIN old /\ old[path].gen = node.gen
        removed == IF ~known THEN <<>>
                   ELSE SelectSeq(old[path].kids, LAMBDA c : ~Survives(old, new, c))
        \* A boundary removes its fallback before what goes from its content.
        fallback(c) == \E m \in DOMAIN old[path].fallback : old[path].fallback[m] = c
        gone == IF node.type # "$suspense" THEN removed
                ELSE SelectSeq(removed, fallback)
                     \o SelectSeq(removed, LAMBDA c : ~fallback(c))
        deleted == Concat([n \in 1..Len(gone) |-> Drop(old, gone[n], kind)])
        \* Content that Suspense now hides loses its layout effects, parent first,
        \* and content that an Activity hides its passive effects too.
        hides == SelectSeq(node.kids, LAMBDA c :
                    /\ c \in DOMAIN old /\ old[c].gen = new[c].gen
                    /\ \/ /\ kind = "layout" /\ ~node.hidden /\ new[c].hidden
                          /\ ~old[c].hidden
                       \/ new[c].off /\ ~old[c].off /\ ~node.off)
        hidden == Concat([n \in 1..Len(hides) |->
                              Subtree(old, hides[n], kind, FALSE)])
        below == Concat([n \in 1..Len(node.kids) |->
                            Cleanups(old, new, node.kids[n], kind)])
        \* Each component's insertion effects, cleanups then setups, come
        \* just before its layout cleanups.
        inserted == IF kind # "layout" THEN <<>>
                    ELSE FxOps(path, node, "insertion", "cleanup",
                               LAMBDA f : known /\ f.go,
                               LAMBDA f : f.old, LAMBDA f : f.oldDeps)
                         \o FxOps(path, node, "insertion", "setup", LAMBDA f : f.go,
                                  LAMBDA f : f.ctx, LAMBDA f : f.deps)
        \* A reattached layout effect was cleaned up when it was hidden.
        mine == IF node.hidden THEN <<>>
                ELSE FxOps(path, node, kind, "cleanup",
                           \* componentWillUnmount does not run for an update.
                           LAMBDA f : /\ known /\ f.go /\ f.tag \notin {"class", "catch"}
                                      /\ ~node.back
                                      /\ ~(node.reattach /\ kind = "layout"),
                           LAMBDA f : f.old, LAMBDA f : f.oldDeps)
    IN deleted \o hidden \o below \o inserted \o mine

\* The effect events that take the closure of this render, before anything
\* else in the commit.
RECURSIVE Events(_, _)
Events(new, path) ==
    LET node == new[path]
    IN FxOps(path, node, "event", "setup", LAMBDA f : f.go,
             LAMBDA f : f.ctx, LAMBDA f : f.deps)
       \o Concat([n \in 1..Len(node.kids) |-> Events(new, node.kids[n])])

RECURSIVE Setups(_, _, _)
Setups(new, path, kind) ==
    LET node == new[path]
        below == Concat([n \in 1..Len(node.kids) |-> Setups(new, node.kids[n], kind)])
        all == node.back \/ (node.reattach /\ kind = "layout")
        mine == IF node.hidden THEN <<>>
                ELSE FxOps(path, node, kind, "setup", LAMBDA f : all \/ f.go,
                           LAMBDA f : f.ctx,
                           \* A class shown again mounts: it does not update.
                           LAMBDA f : IF f.tag = "class" /\ all THEN <<>> ELSE f.deps)
    IN below \o mine

(* StrictMode mounts, unmounts and mounts again the effects of every new   *)
(* instance, and in React 19 also of one that Suspense shows again.        *)
(* React 18 unmounts them children first, React 19 parent first. React 19 *)
(* also leaves alone the fallback of a boundary whose parent was there     *)
(* already (held), even when the boundary itself is new.                   *)
(* React 18 replays everything new at once, React 19 one new subtree, or   *)
(* one boundary's shown content, after the other. What an Activity shows   *)
(* again is replayed as one.                                               *)
RECURSIVE Replayed(_, _, _, _, _)
Replayed(old, new, path, parentFirst, held) ==
    LET node == new[path]
        known == path \in DOMAIN old /\ old[path].gen = node.gen
        replay == /\ ~node.hidden
                  /\ ~known \/ (ReactMajor >= 19 /\ old[path].hidden)
        skipped(c) == /\ ReactMajor >= 19 /\ held
                      /\ \E m \in DOMAIN node.fallback : node.fallback[m] = c
        below == Concat([n \in 1..Len(node.kids) |->
                            IF skipped(node.kids[n]) THEN <<>>
                            ELSE Replayed(old, new, node.kids[n], parentFirst, known)])
        mine == IF replay THEN <<path>> ELSE <<>>
    IN IF parentFirst THEN mine \o below ELSE below \o mine

BelowPath(path, p) == Len(p) > Len(path) /\ SubSeq(p, 1, Len(path)) = path

\* What React 19 replays one at a time, each as the paths it starts from.
\* A boundary's content, and its fallback, each come as one.
RECURSIVE Groups(_, _, _)
Groups(old, new, path) ==
    IF path \notin DOMAIN old \/ old[path].gen # new[path].gen THEN << <<path>> >>
    ELSE LET node == new[path]
             placed(c) == c \notin DOMAIN old \/ old[c].gen # new[c].gen
             again(c) == ~placed(c) /\ old[c].hidden /\ ~new[c].hidden
             below(cs) == Concat([n \in 1..Len(cs) |-> Groups(old, new, cs[n])])
             together(cs) ==
                 LET mine == SelectSeq(cs, LAMBDA c : placed(c) \/ again(c))
                 IN (IF mine = <<>> THEN <<>> ELSE <<mine>>)
                    \o below(SelectSeq(cs, LAMBDA c : ~placed(c) /\ ~again(c)))
             \* React 19 looks for what was shown again, below an Activity or
             \* the content of a boundary that stays as it was, only if
             \* something there is new.
             news == \E c \in DOMAIN new : placed(c) /\ BelowPath(path, c)
         IN IF node.type = "$activity" THEN
                IF old[path].el.props.mode = "hidden" /\ node.el.props.mode = "visible"
                THEN together(node.kids)
                ELSE IF news THEN below(node.kids) ELSE <<>>
            ELSE IF node.type # "$suspense" THEN below(node.kids)
            \* A boundary that was there does not have a new fallback replayed.
            ELSE (IF old[path].showing = "fallback" /\ node.showing = "content"
                  THEN together(node.content)
                  ELSE IF news THEN below(node.content) ELSE <<>>)
                 \o below(SelectSeq(node.fallback, LAMBDA c : ~placed(c)))

StrictOps(old, new) ==
    LET Ops(paths, kind, run) ==
            Concat([n \in 1..Len(paths) |->
                FxOps(paths[n], new[paths[n]], kind, run,
                      \* React 18 does not replay ref callbacks, nor a class
                      \* without componentDidMount. Neither version replays
                      \* componentDidCatch.
                      LAMBDA f :
                          /\ f.tag # "catch"
                          /\ ReactMajor >= 19 \/ ~IsRef(f)
                          /\ ReactMajor >= 19 \/ f.tag # "class"
                             \/ "componentDidMount" \in
                                   InitState(new[paths[n]].type,
                                             new[paths[n]].el.props)["$class"],
                      LAMBDA f : f.ctx,
                      LAMBDA f : IF f.tag = "class" THEN <<>> ELSE f.deps)])
        Replay(roots) ==
            LET Under(parentFirst) ==
                    Concat([n \in 1..Len(roots) |->
                        Replayed(old, new, roots[n], parentFirst, roots[n] # RootPath)])
                down == Under(ReactMajor >= 19)
                up == Under(FALSE)
            IN Ops(down, "layout", "cleanup") \o Ops(down, "passive", "cleanup")
               \o Ops(up, "layout", "setup") \o Ops(up, "passive", "setup")
        groups == IF ReactMajor = 18 THEN << <<RootPath>> >> ELSE Groups(old, new, RootPath)
    IN Concat([n \in 1..Len(groups) |-> Replay(groups[n])])

----------------------------------------------------------------------------
(* Running effects and handlers *)

Alive(t, self) == self.path \in DOMAIN t /\ t[self.path].gen = self.gen

(* React drops an update that changes nothing when the instance has        *)
(* nothing else pending; otherwise it queues it and finds out in render.   *)
Enqueue(t, u, lane) ==
    IF ~Alive(t, u.to) THEN t
    ELSE IF u.fn = "$optimistic"
            /\ Assert(ReactMajor >= 19,
                      "AddOptimistic needs ReactMajor = 19: React 18 has no useOptimistic")
    THEN [t EXCEPT ![u.to.path].q = Append(@,
            [to |-> u.to, hook |-> u.hook, fn |-> u.fn, arg |-> u.arg, trans |-> FALSE,
             lane |-> "sync"])]
    ELSE LET node == t[u.to.path]
             l == IF u.trans THEN "transition" ELSE lane
             queued == [to |-> u.to, hook |-> u.hook, fn |-> u.fn, arg |-> u.arg,
                        trans |-> u.trans, lane |-> l]
             eager == u.eager /\ (node.type = "$form" \/ ~IsClass(node.type, node.el.props)) /\ node.q = <<>> /\ ~node.alt
                      /\ Queue!ApplyUpdate(node.state, queued) = node.state
         IN IF eager THEN t
            ELSE [t EXCEPT ![u.to.path].q = Append(@, queued)]

EnqueueAll(t, updates, lane) ==
    FoldSeq(LAMBDA a, u : Enqueue(a, u, lane), t, updates)

Tasks(ctx, type, started) ==
    [n \in 1..Len(started) |-> [type |-> type, ctx |-> ctx] @@ started[n]]

RefsOf(refs, self) == IF self \in DOMAIN refs THEN refs[self] ELSE EmptyFn

WriteRef(refs, u) == Put(refs, u.to, Put(RefsOf(refs, u.to), u.hook, u.arg))

(* useActionState. What runs and waits is kept with the instance's refs.    *)
(* b is [s, updates, tasks]: the state, and what the dispatches add.        *)
Queued(hook) == hook \o " actions"

Busy(refs, self, hook) ==
    Queued(hook) \in DOMAIN RefsOf(refs, self) /\ RefsOf(refs, self)[Queued(hook)].running

ActionTask(hook, pending, previous, arg) ==
    [name |-> hook, arg |-> <<previous, arg>>, action |-> TRUE, pending |-> pending]

Keep(s, self, hook, entry) ==
    [s EXCEPT !.refs = WriteRef(@, [to |-> self, hook |-> Queued(hook), arg |-> entry])]

StartAction(b, u) ==
    IF ~Assert(ReactMajor >= 19,
               "DispatchAction needs ReactMajor = 19: React 18 has no useActionState")
       \/ ~Alive(b.s.tree, u.to) THEN b
    ELSE LET mine == RefsOf(b.s.refs, u.to)
             there == Queued(u.hook) \in DOMAIN mine
             last == IF there THEN mine[Queued(u.hook)].last
                     ELSE b.s.tree[u.to.path].state[u.hook]
         IN IF Busy(b.s.refs, u.to, u.hook)
            THEN [b EXCEPT !.s = Keep(@, u.to, u.hook,
                    [mine[Queued(u.hook)] EXCEPT !.waiting = Append(@, u.arg[2])]),
                  \* React 19 queues isPending optimistically, which never bails out.
                  !.updates = Append(@, [Set(u.to, u.arg[1], TRUE) EXCEPT !.eager = FALSE])]
            ELSE [s |-> Keep(b.s, u.to, u.hook,
                            [running |-> TRUE, last |-> last, waiting |-> <<>>]),
                  updates |-> Append(b.updates, Set(u.to, u.arg[1], TRUE)),
                  tasks |-> Append(b.tasks,
                                   ActionTask(u.hook, u.arg[1], last, u.arg[2]))]

\* An action of useActionState returned: its Set is the next state.
FinishAction(s, task, result) ==
    LET self == task.ctx.self
        hook == task.name
        mine == SelectSeq(result.updates, LAMBDA u : u.hook = hook /\ u.fn = "set")
        next == IF mine = <<>> THEN task.arg[1] ELSE mine[Len(mine)].arg
        others == SelectSeq(result.updates, LAMBDA u : u.hook # hook \/ u.fn # "set")
        entry == RefsOf(s.refs, self)[Queued(hook)]
    IN IF entry.waiting # <<>>
       THEN [s |-> Keep(s, self, hook,
                        [running |-> TRUE, last |-> next, waiting |-> Tail(entry.waiting)]),
             result |-> [result EXCEPT !.updates = others,
                 !.tasks = Append(@, ActionTask(hook, task.pending, next, Head(entry.waiting)))]]
       ELSE [s |-> Keep(s, self, hook,
                        [running |-> FALSE, last |-> next, waiting |-> <<>>]),
             result |-> [result EXCEPT !.updates = others \o
                 <<Transition(Set(self, hook, next)),
                   Transition(Set(self, task.pending, FALSE))>>]]

(* The instances whose external store now gives another snapshot than the  *)
(* one they rendered get an urgent render.                                 *)
\* The stores of an instance for which that is so.
Moved(node, world) ==
    IF \/ node.type \in {"$suspense", "$host", "$provider", "$text", "$portal", "$form",
                         "$activity"}
       \/ node.off
    THEN {}
    ELSE LET init == InitState(node.type, node.el.props)
             hooks == IF "$hooks" \in DOMAIN init THEN init["$hooks"] ELSE <<>>
         IN {hooks[i].name : i \in
                {j \in DOMAIN hooks :
                    /\ hooks[j].kind = "store"
                    /\ Apply(hooks[j].name, world, node.el.props) # node.state[hooks[j].name]}}

\* What React reads before a transition commits, subscribed or not.
Stale(node, world) == Moved(node, world) # {}

(* A store tells its listeners. With a StoreSubscription the instance is   *)
(* one only between the setup and the cleanup.                             *)
Heard(node, name) ==
    \/ name \in node.subs
    \/ ~\E n \in DOMAIN node.fx : node.fx[n].tag = "subscribe" /\ node.fx[n].id = name

Force(self) ==
    [to |-> self, hook |-> "$store", fn |-> "$force", arg |-> 0, trans |-> FALSE,
     lane |-> "sync"]

\* One is queued already. A whole update is not compared with it: TLC cannot
\* compare the arg of a user's update, which may be of any kind, with 0.
Forced(q) == \E n \in DOMAIN q : q[n].hook = "$store" /\ q[n].lane = "sync"

Notify(t, world) ==
    [p \in DOMAIN t |->
        LET f == Force([path |-> p, gen |-> t[p].gen])
        IN IF (\E name \in Moved(t[p], world) : Heard(t[p], name)) /\ ~Forced(t[p].q)
           THEN [t[p] EXCEPT !.q = Append(@, f)]
           ELSE t[p]]

\* Do, with the instance's refs as they are now.
Call(s, type, action, ctx) ==
    LET \* The methods of a class read this, not the render they come from.
        now == IF Alive(s.tree, ctx.self) /\ IsClass(type, ctx.props)
               THEN [ctx EXCEPT !.props = s.tree[ctx.self.path].el.props,
                                !.state = s.tree[ctx.self.path].state]
               ELSE ctx
    IN Do(type, action, now @@ [refs |-> RefsOf(s.refs, ctx.self)], s.world)

RECURSIVE Absorb(_, _, _, _, _)
RECURSIVE Called(_, _, _, _, _)
RECURSIVE Invoked(_, _, _)
RECURSIVE Emitted(_, _, _)

\* arg is compared last: only tasks of one name need args that TLC can compare.
Cancelled(t, cancel) ==
    \E c \in cancel : /\ c.name = t.name /\ c.action = t.action
                      /\ c.pending = t.pending /\ c.arg = t.arg

\* What a Result does to the state s = [tree, world, tasks, refs, eventListeners, log].
\* A ref outlives its instance: a late task can still read it. Dispatches to
\* useActionState only add refs, updates and tasks.
Absorb(s, result, type, ctx, lane) ==
    IF /\ Flushes(result)
       /\ ~Assert(FALSE, "FlushSync is for a handler or a task. In an effect or a lifecycle method React warns and does not flush; in an Env result, a listener of an event, a form action, useActionState or a method of a handle it is not modelled")
    THEN s ELSE
    LET dispatched == SelectSeq(result.updates, LAMBDA u : u.fn = "$action")
        d == FoldSeq(StartAction, [s |-> s, updates |-> <<>>, tasks |-> <<>>], dispatched)
        calls == SelectSeq(result.updates,
                           LAMBDA u : u.fn \in {"$invoke", "$listen", "$unlisten", "$emit"})
        plain == SelectSeq(result.updates,
                           LAMBDA u : u.fn \notin {"$ref", "$action", "$invoke",
                                                   "$listen", "$unlisten", "$emit"})
        queued == EnqueueAll(s.tree,
                      IF dispatched = <<>> THEN plain ELSE plain \o d.updates, lane)
        next == [s EXCEPT
            !.world = result.world,
            !.tree = IF result.world = s.world THEN queued ELSE Notify(queued, result.world),
            !.refs = FoldSeq(WriteRef, IF dispatched = <<>> THEN @ ELSE d.s.refs,
                             SelectSeq(result.updates, LAMBDA u : u.fn = "$ref")),
            !.tasks = SelectSeq(@, LAMBDA t :
                          ~(t.ctx.self = ctx.self /\ Cancelled(t, result.cancel)))
                      \o Tasks(ctx, type, IF dispatched = <<>> THEN result.tasks
                                           ELSE result.tasks \o d.tasks)]
    IN IF calls = <<>> THEN next
       ELSE FoldSeq(LAMBDA a, u : Called(a, u, type, ctx, lane), next, calls)

\* The updates that call something, or change who is called, in their order.
Called(s, u, type, ctx, lane) ==
    CASE u.fn = "$invoke" -> Invoked(s, u, lane)
      [] u.fn = "$listen" ->
           [s EXCEPT !.eventListeners = Append(@, [name |-> u.name, type |-> type, ctx |-> ctx])]
      \* The one that this closure added, or else the oldest of the instance.
      [] u.fn = "$unlisten" ->
           LET mine == {n \in DOMAIN s.eventListeners :
                           s.eventListeners[n].name = u.name /\ s.eventListeners[n].ctx.self = u.to}
               same == {n \in mine : s.eventListeners[n].ctx = ctx}
               among == IF same # {} THEN same ELSE mine
               first == CHOOSE n \in among : \A m \in among : n <= m
           IN IF mine = {} THEN s
              ELSE [s EXCEPT !.eventListeners =
                        SubSeq(@, 1, first - 1) \o SubSeq(@, first + 1, Len(@))]
      [] u.fn = "$emit" -> Emitted(s, u, lane)

(* Every listener there is when the event is dispatched, unless one before *)
(* it removed it. Updates have the priority of the code that dispatches it; *)
(* an event that a listener of an event of the world dispatches has its    *)
(* own, the default one.                                                   *)
Emitted(s, u, lane) ==
    LET mine == SelectSeq(s.eventListeners, LAMBDA l : l.name = u.name)
        now == IF u.from = "listener" THEN "default" ELSE lane
        Inner(updates) ==
            [n \in DOMAIN updates |->
                IF updates[n].fn = "$emit" /\ u.from # "react"
                THEN [updates[n] EXCEPT !.from = "listener"] ELSE updates[n]]
        \* Cheap comparisons first: states of two components do not compare.
        There(a, l) ==
            \E n \in DOMAIN a.eventListeners :
                LET m == a.eventListeners[n]
                IN m.name = l.name /\ m.type = l.type /\ m.ctx.self = l.ctx.self
                   /\ m.ctx = l.ctx
        Deliver(a, l) ==
            IF ~There(a, l) THEN a ELSE
            LET result == Call(a, l.type, <<"event", u.name>>, l.ctx)
            IN Absorb(a, [result EXCEPT !.updates = Inner(@)], l.type, l.ctx, now)
    IN FoldSeq(Deliver, s, mine)

\* A method of an imperative handle, run by the child that made it.
Invoked(s, u, lane) ==
    IF u.handle = NoHandle THEN s
    ELSE IF ~Alive(s.tree, u.handle.to) THEN s
    ELSE LET type == s.tree[u.handle.to.path].type
         IN Absorb(s, Call(s, type, <<"method", u.handle.id, u.method, u.arg>>,
                           u.handle.ctx),
                   type, u.handle.ctx, lane)

Phase(op) ==
    CASE IsRef(op) /\ op.run = "setup" -> "R+"
      [] IsRef(op) /\ op.run = "cleanup" -> "R-"
      [] ~IsRef(op) /\ op.kind = "layout" /\ op.run = "setup" -> "L+"
      [] ~IsRef(op) /\ op.kind = "layout" /\ op.run = "cleanup" -> "L-"
      [] op.kind = "insertion" /\ op.run = "setup" -> "I+"
      [] op.kind = "insertion" /\ op.run = "cleanup" -> "I-"
      [] op.kind = "passive" /\ op.run = "setup" -> "P+"
      [] op.kind = "passive" /\ op.run = "cleanup" -> "P-"

\* The lifecycle method an operation on a class stands for, if it has it.
RunClass(s, op, lane) ==
    LET method == IF op.tag = "catch" THEN "componentDidCatch"
                  ELSE IF op.run = "cleanup" THEN "componentWillUnmount"
                  ELSE IF op.deps = <<>> THEN "componentDidMount"
                  ELSE "componentDidUpdate"
        action == IF method = "componentDidUpdate" THEN <<method>> \o op.deps
                  ELSE <<method>>
        entry == [e |-> method, c |-> op.type, k |-> op.key, id |-> "", d |-> <<>>]
    IN IF method \notin InitState(op.type, op.ctx.props)["$class"] THEN s
       ELSE Absorb([s EXCEPT !.log = Trail(@, entry)],
                   Call(s, op.type, action, op.ctx), op.type, op.ctx, lane)

\* The handle of useImperativeHandle: setting it up writes the ref that was
\* the last dependency, and cleaning it up empties it.
RunHandle(s, op) ==
    LET ref == op.deps[Len(op.deps)]
        handle == IF op.run = "cleanup" THEN NoHandle
                  ELSE [to |-> op.ctx.self, id |-> op.id, ctx |-> op.ctx]
        entry == [e |-> "H+", c |-> op.type, k |-> op.key, id |-> op.id,
                  d |-> SubSeq(op.deps, 1, Len(op.deps) - 1)]
    IN IF ref = NoRef THEN s
       ELSE [s EXCEPT !.refs = WriteRef(@, [to |-> ref.self, hook |-> ref.name,
                                             arg |-> handle]),
                      !.log = IF op.run = "setup" THEN Trail(@, entry) ELSE @]

\* A StoreSubscription: the instance listens from its setup to its cleanup.
RunSubscription(s, op, lane) ==
    LET self == op.ctx.self
        setup == op.run = "setup"
        entry == [e |-> Phase(op), c |-> op.type, k |-> op.key, id |-> op.id, d |-> op.deps]
        marked == IF ~Alive(s.tree, self) THEN s.tree
                  ELSE [s.tree EXCEPT ![self.path].subs =
                            IF setup THEN @ \cup {op.id} ELSE @ \ {op.id}]
        before == [s EXCEPT !.tree = marked, !.log = Trail(@, entry)]
        after == Absorb(before, Call(before, op.type, <<op.run, op.id>>, op.ctx),
                        op.type, op.ctx, lane)
    \* React reads the snapshot again: it may have changed since the render.
    IN IF setup THEN [after EXCEPT !.tree = Notify(@, after.world)] ELSE after

RunOp(s, op, lane) ==
    IF op.run = "renders" THEN [s EXCEPT !.log = @ \o op.log]
    ELSE IF op.run = "recoverable"
    THEN Absorb([s EXCEPT !.log = Trail(@, [e |-> "recoverable", c |-> "", k |-> ""])],
                Call(s, op.type, <<"recoverableError">>, op.ctx),
                op.type, op.ctx, lane)
    ELSE IF op.kind = "event"
    THEN IF Assert(ReactMajor >= 19,
                   "UseEffectEvent needs ReactMajor = 19: React 18 has no useEffectEvent")
         THEN [s EXCEPT !.refs = WriteRef(@, [to |-> op.ctx.self, hook |-> "$event",
                                               arg |-> op.ctx])]
         ELSE s
    ELSE IF op.tag = "handle" THEN RunHandle(s, op)
    ELSE IF op.tag = "subscribe" THEN RunSubscription(s, op, lane)
    ELSE IF op.tag \in {"class", "catch"} THEN RunClass(s, op, lane)
    \* React checks the snapshot again when it subscribes: after hydration it
    \* may differ from the server's.
    ELSE IF op.tag = "store" /\ op.run = "setup"
    THEN [s EXCEPT !.tree = Notify(@, s.world),
                   !.log = Trail(@, [e |-> Phase(op), c |-> op.type, k |-> op.key,
                                     id |-> op.id, d |-> op.deps])]
    ELSE LET result == IF op.tag = "store" THEN Nothing(s.world)
                       ELSE Call(s, op.type, <<op.run, op.id>>, op.ctx)
             entry == [e |-> Phase(op), c |-> op.type, k |-> op.key, id |-> op.id,
                       d |-> op.deps]
         IN IF /\ op.kind = "insertion"
               /\ ~Assert(\A n \in DOMAIN result.updates :
                             result.updates[n].fn \in {"$ref", "$listen", "$unlisten"},
                         "An insertion effect must not update state: React warns. It can only SetRef")
            THEN s
            ELSE Absorb([s EXCEPT !.log = Trail(@, entry)], result, op.type, op.ctx, lane)

RunOps(s, ops, lane) == FoldSeq(LAMBDA a, op : RunOp(a, op, lane), s, ops)

\* Forget what only this commit needed, so equal trees are equal states.
Settle(t) ==
    [p \in DOMAIN t |->
        [t[p] EXCEPT !.reattach = FALSE, !.fresh = FALSE, !.back = FALSE,
            !.fx = [n \in DOMAIN SelectSeq(t[p].fx, LAMBDA x : x.tag # "catch") |->
                       LET f == SelectSeq(t[p].fx, LAMBDA x : x.tag # "catch")[n]
                           \* componentDidUpdate's arguments are used up.
                           deps == IF f.tag = "class" THEN <<>> ELSE f.deps
                       IN [f EXCEPT !.go = FALSE, !.old = f.ctx, !.deps = deps,
                                    !.oldDeps = deps]]]]
=============================================================================
