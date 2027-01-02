---------------------------- MODULE ReactRender -----------------------------
(***************************************************************************)
(* Internal to React: the render phase. From the committed tree, the       *)
(* queued updates and the lanes to render, the next tree.                  *)
(***************************************************************************)
EXTENDS ReactElements, TLC

CONSTANTS ReactMajor, StrictMode, Trace,
          Render(_, _, _, _), InitState(_, _), Apply(_, _, _)

VARIABLES tree, gens

Queue == INSTANCE ReactQueue

EmptyFn == [x \in {} |-> 0]
Put(f, k, v) == (k :> v) @@ f

RECURSIVE FoldSeq(_, _, _)
FoldSeq(Op(_, _), acc, s) ==
    IF s = <<>> THEN acc ELSE FoldSeq(Op, Op(acc, Head(s)), Tail(s))

Trail(s, entry) == IF Trace THEN Append(s, entry) ELSE s

Root == <<[k |-> NoKey, i |-> 1]>>

----------------------------------------------------------------------------
(* A path is a sequence of segments, one per level: the key, or the        *)
(* position. Positions of fallback children are negative.                  *)
Segment(element, i) ==
    IF element.key = NoKey THEN [k |-> NoKey, i |-> i] ELSE [k |-> element.key, i |-> 0]

ChildPath(path, element, i) == Append(path, Segment(element, i))

Below(path, p) == Len(p) > Len(path) /\ SubSeq(p, 1, Len(path)) = path

\* The committed instance that an element at a path updates, if any. What
\* was below a boundary that caught is not updated: it is removed.
Matches(acc, path, element) ==
    /\ \A f \in acc.failed : Len(path) <= Len(f) \/ SubSeq(path, 1, Len(f)) # f
    /\ path \in DOMAIN tree
    /\ tree[path].type = element.type
    \* The providers of two contexts are two types.
    /\ element.type = "$provider" => tree[path].el.props.context = element.props.context

NewNode(element, gen) ==
    [type |-> element.type, key |-> element.key, gen |-> gen, el |-> element,
     state |-> EmptyFn, base |-> EmptyFn, deps |-> EmptyFn, q |-> <<>>, opt |-> <<>>, kids |-> <<>>,
     fx |-> <<>>, events |-> {}, hidden |-> FALSE, fresh |-> TRUE,
     \* The stores that a StoreSubscription has subscribed to.
     subs |-> {},
     reattach |-> FALSE, alt |-> FALSE, showing |-> "content",
     content |-> <<>>, fallback |-> <<>>,
     \* Activity. off: hidden by one, with no effects set up. back: shown by
     \* this render. owed: what its hidden subtree has still to render. last:
     \* the ctx of the latest render of a component under one.
     off |-> FALSE, back |-> FALSE, owed |-> "", last |-> EmptyFn]

(* The walk carries: the new nodes, the mount counts, what was rendered,   *)
(* whether something suspended or the whole render has to be dropped, and  *)
(* what React 19 renders after the commit (prerender).                     *)
(* world is what the render reads. With a cut, the world changes after the *)
(* component at cut.at rendered; order lists what rendered, and mark is    *)
(* how long the log was at the cut.                                        *)
EmptyWalk(world, cut) ==
    [nodes |-> EmptyFn, gens |-> gens, log |-> <<>>, pre |-> <<>>,
     susp |-> FALSE, abort |-> FALSE, env |-> EmptyFn,
     world |-> world, cut |-> cut, order |-> <<>>, mark |-> 0,
     \* err: a component threw and nothing has caught it yet. errored: one
     \* threw at all. failed: the boundaries that are rendering fallbacks.
     err |-> FALSE, errored |-> FALSE, failed |-> {},
     \* server: a render to HTML. snapshot: the world external stores give,
     \* which while hydrating is the server's.
     server |-> FALSE, snapshot |-> world,
     \* What hydration adds: the log before the render, and a mismatch.
     before |-> <<>>, mismatch |-> FALSE,
     \* Below an Activity, and below one that is hidden.
     under |-> FALSE, off |-> FALSE]

NoCut == [at |-> <<>>]

Done(acc, path) ==
    LET a == [acc EXCEPT !.order = Append(@, path)]
    IN IF path # a.cut.at THEN a
       ELSE [a EXCEPT !.world = a.cut.world, !.mark = Len(a.log)]

Rendered(element) == [e |-> "render", c |-> element.type, k |-> element.key]

\* Tell each DOM element which component rendered it.
RECURSIVE Owned(_, _)
Owned(element, owner) ==
    LET all(es) == [i \in DOMAIN es |-> Owned(es[i], owner)]
        below == [element EXCEPT !.children = all(@), !.fallback = all(@)]
    IN IF element.type = "$form" THEN [below EXCEPT !.props = @ @@ owner]
       ELSE IF "$ref" \in DOMAIN element.props
       THEN [below EXCEPT !.props =
                ("ref" :> [self |-> owner.ctx.self, name |-> element.props["$ref"]])
                @@ RestrictRecord(@, DOMAIN @ \ {"$ref"})]
       ELSE IF element.type # "$host" THEN below
       ELSE IF Assert(ReactMajor >= 19 \/ element.props.ref.tag # "ref+cleanup",
                      "RefCallbackWithCleanup needs ReactMajor = 19: React 18 ignores the cleanup a ref callback returns")
            THEN [below EXCEPT !.props = [ref |-> @.ref] @@ owner]
            ELSE below

\* The effects of a render: go marks those that commit has to run.
Effects(old, effects, ctx) ==
    [n \in 1..Len(effects) |->
        LET e == effects[n]
            run == old.fresh \/ e.always \/ e.deps # old.fx[n].deps
        IN [kind |-> e.kind, tag |-> e.tag, id |-> e.id, deps |-> e.deps, go |-> run,
            ctx |-> IF run THEN ctx ELSE old.fx[n].ctx,
            old |-> IF old.fresh THEN ctx ELSE old.fx[n].ctx,
            oldDeps |-> IF old.fresh THEN e.deps ELSE old.fx[n].deps]]

Quiet(fx) == [n \in DOMAIN fx |-> [fx[n] EXCEPT !.go = FALSE]]
\* Under a hidden Activity an insertion effect still runs, and effect events
\* still take the closure of each render.
Disconnected(fx) ==
    [n \in DOMAIN fx |->
        IF fx[n].kind \in {"insertion", "event"} THEN fx[n] ELSE [fx[n] EXCEPT !.go = FALSE]]

(* The hooks a render works out, added one by one to the queued state.     *)
(* old is the committed instance, env the values of the providers above;   *)
(* run is which memos were computed.                                       *)
Read(env, h) ==
    IF /\ h.context = "$formStatus"
       /\ ~Assert(ReactMajor >= 19,
                  "UseFormStatus needs ReactMajor = 19: React 18 has no useFormStatus")
    THEN h.default
    ELSE IF h.context \in DOMAIN env THEN env[h.context] ELSE h.default

(* React builds a new status object for every submit, so its readers render *)
(* again although pending stays TRUE. data numbers the submit; the hook's   *)
(* value is pending, and data is remembered beside the memo deps.           *)
Status(h) == h.context = "$formStatus"
Value(env, h) == IF Status(h) THEN Read(env, h).pending ELSE Read(env, h)
Moved(env, h, old) ==
    \/ Value(env, h) # old.state[h.name]
    \/ Status(h) /\ Read(env, h).data # old.deps[h.name]

Field(state, props, name) == IF name \in DOMAIN state THEN state[name] ELSE props[name]

(* at holds what the render sees: env, world, lanes and the optimistic     *)
(* updates in force. In acc, run is the                                    *)
(* memos computed, and behind is whether a deferred value lags.            *)
RECURSIVE Derive(_, _, _, _, _)
Derive(hooks, props, old, at, acc) ==
    IF hooks = <<>> THEN acc
    ELSE LET h == Head(hooks)
             put(value) == [acc EXCEPT !.state = (h.name :> value) @@ @]
             next ==
                CASE h.kind = "store" -> put(Apply(h.name, at.world, props))
                  [] h.kind = "context" ->
                       IF Status(h)
                       THEN [put(Value(at.env, h)) EXCEPT
                                !.deps = (h.name :> Read(at.env, h).data) @@ @]
                       ELSE put(Read(at.env, h))
                  [] h.kind = "id" ->
                       put(IF old.fresh
                           THEN [useId |-> <<at.self.path, at.self.gen, h.name>>]
                           ELSE old.state[h.name])
                  [] h.kind = "optimistic" ->
                       IF Assert(ReactMajor >= 19,
                             "UseOptimistic needs ReactMajor = 19: React 18 has no useOptimistic")
                       THEN put(FoldSeq(LAMBDA v, u :
                                    IF u.hook = h.name THEN Apply(u.arg[1], v, u.arg[2]) ELSE v,
                                    Field(acc.state, props, h.of), at.opt))
                       ELSE acc
                  [] h.kind = "deferred" ->
                       IF h.initial # <<>>
                          /\ Assert(ReactMajor >= 19,
                               "UseDeferredValueFrom needs ReactMajor = 19: React 18 has no initialValue")
                          /\ old.fresh
                       THEN [put(h.initial[1]) EXCEPT
                                !.behind = @ \/ h.initial[1] # Field(acc.state, props, h.of)]
                       ELSE LET new == Field(acc.state, props, h.of)
                                value == IF old.fresh \/ "transition" \in at.lanes THEN new
                                         ELSE old.state[h.name]
                            IN [put(value) EXCEPT !.behind = @ \/ value # new]
                  [] h.kind = "memo" ->
                       LET deps == [i \in 1..Len(h.deps) |-> Field(acc.state, props, h.deps[i])]
                           run == old.fresh \/ deps # old.deps[h.name]
                           value == IF run THEN Apply(h.name, acc.state, props)
                                    ELSE old.state[h.name]
                       IN [put(value) EXCEPT
                              !.deps = (h.name :> deps) @@ @,
                              !.run = IF run THEN Append(@, h.name) ELSE @]
         IN Derive(Tail(hooks), props, old, at, next)

\* The render a lagging deferred value asks for.
CatchUp(self) ==
    [to |-> self, hook |-> "$deferred", fn |-> "$force", arg |-> 0, trans |-> TRUE,
     lane |-> "transition"]

(* The log of one render of a component. StrictMode calls it twice; React  *)
(* 18 computes the memos in each call, React 19 computes each twice in the *)
(* first call and reuses it in the second.                                 *)
CallLog(element, memos, strict) ==
    LET call == <<Rendered(element)>>
        ran(times) == [i \in 1..(Len(memos) * times) |->
                          [e |-> "memo", c |-> element.type, k |-> element.key,
                           id |-> memos[(i + times - 1) \div times]]]
    IN IF ~strict THEN call \o ran(1)
       ELSE IF ReactMajor = 18 THEN call \o ran(1) \o call \o ran(1)
       ELSE call \o ran(2) \o call

RenderLog(acc, element, memos) ==
    [acc EXCEPT !.log =
        IF Trace THEN @ \o CallLog(element, memos, StrictMode /\ ~acc.server)
        ELSE @]

RECURSIVE Walk(_, _, _, _, _, _)
RECURSIVE Children(_, _, _, _, _, _, _)
RECURSIVE Bail(_, _, _, _)
RECURSIVE Hide(_, _)

(* The elements of a node's children, rendered in order. With stop, as    *)
(* React 19 does under Suspense, siblings after a suspended one wait.      *)
Children(acc, path, elements, forced, lanes, sign, stop) ==
    LET Step(a, i) ==
            IF \/ elements[i].type = "$hole" \/ a.abort \/ (stop /\ a.susp)
               \* React 19 does not render the siblings of one that threw.
               \/ (ReactMajor >= 19 /\ a.err) THEN a
            ELSE Walk(a, ChildPath(path, elements[i], sign * i), elements[i],
                      forced, lanes, stop)
    IN FoldSeq(Step, acc, [i \in 1..Len(elements) |-> i])

ChildPaths(acc, path, elements, sign) ==
    SelectSeq([i \in 1..Len(elements) |->
                  IF elements[i].type = "$hole" THEN <<>>
                  ELSE ChildPath(path, elements[i], sign * i)],
              LAMBDA c : c # <<>> /\ c \in DOMAIN acc.nodes)

\* Instances that did not render: keep them, and look below for updates.
Bail(acc, path, lanes, stop) ==
    Walk(acc, path, tree[path].el, FALSE, lanes, stop)

\* A committed subtree that Suspense hides keeps its state and its queues.
Hide(acc, path) ==
    LET node == [tree[path] EXCEPT !.hidden = TRUE, !.reattach = FALSE,
                                   !.fx = Quiet(@), !.fresh = FALSE]
    IN FoldSeq(Hide, [acc EXCEPT !.nodes = Put(@, path, node)], tree[path].kids)

(* A component. forced: its parent rendered, so it was given a new element.*)
Component(acc, path, element, forced, lanes, stop) ==
    LET mount == ~Matches(acc, path, element)
        gen == IF mount THEN (IF path \in DOMAIN acc.gens THEN acc.gens[path] ELSE 0) + 1
               ELSE tree[path].gen
        blank == NewNode(element, gen)
        init == InitState(element.type, element.props)
        declared == "$hooks" \in DOMAIN init
        hooks == IF declared THEN init["$hooks"] ELSE <<>>
        class == "$class" \in DOMAIN init
        methods == IF class THEN init["$class"] ELSE {}
        queued == IF declared \/ class
                  THEN RestrictRecord(init, DOMAIN init \ {"$hooks", "$class"})
                  ELSE init
        old == IF mount THEN [blank EXCEPT !.state = queued, !.base = queued]
               ELSE tree[path]
        P == Queue!Process(old.base, old.q, lanes)
        reshown == ~mount /\ old.hidden
        changed == ~mount /\ \E h \in DOMAIN P.state : P.state[h] # old.state[h]
        \* A new value from a provider renders its consumers, memo or not.
        provided == ~mount /\ \E i \in DOMAIN hooks :
                        /\ hooks[i].kind = "context"
                        /\ Moved(acc.env, hooks[i], old)
        \* A hidden component is not subscribed to its stores.
        torn == ~mount /\ ~old.off /\ \E i \in DOMAIN hooks :
                    /\ hooks[i].kind = "store"
                    /\ Apply(hooks[i].name, acc.world, element.props) # old.state[hooks[i].name]
        \* Optimistic updates hold until the transition around them renders.
        opt == (IF "transition" \in lanes /\ "held" \notin lanes THEN <<>> ELSE old.opt)
               \o SelectSeq(old.q, LAMBDA u : u.fn = "$optimistic" /\ u.lane \in lanes)
        \* A transition render brings a lagging deferred value up to date.
        caught == ~mount /\ "transition" \in lanes /\ \E i \in DOMAIN hooks :
                      /\ hooks[i].kind = "deferred"
                      /\ old.state[hooks[i].name] # Field(old.state, element.props, hooks[i].of)
        \* A class renders for any setState, even one that changes nothing.
        catching == path \in acc.failed
        need == \/ catching \/ mount \/ changed \/ provided \/ torn \/ caught \/ (~mount /\ opt # old.opt)
                \/ class /\ P.processed
                \/ element.props # old.el.props
                \/ forced /\ ~element.memo
        derived == Derive(hooks, element.props, old,
                          [env |-> acc.env, world |-> acc.snapshot, lanes |-> lanes,
                           opt |-> opt, self |-> [path |-> path, gen |-> gen]],
                          [state |-> P.state, deps |-> EmptyFn, run |-> <<>>,
                           behind |-> FALSE])
        about == [type |-> element.type, props |-> element.props]
        \* An error is one more update; getDerivedStateFromProps follows it.
        next == IF catching THEN Apply("getDerivedStateFromError", P.state, about)
                ELSE P.state
        state == IF ~need THEN P.state @@ old.state
                 ELSE IF "getDerivedStateFromProps" \in methods
                 THEN Apply("getDerivedStateFromProps", next, about)
                 ELSE IF catching THEN next
                 ELSE derived.state
        \* shouldComponentUpdate: the instance takes the new props and state
        \* all the same, and does not render.
        skip == /\ ~mount /\ need /\ ~catching /\ "shouldComponentUpdate" \in methods
                /\ ~Apply("shouldComponentUpdate",
                          [type |-> element.type, props |-> old.el.props, state |-> old.state],
                          [props |-> element.props, state |-> state])
        lifecycle == <<ClassEffect(IF mount THEN <<>> ELSE <<old.el.props, old.state>>)>>
        self == [path |-> path, gen |-> gen]
        ctx == [self |-> self, props |-> element.props, state |-> state]
        \* componentDidCatch runs once, in the commit that shows the fallback.
        catch == IF catching /\ "componentDidCatch" \in methods
                 THEN <<[kind |-> "layout", tag |-> "catch", id |-> "class",
                         deps |-> <<>>, go |-> TRUE, ctx |-> ctx, old |-> ctx,
                         oldDeps |-> <<>>]>>
                 ELSE <<>>
        rendered == Render(element.type, element.props, state, acc.world)
        \* React's own effect for each external store comes before the others,
        \* unless the render lists its StoreSubscription among them.
        stores == SelectSeq(hooks, LAMBDA h : h.kind = "store")
        placed == {rendered.effects[i].id : i \in
                      {j \in DOMAIN rendered.effects : rendered.effects[j].tag = "subscribe"}}
        depsOf(h) == [j \in DOMAIN h.deps |-> Field(state, element.props, h.deps[j])]
        own == SelectSeq(stores, LAMBDA h : h.name \notin placed)
        subscriptions == [i \in DOMAIN own |->
            [PassiveEffect(own[i].name, depsOf(own[i])) EXCEPT !.tag = "store"]]
        effects ==
            IF Assert(placed \subseteq {stores[i].name : i \in DOMAIN stores},
                      "StoreSubscription names a store that UseSyncExternalStore does not declare")
            THEN [i \in DOMAIN rendered.effects |->
                     LET e == rendered.effects[i]
                     IN IF e.tag # "subscribe" THEN e
                        ELSE [e EXCEPT !.deps = depsOf(stores[CHOOSE n \in DOMAIN stores :
                                                                  stores[n].name = e.id])]]
            ELSE rendered.effects
        owner == [owner |-> element.type, key |-> element.key, ctx |-> ctx]
        out == [rendered EXCEPT !.children =
                    [i \in DOMAIN @ |-> Owned(@[i], owner)]]
        \* By hook and lane: TLC cannot compare the args of the two updates.
        due == \E n \in DOMAIN P.queue :
                           P.queue[n].hook = "$deferred" /\ P.queue[n].lane = "transition"
        q == IF need /\ derived.behind /\ ~due
             THEN Append(P.queue, CatchUp(self)) ELSE P.queue
        \* getDerivedStateFromProps also writes the base of the update queue.
        base == IF class /\ need /\ P.queue = <<>> THEN state ELSE P.base
        node == [old EXCEPT !.el = element, !.state = state, !.base = base, !.opt = opt,
                            !.deps = IF need THEN derived.deps ELSE @,
                            !.q = q, !.hidden = FALSE, !.fresh = FALSE,
                            !.reattach = reshown,
                            !.last = IF acc.under THEN ctx ELSE @]
        started == IF mount THEN [acc EXCEPT !.gens = Put(@, path, gen)] ELSE acc
    IN IF /\ acc.off /\ need /\ \E i \in DOMAIN hooks : hooks[i].kind = "deferred"
          /\ Assert(FALSE, "useDeferredValue is not modelled in a hidden Activity")
       THEN acc
       ELSE IF /\ acc.off /\ need /\ ~skip /\ (out.error \/ out.suspend)
               /\ Assert(FALSE, "A component that throws or suspends is not modelled in a hidden Activity")
       THEN acc
       ELSE IF need /\ ~skip THEN
           \* A render that suspends never gets to StrictMode's second call.
           IF out.error THEN [started EXCEPT !.err = TRUE, !.errored = TRUE]
           ELSE IF out.suspend THEN
               [started EXCEPT !.susp = TRUE,
                    !.log = IF ~Trace THEN @ ELSE
                        @ \o <<Rendered(element)>> \o
                        [i \in DOMAIN derived.run |->
                            [e |-> "memo", c |-> element.type, k |-> element.key,
                             id |-> derived.run[i]]]]
           ELSE LET below == Children(Done(RenderLog(started, element, derived.run), path),
                                      path, out.children,
                                      TRUE, lanes, 1, stop)
                    done == [node EXCEPT
                                !.fx = Effects(old, IF class THEN lifecycle
                                                   ELSE subscriptions \o effects, ctx)
                                       \o catch,
                                !.events = out.events,
                                !.alt = IF changed THEN TRUE ELSE @,
                                !.kids = ChildPaths(below, path, out.children, 1)]
                IN [below EXCEPT !.nodes = Put(@, path, done)]
       ELSE LET \* An update that left the state as it was: render, then stop.
                seen == IF P.processed /\ ~skip THEN Done(RenderLog(started, element, <<>>), path)
                        ELSE started
                below == FoldSeq(LAMBDA a, c : Bail(a, c, lanes, stop), seen, old.kids)
                done == [node EXCEPT
                            \* this is the latest, also after a skip.
                            !.fx = IF skip
                                   THEN [n \in DOMAIN @ |->
                                            [@[n] EXCEPT !.go = FALSE, !.ctx = ctx]]
                                   ELSE Quiet(@),
                            !.alt = IF P.processed THEN FALSE ELSE @,
                            !.last = IF skip /\ acc.under THEN ctx ELSE @,
                            !.kids = SelectSeq(old.kids, LAMBDA c : c \in DOMAIN below.nodes)]
            IN [below EXCEPT !.nodes = Put(@, path, done)]

(* A Suspense boundary. Its kids are the content, then the fallback.       *)
Boundary(acc, path, element, forced, lanes, stop) ==
    IF \/ acc.server /\ Assert(FALSE, "Suspense is not modelled in server rendering")
       \/ acc.off /\ Assert(FALSE, "Suspense is not modelled in a hidden Activity")
    THEN acc ELSE
    LET mount == ~Matches(acc, path, element)
        gen == IF mount THEN (IF path \in DOMAIN acc.gens THEN acc.gens[path] ELSE 0) + 1
               ELSE tree[path].gen
        old == IF mount THEN NewNode(element, gen) ELSE tree[path]
        fresh == forced \/ element # old.el
        started == IF mount THEN [acc EXCEPT !.gens = Put(@, path, gen)] ELSE acc
        probe == [started EXCEPT !.susp = FALSE, !.log = <<>>, !.pre = <<>>]
        \* React 19 also tries again when a context above has a new value.
        moved == ReactMajor >= 19 /\ ~mount /\ old.showing = "fallback" /\ acc.env # old.deps
        \* A fallback's content is left alone until the boundary gets a new
        \* element or there is a retry (lanes = {}).
        idle == ~mount /\ old.showing = "fallback" /\ ~fresh /\ ~moved /\ lanes # {}
        again == fresh \/ old.showing = "fallback"
        all == Children(probe, path, element.children, again, lanes, 1, FALSE)
        first == IF idle THEN [probe EXCEPT !.susp = TRUE]
                 ELSE IF ReactMajor = 18 THEN all
                 ELSE Children(probe, path, element.children, again, lanes, 1, TRUE)
        shown == [old EXCEPT !.el = element, !.fresh = FALSE, !.hidden = FALSE,
                             !.deps = acc.env]
    IN IF ~first.susp \/ first.abort THEN
           LET kids == ChildPaths(first, path, element.children, 1)
               node == [shown EXCEPT !.showing = "content", !.kids = kids,
                                     !.content = kids, !.fallback = <<>>]
           IN [first EXCEPT !.nodes = Put(@, path, node), !.susp = acc.susp,
                            !.log = acc.log \o @, !.pre = acc.pre \o @]
       ELSE IF "transition" \in lanes /\ ~mount /\ old.showing = "content"
               /\ old.content # <<>> THEN
           \* A transition never hides what is on screen: it waits.
           LET spare == Children([probe EXCEPT !.nodes = EmptyFn], path,
                                 element.fallback, TRUE, lanes, -1, FALSE)
           IN [started EXCEPT !.abort = TRUE, !.log = acc.log \o first.log \o spare.log,
                              !.errored = @ \/ first.errored]
       ELSE
           LET kept == IF mount THEN <<>> ELSE old.content
               hidden == FoldSeq(Hide, [probe EXCEPT !.nodes = acc.nodes], kept)
               spare == Children([hidden EXCEPT !.log = <<>>], path, element.fallback,
                                 fresh \/ old.showing = "content", lanes, -1, FALSE)
               others == ChildPaths(spare, path, element.fallback, -1)
               node == [shown EXCEPT !.showing = "fallback", !.kids = kept \o others,
                                     !.content = kept, !.fallback = others]
               after == IF ReactMajor = 18 THEN <<>>
                        ELSE IF mount \/ old.showing = "content" \/ (~idle /\ lanes # {})
                             THEN all.log ELSE <<>>
           IN IF /\ \E n \in DOMAIN kept, p \in DOMAIN tree :
                     /\ tree[p].type = "$activity"
                     /\ p = kept[n] \/ Below(kept[n], p)
                 /\ Assert(FALSE, "An Activity in content that Suspense hides is not modelled")
              THEN acc ELSE
              [acc EXCEPT !.nodes = Put(spare.nodes, path, node),
                          !.gens = spare.gens,
                          !.err = @ \/ first.err \/ spare.err,
                          !.errored = @ \/ first.errored \/ spare.errored,
                          !.log = @ \o first.log \o spare.log,
                          !.pre = @ \o after]

(* A DOM element: nothing renders, and its ref is the only effect it has.  *)
(* A new one comes only with a render of the component that owns it.        *)
DomNode(acc, path, element, forced, lanes, stop) ==
    LET mount == ~Matches(acc, path, element)
        gen == IF mount THEN (IF path \in DOMAIN acc.gens THEN acc.gens[path] ELSE 0) + 1
               ELSE tree[path].gen
        old == IF mount THEN NewNode(element, gen) ELSE tree[path]
        fresh == mount \/ forced \/ element.props # old.el.props
        started == IF mount THEN [acc EXCEPT !.gens = Put(@, path, gen)] ELSE acc
        below == Children(started, path, element.children, fresh, lanes, 1, stop)
        node == [old EXCEPT !.el = element, !.hidden = FALSE, !.fresh = FALSE,
                            !.reattach = ~mount /\ old.hidden,
                            !.fx = IF fresh
                                   THEN Effects(old, <<element.props.ref>>, element.props.ctx)
                                   ELSE Quiet(@),
                            !.kids = ChildPaths(below, path, element.children, 1)]
    IN [below EXCEPT !.nodes = Put(@, path, node)]

TextNode(acc, path, element) ==
    LET mount == ~Matches(acc, path, element)
        gen == IF mount THEN (IF path \in DOMAIN acc.gens THEN acc.gens[path] ELSE 0) + 1
               ELSE tree[path].gen
        old == IF mount THEN NewNode(element, gen) ELSE tree[path]
        started == IF mount THEN [acc EXCEPT !.gens = Put(@, path, gen)] ELSE acc
    IN [started EXCEPT !.nodes = Put(@, path,
            [old EXCEPT !.el = element, !.hidden = FALSE, !.fresh = FALSE])]

(* A context provider: its value holds for what is below it. *)
Provide(acc, path, element, forced, lanes, stop) ==
    LET mount == ~Matches(acc, path, element)
        gen == IF mount THEN (IF path \in DOMAIN acc.gens THEN acc.gens[path] ELSE 0) + 1
               ELSE tree[path].gen
        old == IF mount THEN NewNode(element, gen) ELSE tree[path]
        fresh == mount \/ forced \/ element # old.el
        started == IF mount THEN [acc EXCEPT !.gens = Put(@, path, gen)] ELSE acc
        inside == [started EXCEPT !.env = Put(@, element.props.context, element.props.value)]
        below == Children(inside, path, element.children, fresh, lanes, 1, stop)
        node == [old EXCEPT !.el = element, !.hidden = FALSE, !.fresh = FALSE,
                            !.kids = ChildPaths(below, path, element.children, 1)]
    IN [below EXCEPT !.nodes = Put(@, path, node), !.env = acc.env]

(* A form holds its own pending status, so a change of it renders only    *)
(* what reads it, not the component the form is in.                       *)
FormNode(acc, path, element, forced, lanes, stop) ==
    LET mount == ~Matches(acc, path, element)
        gen == IF mount THEN (IF path \in DOMAIN acc.gens THEN acc.gens[path] ELSE 0) + 1
               ELSE tree[path].gen
        idle == [pending |-> FALSE, data |-> 0]
        old == IF mount THEN [NewNode(element, gen) EXCEPT !.state = idle, !.base = idle]
               ELSE tree[path]
        P == Queue!Process(old.base, old.q, lanes)
        fresh == mount \/ forced \/ element # old.el
        started == IF mount THEN [acc EXCEPT !.gens = Put(@, path, gen)] ELSE acc
        inside == [started EXCEPT !.env = Put(@, "$formStatus", P.state)]
        below == Children(inside, path, element.children, fresh, lanes, 1, stop)
        node == [old EXCEPT !.el = element, !.state = P.state, !.base = P.base,
                            !.q = P.queue, !.hidden = FALSE, !.fresh = FALSE,
                            !.kids = ChildPaths(below, path, element.children, 1)]
    IN IF Assert(ReactMajor >= 19, "Form needs ReactMajor = 19: React 18 has no form actions")
       THEN [below EXCEPT !.nodes = Put(@, path, node), !.env = acc.env] ELSE acc

(* The committed instances below path, copied as they are.                *)
RECURSIVE Copy(_, _)
Copy(acc, path) ==
    IF /\ tree[path].type = "$suspense"
       /\ Assert(FALSE, "Suspense is not modelled in a hidden Activity")
    THEN acc
    ELSE FoldSeq(Copy, [acc EXCEPT !.nodes = Put(@, path, tree[path])], tree[path].kids)

(* <Activity>. A render without the "offscreen" lane leaves the subtree of *)
(* a hidden one as it was, and remembers that it has to be rendered.       *)
ActivityNode(acc, path, element, forced, lanes, stop) ==
    LET mount == ~Matches(acc, path, element)
        gen == IF mount THEN (IF path \in DOMAIN acc.gens THEN acc.gens[path] ELSE 0) + 1
               ELSE tree[path].gen
        old == IF mount THEN NewNode(element, gen) ELSE tree[path]
        fresh == mount \/ forced \/ element # old.el
        started == IF mount THEN [acc EXCEPT !.gens = Put(@, path, gen)] ELSE acc
        hide == element.props.mode = "hidden"
        owed == IF fresh \/ old.owed = "element" THEN "element"
                ELSE IF acc.env # old.deps THEN "context" ELSE old.owed
        node == [old EXCEPT !.el = element, !.hidden = FALSE, !.fresh = FALSE,
                            !.deps = acc.env]
        \* What was held back in a hidden subtree renders with it.
        inner == IF hide THEN {"sync", "default", "offscreen"}
                              \cup (IF "held" \in lanes THEN {} ELSE {"transition"})
                 ELSE IF ~mount /\ old.el.props.mode = "hidden"
                 THEN lanes \cup {"sync", "default"}
                 ELSE lanes
        inside == [started EXCEPT !.under = TRUE, !.off = @ \/ hide]
        below == Children(inside, path, element.children, owed = "element",
                          inner, 1, stop)
        shown == [node EXCEPT !.owed = "",
                              !.kids = ChildPaths(below, path, element.children, 1)]
    IN IF \/ ~Assert(ReactMajor >= 19,
                     "Activity needs ReactMajor = 19: React 18 has no Activity")
          \/ ~Assert(element.props.mode \in {"visible", "hidden"},
                     "The mode of an Activity is \"visible\" or \"hidden\"")
          \/ acc.server /\ Assert(FALSE, "Activity is not modelled in server rendering")
       THEN acc
       ELSE IF hide /\ "offscreen" \notin lanes
       THEN FoldSeq(Copy, [started EXCEPT !.nodes =
                               Put(@, path, [node EXCEPT !.owed = owed])], old.kids)
       ELSE [below EXCEPT !.nodes = Put(@, path, shown), !.under = acc.under,
                          !.off = acc.off]

(* A portal renders what it holds in place; only the DOM differs. *)
PortalNode(acc, path, element, forced, lanes, stop) ==
    LET mount == ~Matches(acc, path, element)
        gen == IF mount THEN (IF path \in DOMAIN acc.gens THEN acc.gens[path] ELSE 0) + 1
               ELSE tree[path].gen
        old == IF mount THEN NewNode(element, gen) ELSE tree[path]
        fresh == mount \/ forced \/ element # old.el
        started == IF mount THEN [acc EXCEPT !.gens = Put(@, path, gen)] ELSE acc
        below == Children(started, path, element.children, fresh, lanes, 1, stop)
        node == [old EXCEPT !.el = element, !.hidden = FALSE, !.fresh = FALSE,
                            !.kids = ChildPaths(below, path, element.children, 1)]
    IN IF /\ Assert(~acc.server, "createPortal cannot be rendered on a server")
          /\ Assert(~acc.off, "createPortal is not modelled in a hidden Activity")
       THEN [below EXCEPT !.nodes = Put(@, path, node)] ELSE acc

(* A component, and if something below it threw and it is an error         *)
(* boundary, the component again with its error state.                     *)
Caught(acc, path, element, forced, lanes, stop) ==
    LET first == Component([acc EXCEPT !.err = FALSE], path, element, forced, lanes, stop)
        init == InitState(element.type, element.props)
    IN IF ~first.err THEN [first EXCEPT !.err = acc.err]
       ELSE IF "$class" \notin DOMAIN init THEN first
       ELSE IF /\ "componentDidCatch" \in init["$class"]
               /\ "getDerivedStateFromError" \notin init["$class"]
               /\ Assert(FALSE, "An error boundary needs getDerivedStateFromError: componentDidCatch alone is not modelled")
       THEN first
       ELSE IF "getDerivedStateFromError" \notin init["$class"] THEN first
       ELSE LET second == Component([acc EXCEPT !.err = FALSE, !.errored = TRUE,
                                                !.log = first.log, !.failed = @ \cup {path}],
                                    path, element, forced, lanes, stop)
            IN [second EXCEPT !.failed = acc.failed, !.err = acc.err \/ second.err]

Walk(acc, path, element, forced, lanes, stop) ==
    CASE element.type = "$provider" -> Provide(acc, path, element, forced, lanes, stop)
      [] element.type = "$suspense" -> Boundary(acc, path, element, forced, lanes, stop)
      [] element.type = "$text" -> TextNode(acc, path, element)
      [] element.type = "$form" -> FormNode(acc, path, element, forced, lanes, stop)
      [] element.type = "$activity" -> ActivityNode(acc, path, element, forced, lanes, stop)
      [] element.type = "$portal" -> PortalNode(acc, path, element, forced, lanes, stop)
      [] element.type = "$host" -> DomNode(acc, path, element, forced, lanes, stop)
      [] OTHER -> Caught(acc, path, element, forced, lanes, stop)

(* Which nodes a hidden Activity is above, once the tree is rendered. One  *)
(* that it shows again sets its effects up with the latest closures.       *)
Concealed(nodes) ==
    IF \A p \in DOMAIN nodes : nodes[p].type # "$activity" THEN nodes ELSE
    LET hiding == {p \in DOMAIN nodes : /\ nodes[p].type = "$activity"
                                        /\ nodes[p].el.props.mode = "hidden"}
        settle(p) ==
            LET node == nodes[p]
                back == p \in DOMAIN tree /\ tree[p].off /\ tree[p].gen = node.gen
            IN IF \E a \in hiding : Below(a, p)
               THEN [node EXCEPT !.off = TRUE, !.hidden = TRUE, !.reattach = FALSE,
                                 !.back = FALSE, !.fresh = FALSE,
                                 !.fx = Disconnected(@)]
               ELSE IF ~back THEN [node EXCEPT !.off = FALSE, !.back = FALSE]
               ELSE [node EXCEPT !.off = FALSE, !.back = TRUE,
                        !.fx = IF node.last = EmptyFn THEN @
                               ELSE [n \in DOMAIN @ |->
                                        \* A subscribe is the function that
                                        \* useCallback kept: that of the last
                                        \* render in which it had to run.
                                        IF \/ @[n].tag \in {"catch", "subscribe"}
                                           \/ @[n].kind \in {"insertion", "event"}
                                        THEN @[n]
                                        ELSE [@[n] EXCEPT !.ctx = node.last]]]
    IN [p \in DOMAIN nodes |-> settle(p)]

RenderTree(root, lanes, world, cut) ==
    LET walk == Walk(EmptyWalk(world, cut), Root, root, FALSE, lanes, FALSE)
    IN [walk EXCEPT !.nodes = Concealed(@)]

(* Server rendering and hydration *)
ServerRender(root, world) ==
    Walk([EmptyWalk(world, NoCut) EXCEPT !.server = TRUE],
         Root, root, FALSE, {"default"}, FALSE)

HydrationRender(root, world, snapshot) ==
    Walk([EmptyWalk(world, NoCut) EXCEPT !.snapshot = snapshot],
         Root, root, FALSE, {"default"}, FALSE)

RECURSIVE Html(_, _)
Html(nodes, path) ==
    LET node == nodes[path]
        below == FoldSeq(LAMBDA a, c : a \o Html(nodes, c), <<>>, node.kids)
    IN CASE node.type = "$text" -> <<[text |-> node.el.props.value]>>
         [] node.type \in {"$host", "$form"} -> <<[open |-> TRUE]>> \o below \o <<[close |-> TRUE]>>
         [] OTHER -> below
=============================================================================
