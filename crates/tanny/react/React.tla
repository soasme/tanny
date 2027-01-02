------------------------------- MODULE React -------------------------------
(***************************************************************************)
(* React: render, commit, effects, batching, keys, StrictMode, transitions *)
(* and Suspense, for a component tree that you describe with constants.    *)
(*                                                                         *)
(* Extend this module, define your components, and check Spec. README.md   *)
(* has a worked example.                                                   *)
(*                                                                         *)
(* A render with its commit and layout effects is one step. Passive        *)
(* effects are a step of their own, since events and finished tasks can    *)
(* come first. A transition's render is also one step, taken at any time   *)
(* after urgent work: React may start it, yield and start again, which     *)
(* runs Render more often and changes nothing else for a pure Render.      *)
(***************************************************************************)
EXTENDS ReactElements

CONSTANTS
    ReactMajor,      \* 18 or 19
    StrictMode,      \* TRUE: a development build under <StrictMode>
    Trace,           \* TRUE: record what runs in `log`; FALSE to check faster
    RootElement,     \* the element given to root.render()
    InitialWorld,    \* everything outside React: servers, stores, the DOM
    Render(_, _, _, _),  \* Render(type, props, state, world): Output or Suspend
    InitState(_, _),     \* InitState(type, props): a record, a field per hook
    Do(_, _, _, _),      \* Do(type, action, ctx, world): Result
    Apply(_, _, _),      \* Apply(fn, value, arg): the functional updaters
    Env(_)               \* Env(world): the Results the outside can produce

ASSUME ReactMajor \in {18, 19}
ASSUME StrictMode \in BOOLEAN /\ Trace \in BOOLEAN

VARIABLES
    tree,      \* the committed instances, a function from path
    gens,      \* per path, how many instances were mounted there
    world,
    tasks,     \* asynchronous work in flight
    refs,      \* per instance, what was written to its refs
    eventListeners, \* who listens for events of the world, in the order they started
    passive,   \* passive effects (and what follows them) not yet run
    flushNow,  \* they run before anything else: the render was synchronous
    blocked,   \* the pending transition waits for something that suspended
    resume,    \* the rest of a handler that waits for its flushSync
    status,    \* "new", "mounted" or "unmounted"
    log

vars == <<tree, gens, world, tasks, refs, eventListeners, passive, flushNow, blocked,
          status, log, resume>>

LOCAL Renderer == INSTANCE ReactRender
LOCAL Committer == INSTANCE ReactCommit

LOCAL EmptyTree == [x \in {} |-> 0]
LOCAL Started == RootElement.type = "$tasks"
LOCAL Given == IF Started THEN Head(RootElement.children) ELSE RootElement
LOCAL Hydrates == Given.type = "$hydrate"
LOCAL Root == IF Hydrates THEN Head(Given.children) ELSE Given

\* The path of the root element.
RootPath == <<[k |-> "", i |-> 1]>>
LOCAL Log(entries) == IF Trace THEN log \o entries ELSE log
LOCAL State(t, w, ts, l) ==
    [tree |-> t, world |-> w, tasks |-> ts, refs |-> refs, eventListeners |-> eventListeners,
     log |-> l]

----------------------------------------------------------------------------
(* Steps *)

LOCAL PendingLane(t, lane) ==
    \E p \in DOMAIN t : ~t[p].hidden /\ \E n \in DOMAIN t[p].q : t[p].q[n].lane = lane

\* Nothing caught an error: React removes the whole tree.
LOCAL Fail(walk, lanes, base, entries) ==
    LET drop(kind) == IF status = "new" THEN <<>>
                      ELSE Committer!Drop(tree, RootPath, kind)
        s == Committer!RunOps([base EXCEPT !.tree = EmptyTree, !.log = Log(entries)],
                              drop("layout"), "sync")
    IN /\ tree' = EmptyTree
       /\ world' = s.world
       /\ tasks' = s.tasks
       /\ refs' = s.refs
       /\ eventListeners' = s.eventListeners
       /\ log' = s.log
       /\ gens' = walk.gens
       /\ passive' = drop("passive")
       /\ flushNow' = ("sync" \in lanes)
       /\ blocked' = FALSE
       /\ status' = "unmounted"

\* React renders once more from the start when a component threw, before it
\* gives in and commits.
LOCAL Commit(walk, lanes, base) ==
    LET entries == IF walk.errored THEN walk.log \o walk.log ELSE walk.log
    IN IF walk.err THEN Fail(walk, lanes, base, entries) ELSE
    LET new == walk.nodes
        \* A first commit has nothing to clean up, and still has insertion
        \* effects to set up: Cleanups lists those.
        ops(kind) == Committer!Cleanups(tree, new, RootPath, kind)
        recoverable ==
            IF ~walk.mismatch THEN <<>>
            ELSE <<[run |-> "recoverable", type |-> new[RootPath].type,
                    ctx |-> [self |-> [path |-> RootPath, gen |-> new[RootPath].gen],
                             props |-> new[RootPath].el.props,
                             state |-> new[RootPath].state]]>>
        layout == Committer!Events(new, RootPath)
                  \o ops("layout") \o Committer!Setups(new, RootPath, "layout")
                  \o recoverable
        later == ops("passive") \o Committer!Setups(new, RootPath, "passive")
                 \o (IF StrictMode THEN Committer!StrictOps(tree, new) ELSE <<>>)
                 \o (IF walk.pre = <<>> THEN <<>>
                     ELSE <<[run |-> "renders", log |-> walk.pre]>>)
        s == Committer!RunOps([base EXCEPT !.tree = new,
                                           !.log = Log(walk.before \o entries)],
                              layout, "sync")
    IN /\ tree' = Committer!Settle(s.tree)
       /\ world' = s.world
       /\ tasks' = s.tasks
       /\ refs' = s.refs
       /\ eventListeners' = s.eventListeners
       /\ log' = s.log
       /\ gens' = walk.gens
       /\ passive' = later
       /\ flushNow' = ("sync" \in lanes)
       \* A commit is a reason to try a waiting transition again.
       /\ blocked' = FALSE
       /\ status' = "mounted"

LOCAL Clean(lanes) == Renderer!RenderTree(Root, lanes, world, Renderer!NoCut)

LOCAL DoRender(lanes) ==
    LET walk == Clean(lanes)
    IN IF walk.abort
       THEN /\ blocked' = TRUE
            /\ log' = Log(walk.log)
            /\ UNCHANGED <<tree, gens, world, tasks, refs, eventListeners, passive, flushNow,
                           status>>
       ELSE Commit(walk, lanes, State(tree, world, tasks, log))

LOCAL FlushPassive ==
    /\ passive # <<>>
    /\ LET s == Committer!RunOps(State(tree, world, tasks, log),
                       passive, "default")
       IN /\ tree' = s.tree
          /\ world' = s.world
          /\ tasks' = s.tasks
          /\ refs' = s.refs
          /\ eventListeners' = s.eventListeners
          /\ log' = s.log
    /\ passive' = <<>>
    /\ flushNow' = FALSE
    /\ UNCHANGED <<gens, blocked, status>>

(* React 19 holds transitions back while an async action is in flight; the *)
(* catch-up of a deferred value is not one.                                *)
LOCAL Held == ReactMajor >= 19 /\ \E n \in DOMAIN tasks : tasks[n].action

\* A hidden Activity has something to render.
LOCAL HiddenWork ==
    \E p \in DOMAIN tree :
        /\ tree[p].type = "$activity" /\ ~tree[p].off
        /\ tree[p].el.props.mode = "hidden"
        /\ \/ tree[p].owed # ""
           \/ \E c \in DOMAIN tree :
                 /\ Renderer!Below(p, c)
                 /\ \E n \in DOMAIN tree[c].q : tree[c].q[n].lane # "transition" \/ ~Held

LOCAL TransitionReady ==
    /\ PendingLane(tree, "transition")
    /\ Held => \E p \in DOMAIN tree : ~tree[p].hidden /\ \E n \in DOMAIN tree[p].q :
                   tree[p].q[n].lane = "transition" /\ tree[p].q[n].hook = "$deferred"

LOCAL TransitionLanes == {"transition"} \cup (IF Held THEN {"held"} ELSE {})

(* What is hidden renders only when React has no other update pending, not *)
(* even a transition that waits.                                           *)
LOCAL HiddenLanes == {"offscreen"} \cup (IF Held THEN {"held"} ELSE {})

\* The server's render is logged, then "hydrate", then the client's.
LOCAL HydrateRoot ==
    LET serverWorld == Given.props.world
        server == Renderer!ServerRender(Root, serverWorld)
        first == Renderer!HydrationRender(Root, world, serverWorld)
        differs == Renderer!Html(server.nodes, RootPath)
                       # Renderer!Html(first.nodes, RootPath)
        client == IF differs THEN Clean({"default"}) ELSE first
    IN IF /\ server.errored \/ first.errored \/ client.errored
          /\ Assert(FALSE, "A component that throws is not modelled under Hydrate")
       THEN FALSE ELSE
       Commit([client EXCEPT
                  !.mismatch = differs,
                  !.before = server.log \o <<[e |-> "hydrate", c |-> "", k |-> ""]>>],
              {"default"}, State(tree, world, tasks, log))

LOCAL Mount ==
    /\ status = "new"
    /\ IF Hydrates THEN HydrateRoot ELSE DoRender({"default"})

\* Suspense retries when what its content waited for is there.
LOCAL CanRetry ==
    /\ status = "mounted"
    /\ passive = <<>>
    /\ \E p \in DOMAIN tree :
          /\ tree[p].showing = "fallback"
          /\ ~tree[p].hidden
          /\ Clean({}).nodes[p].showing = "content"

LOCAL Retry == CanRetry /\ DoRender({})

LOCAL HiddenReady ==
    /\ ~PendingLane(tree, "sync")
    /\ ~PendingLane(tree, "default")
    /\ ~PendingLane(tree, "transition")
    /\ ~CanRetry
    /\ HiddenWork

\* The highest priority with work, rendered once no effects are pending.
LOCAL RenderPending ==
    /\ status = "mounted"
    /\ passive = <<>>
    \* React 19 renders pending default updates along with the sync ones.
    /\ \/ /\ PendingLane(tree, "sync")
          /\ DoRender(IF ReactMajor = 18 THEN {"sync"} ELSE {"sync", "default"})
       \/ /\ ~PendingLane(tree, "sync")
          /\ PendingLane(tree, "default")
          /\ DoRender({"default"})
       \/ /\ ~PendingLane(tree, "sync")
          /\ ~PendingLane(tree, "default")
          /\ TransitionReady
          /\ ~blocked
          /\ DoRender(TransitionLanes)
       \/ /\ HiddenReady
          /\ DoRender(HiddenLanes)

LOCAL Urgent ==
    \/ resume # <<>>
    \/ status = "mounted" /\ (PendingLane(tree, "sync") \/ (passive # <<>> /\ flushNow))

\* What a handler or a task does: flush, or what is left when it returns.
LOCAL Flushed(before, result, type, ctx, lane) ==
    LET s == Committer!Absorb(before, Unflushed(result), type, ctx,
                              IF Flushes(result) THEN "sync" ELSE lane)
    IN /\ tree' = s.tree
       /\ world' = s.world
       /\ tasks' = s.tasks
       /\ refs' = s.refs
       /\ eventListeners' = s.eventListeners
       /\ resume' = IF Flushes(result)
                    \* live: whether there was a tree to flush.
                    THEN <<[type |-> type, ctx |-> ctx, lane |-> lane,
                            live |-> status = "mounted",
                            then |-> result["$flush"]]>>
                    ELSE <<>>

\* flushSync has returned: the rest of its handler runs.
LOCAL Resume ==
    LET r == Head(resume)
        before == State(tree, world, tasks, log)
        result == Committer!Call(before, r.type, <<"flushed", r.then>>, r.ctx)
    IN /\ resume # <<>>
       \* React 18 throws out of flushSync what nothing caught, so the rest
       \* of the handler is skipped. React 19 reports it and returns.
       /\ IF ReactMajor = 18 /\ r.live /\ status = "unmounted"
          THEN resume' = <<>> /\ UNCHANGED <<tree, world, tasks, refs, eventListeners>>
          ELSE Flushed(before, result, r.type, r.ctx, r.lane)
       /\ UNCHANGED <<gens, passive, flushNow, blocked, status, log>>

LOCAL PassiveFirst == passive # <<>> /\ (flushNow \/ PendingLane(tree, "sync"))

\* What React does by itself. During a flushSync it does only synchronous
\* work, and no retry or transition.
Internal ==
    \* A task from before the first render can call flushSync: the render
    \* waits for the rest of it.
    \/ resume = <<>> /\ Mount /\ UNCHANGED resume
    \/ IF resume = <<>>
       THEN /\ IF PassiveFirst THEN FlushPassive
               ELSE FlushPassive \/ RenderPending \/ Retry
            /\ UNCHANGED resume
       ELSE IF PassiveFirst THEN FlushPassive /\ UNCHANGED resume
       ELSE IF status = "mounted" /\ PendingLane(tree, "sync")
       THEN RenderPending /\ UNCHANGED resume
       ELSE Resume

(* What an Env result, or a task of the world, runs as: it has no          *)
(* instance, so its tasks belong to the world.                             *)
LOCAL Outsider == "$world"
LOCAL OutsideCtx ==
    [self |-> [path |-> <<>>, gen |-> 0], props |-> NoProps, state |-> NoProps]

\* The state after an Env result: its world, updates, tasks and refs.
LOCAL Outside(result) ==
    LET mine == [result EXCEPT !.updates =
                    [n \in DOMAIN @ |->
                        IF @[n].fn = "$emit" THEN [@[n] EXCEPT !.from = "world"]
                        ELSE @[n]]]
        lane == IF "discrete" \in DOMAIN result THEN "sync" ELSE "default"
        s == Committer!Absorb(State(tree, world, tasks, log), mine, Outsider,
                              OutsideCtx, lane)
    IN [s EXCEPT !.tree = Committer!Notify(@, s.world)]

(* A transition's render yields between components, and the world can      *)
(* change then: `result` is what happens, after the render of a component  *)
(* whose node (its type and key) `At` accepts. If someone hears of it, the render is given up  *)
(* for the urgent one. If not, what renders later reads the new world, so  *)
(* that the screen can tear; useSyncExternalStore notices and React        *)
(* renders everything again at once. Not inside Suspense.                  *)
Tear(result, At(_)) ==
    /\ resume = <<>>
    /\ UNCHANGED resume
    /\ status = "mounted"
    /\ passive = <<>>
    /\ ~PendingLane(tree, "sync") /\ ~PendingLane(tree, "default")
    /\ TransitionReady
    /\ ~blocked
    /\ LET clean == Clean(TransitionLanes)
           heard == Outside(result)
       IN /\ heard.world # world
          /\ ~clean.abort
          /\ \E n \in DOMAIN clean.order :
                LET at == clean.order[n]
                    cut == [at |-> at, world |-> heard.world]
                    walk == Renderer!RenderTree(Root, TransitionLanes, world, cut)
                    redo == Renderer!RenderTree(Root, TransitionLanes,
                                                heard.world, Renderer!NoCut)
                    stale == \E p \in DOMAIN walk.nodes :
                                 Committer!Stale(walk.nodes[p], heard.world)
                IN /\ n < Len(clean.order)
                   /\ At(clean.nodes[at])
                   /\ IF heard.tree # tree
                      THEN /\ tree' = heard.tree
                           /\ world' = heard.world
                           /\ tasks' = heard.tasks
                           /\ refs' = heard.refs
                           /\ eventListeners' = heard.eventListeners
                           /\ log' = Log(SubSeq(walk.log, 1, walk.mark))
                           /\ UNCHANGED <<gens, passive, flushNow, blocked, status>>
                      ELSE Commit(IF stale THEN [redo EXCEPT !.log = walk.log \o @]
                                  ELSE walk,
                                  {"transition"}, heard)

----------------------------------------------------------------------------
(* What happens outside React: it waits while React has synchronous work.  *)

\* The handler `event` of the instance at `path`: a discrete event.
Dispatch(path, event) ==
    /\ status = "mounted"
    /\ ~Urgent
    /\ path \in DOMAIN tree
    /\ ~tree[path].hidden
    /\ event \in tree[path].events
    /\ LET node == tree[path]
           ctx == [self |-> [path |-> path, gen |-> node.gen],
                   props |-> node.el.props, state |-> node.state]
           result == Committer!Call(State(tree, world, tasks, log),
                                    node.type, <<"event", event>>, ctx)
       IN Flushed(State(tree, world, tasks, log), result, node.type, ctx, "sync")
    /\ UNCHANGED <<gens, passive, flushNow, blocked, status, log>>

\* The form at `path` is submitted.
SubmitForm(path) ==
    /\ status = "mounted"
    /\ ~Urgent
    /\ path \in DOMAIN tree
    /\ tree[path].type = "$form"
    /\ ~tree[path].hidden
    /\ LET form == tree[path].el.props
           self == [path |-> path, gen |-> tree[path].gen]
           before == State(tree, world, tasks, log)
           result == Committer!Call(before, form.owner, <<"submit", form.form>>, form.ctx)
           \* data tells one submit from the next, and is 0 when idle again.
           started == StartTransition(self, "pending", result.updates)
           sent == [result EXCEPT !.updates =
                        <<Set(self, "data", tree[path].state.data + 1),
                          Transition(Set(self, "data", 0))>> \o started]
           s == Committer!Absorb(before, sent, form.owner, form.ctx, "sync")
       IN /\ tree' = s.tree
          /\ world' = s.world
          /\ tasks' = s.tasks
          /\ refs' = s.refs
          /\ eventListeners' = s.eventListeners
    /\ UNCHANGED <<gens, passive, flushNow, blocked, status, log, resume>>

\* The n-th task finishes.
FinishTask(n) ==
    /\ ~Urgent
    /\ n \in DOMAIN tasks
    /\ LET task == tasks[n]
           rest == SubSeq(tasks, 1, n - 1) \o SubSeq(tasks, n + 1, Len(tasks))
           before == State(tree, world, rest, log)
           \* An action of useActionState, or any other task.
           action == IF task.pending = "" THEN <<"task", task.name, task.arg>>
                     ELSE <<"action", task.name, task.arg[1], task.arg[2]>>
           result == Committer!Call(before, task.type, action, task.ctx)
           done == IF task.pending = "" THEN [s |-> before, result |-> result]
                   ELSE Committer!FinishAction(before, task, result)
       IN Flushed(done.s, done.result, task.type, task.ctx, "default")
    /\ blocked' = FALSE
    /\ UNCHANGED <<gens, passive, flushNow, status, log>>

\* The world changes by itself: `result` is one of those Env offers.
Happen(result) ==
    /\ status = "mounted"
    /\ ~Urgent
    /\ UNCHANGED resume
    /\ LET s == Outside(result)
       IN /\ tree' = s.tree
          /\ world' = s.world
          /\ tasks' = s.tasks
          /\ refs' = s.refs
          /\ eventListeners' = s.eventListeners
    /\ blocked' = FALSE
    /\ UNCHANGED <<gens, passive, flushNow, status, log>>

External == \E result \in Env(world) : Happen(result)

\* root.unmount()
Unmount ==
    /\ status = "mounted"
    /\ ~Urgent
    /\ passive = <<>>
    /\ LET layout == Committer!Drop(tree, RootPath, "layout")
           s == Committer!RunOps(State(EmptyTree, world, tasks, log),
                       layout, "sync")
       IN /\ tree' = EmptyTree
          /\ world' = s.world
          /\ tasks' = s.tasks
          /\ refs' = s.refs
          /\ eventListeners' = s.eventListeners
          /\ log' = s.log
    /\ passive' = Committer!Drop(tree, RootPath, "passive")
    /\ flushNow' = TRUE
    /\ status' = "unmounted"
    /\ UNCHANGED <<gens, blocked, resume>>

----------------------------------------------------------------------------
Init ==
    /\ tree = EmptyTree
    /\ gens = EmptyTree
    /\ world = InitialWorld
    /\ tasks = IF Started
               THEN Committer!Tasks(OutsideCtx, Outsider, RootElement.props.tasks)
               ELSE <<>>
    /\ refs = EmptyTree
    /\ eventListeners = <<>>
    /\ passive = <<>>
    /\ flushNow = FALSE
    /\ blocked = FALSE
    /\ status = "new"
    /\ log = <<>>
    /\ resume = <<>>

Next ==
    \/ Internal
    \/ \E p \in DOMAIN tree : \E e \in tree[p].events : Dispatch(p, e)
    \/ \E p \in DOMAIN tree : SubmitForm(p)
    \/ \E n \in DOMAIN tasks : FinishTask(n)
    \/ External
    \/ \E result \in Env(world) : Tear(result, LAMBDA p : TRUE)

Spec == Init /\ [][Next]_vars /\ WF_vars(Internal)

----------------------------------------------------------------------------
(* For properties *)

\* React has nothing left to do by itself.
Quiescent ==
    /\ status # "new"
    /\ passive = <<>>
    /\ resume = <<>>
    /\ status = "mounted" =>
          /\ ~PendingLane(tree, "sync")
          /\ ~PendingLane(tree, "default")
          /\ TransitionReady => blocked
          /\ ~CanRetry
          /\ ~HiddenReady

\* Every mount and every task in flight makes a new state, so a component that
\* remounts or refetches forever needs this as a CONSTRAINT.
Bounded(maxMounts, maxTasks) ==
    /\ \A p \in DOMAIN gens : gens[p] <= maxMounts
    /\ Len(tasks) <= maxTasks

\* The visible instances of a component.
Instances(type) == {p \in DOMAIN tree : tree[p].type = type /\ ~tree[p].hidden}
StateOf(p) == tree[p].state
PropsOf(p) == tree[p].el.props
=============================================================================
