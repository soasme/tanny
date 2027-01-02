---------------------------- MODULE ReactElements ----------------------------
(***************************************************************************)
(* What a component is written with: elements, hooks' updates, effects and *)
(* the result of an effect or a handler.                                   *)
(***************************************************************************)
EXTENDS Integers, Sequences, TLC

(* Internal to React: f on these keys only, made without [x \in keys |-> f[x]]: *)
(* Manyan 0.38.0 may keep that as a function it cannot select a .field of.     *)
RECURSIVE RestrictRecord(_, _)
RestrictRecord(f, keys) ==
    IF keys = {} THEN <<>>
    ELSE LET k == CHOOSE x \in keys : TRUE
         IN (k :> f[k]) @@ RestrictRecord(f, keys \ {k})

----------------------------------------------------------------------------
(* Elements: what Render returns as children. *)

\* A key of "" is no key: the element is matched by its position.
NoKey == ""
NoProps == [none |-> TRUE]

KeyedElement(type, key, props) ==
    [type |-> type, key |-> key, props |-> props, memo |-> FALSE,
     fallback |-> <<>>, children |-> <<>>]

Element(type, props) == KeyedElement(type, NoKey, props)

\* The element of a component wrapped in React.memo.
Memo(element) == [element EXCEPT !.memo = TRUE]

\* `false` in JSX: nothing, but it keeps its position among its siblings.
Hole == Element("$hole", NoProps)

\* <Suspense key={key} fallback={fallback}>{children}</Suspense>
Suspense(key, fallback, children) ==
    [KeyedElement("$suspense", key, NoProps) EXCEPT
        !.fallback = fallback, !.children = children]

\* Text on the page. Only Text and Host elements make up the HTML that server
\* rendering and hydration compare.
Text(value) == KeyedElement("$text", NoKey, [value |-> value])

(* RootElement <- Hydrate(serverWorld, element): the server renders element *)
(* to HTML reading serverWorld, and hydrateRoot() then takes it over, with  *)
(* InitialWorld. A store's server snapshot is that of serverWorld. If the   *)
(* HTML differs, React renders the root again from nothing and calls        *)
(* onRecoverableError: Do gets <<"recoverableError">> for the root.         *)
Hydrate(serverWorld, element) ==
    [KeyedElement("$hydrate", NoKey, [world |-> serverWorld])
        EXCEPT !.children = <<element>>]

(* RootElement <- WithTasks(<<Task(name, arg), ...>>, element): work that  *)
(* was started before root.render(), such as the storage.getItem of a      *)
(* store created at module level. It can finish before the first render or *)
(* at any time after. It belongs to the world: Do gets                     *)
(* <<"task", name, arg>> with "$world" as the type.                        *)
WithTasks(tasks, element) ==
    [KeyedElement("$tasks", NoKey, [tasks |-> tasks]) EXCEPT !.children = <<element>>]

----------------------------------------------------------------------------
(* What Render returns. *)

\* events: the names of the handlers this render attaches.
Output(children, effects, events) ==
    [suspend |-> FALSE, error |-> FALSE, children |-> children,
     effects |-> effects, events |-> events]

\* The component reads something that is not ready (use(), React.lazy).
Suspend == [suspend |-> TRUE, error |-> FALSE, children |-> <<>>,
            effects |-> <<>>, events |-> {}]

(* The component throws while it renders. The nearest class with           *)
(* "getDerivedStateFromError" above it catches: see ClassState. Without    *)
(* one, the whole tree is removed. A render that throws is not in the log. *)
Throw == [Suspend EXCEPT !.suspend = FALSE, !.error = TRUE]

(* Effects. deps is the dependency array as a sequence: <<>> runs on mount *)
(* only. The order in the sequence is the order of the hooks.              *)
LayoutEffect(id, deps) ==
    [kind |-> "layout", id |-> id, deps |-> deps, always |-> FALSE, tag |-> ""]
PassiveEffect(id, deps) == [LayoutEffect(id, deps) EXCEPT !.kind = "passive"]
(* useInsertionEffect. It runs in the commit before refs are attached and   *)
(* layout effects are set up. The commit takes one component at a time,     *)
(* children first: its insertion cleanups and setups, then its layout       *)
(* cleanups. StrictMode does not replay it, and Suspense and Activity leave *)
(* it in place when they hide the component. A deleted component's cleanups *)
(* run before its layout cleanups on React 19, and in hook order on React   *)
(* 18, which skips them if Suspense was hiding it. It must not update state.*)
InsertionEffect(id, deps) == [LayoutEffect(id, deps) EXCEPT !.kind = "insertion"]
(* useEffectEvent, React 19.2 and later: list UseEffectEvent among the      *)
(* effects of Output. A commit that renders the component gives its effect  *)
(* events that render's closure before it runs any effect or cleanup. In    *)
(* Do, EffectEventCtx(ctx) is what such a function reads: self, props and   *)
(* state of the latest committed render, for the body written in place of   *)
(* the call, with the refs as they are now. It stays after the component is *)
(* gone. ReactMajor = 18 fails the check.                                   *)
UseEffectEvent ==
    [LayoutEffect("$event", <<>>) EXCEPT !.kind = "event", !.always = TRUE]
EffectEventCtx(ctx) ==
    IF Assert("$event" \in DOMAIN ctx.refs,
              "EffectEventCtx needs UseEffectEvent among the effects of the component")
    THEN ctx.refs["$event"] @@ [refs |-> ctx.refs]
    ELSE ctx
\* An effect with no dependency array runs after every render.
EveryRender(effect) == [effect EXCEPT !.always = TRUE]

(* A ref callback, ref={callback}. It attaches and detaches as a layout    *)
(* effect does: Do gets <<"setup", id>> for the call with the element and  *)
(* <<"cleanup", id>> for the call with null. deps are those of its         *)
(* useCallback; wrap it in EveryRender for a function written inline.      *)
RefCallback(id, deps) == [LayoutEffect(id, deps) EXCEPT !.tag = "ref"]
\* One that returns a cleanup, which <<"cleanup", id>> then stands for.
\* React 19 only: ReactMajor = 18 fails the check.
RefCallbackWithCleanup(id, deps) == [RefCallback(id, deps) EXCEPT !.tag = "ref+cleanup"]

(* createPortal(children, container, key). The children are part of this   *)
(* tree: effects, context, errors and Suspense follow it as for any other. *)
(* Which container they are in is not modelled; the key names it.          *)
Portal(key, children) ==
    [KeyedElement("$portal", key, NoProps) EXCEPT !.children = children]

(* <form action={...}>{children}</form>, React 19. Submitting it runs       *)
(* Do(type, <<"submit", name>>, ctx, world) of the component that rendered  *)
(* it, in a transition, as React calls a form action. An action that awaits *)
(* lists an Action task in its result. UseFormStatus is useFormStatus's     *)
(* `pending`: TRUE below a form whose action is running, else FALSE.        *)
Form(name, children) ==
    [KeyedElement("$form", NoKey, [form |-> name]) EXCEPT !.children = children]
UseFormStatus(name) ==
    [kind |-> "context", name |-> name, context |-> "$formStatus",
     default |-> [pending |-> FALSE, data |-> 0]]

(* <Activity mode={mode}>{children}</Activity>, mode "visible" or "hidden". *)
(* React 19 only: ReactMajor = 18 fails the check. A hidden subtree keeps   *)
(* its state, has no effects or refs set up, and renders after everything   *)
(* else.                                                                    *)
Activity(mode, children) ==
    [KeyedElement("$activity", NoKey, [mode |-> mode]) EXCEPT !.children = children]

\* <Context.Provider value={value}>{children}</Context.Provider>
Provider(context, value, children) ==
    [KeyedElement("$provider", NoKey, [context |-> context, value |-> value])
        EXCEPT !.children = children]

\* A DOM element with a ref callback, such as <div ref={ref}>{children}</div>.
Host(ref, children) ==
    [KeyedElement("$host", NoKey, [ref |-> ref]) EXCEPT !.children = children]

----------------------------------------------------------------------------
(* State updates. self is ctx.self, the instance that owns the hook. *)

\* No instance: what a field of world or state that is to hold a ctx.self holds
\* until then. TLC compares it with one, which it cannot do with "none" or 0.
\* No instance is ever this one, so an update to it is dropped.
NoInstance == [path |-> <<>>, gen |-> 0]

\* setHook(value)
Set(self, hook, value) ==
    [to |-> self, hook |-> hook, fn |-> "set", arg |-> value, trans |-> FALSE,
     eager |-> TRUE]

\* setHook(old => Apply(fn, old, arg))
Update(self, hook, fn, arg) ==
    [to |-> self, hook |-> hook, fn |-> fn, arg |-> arg, trans |-> FALSE,
     eager |-> TRUE]

\* dispatch(action) of useReducer: the next state is Apply(reducer, old,
\* action), worked out when the component renders. So unlike setHook, a
\* dispatch that changes nothing is not dropped at once: it always renders.
Reduce(self, hook, reducer, action) ==
    [Update(self, hook, reducer, action) EXCEPT !.eager = FALSE]

\* The same update made inside startTransition.
Transition(update) == [update EXCEPT !.trans = TRUE]

\* const [isPending, startTransition] = useTransition(): isPending is a field
\* of InitState that starts FALSE, and this is startTransition(() => updates).
StartTransition(self, isPending, updates) ==
    <<Set(self, isPending, TRUE),
      Transition(Set(self, isPending, FALSE))>>
    \o [i \in DOMAIN updates |-> Transition(updates[i])]

----------------------------------------------------------------------------
(* Refs, useRef. ref.current is read when the code runs, not when the      *)
(* component rendered: ReadRef in Do sees the latest SetRef.              *)

\* ref.current = value, among the updates of a Result.
SetRef(self, name, value) ==
    [to |-> self, hook |-> name, fn |-> "$ref", arg |-> value]

\* ref.current, for a useRef(initial). ctx is the one Do was given.
ReadRef(ctx, name, initial) ==
    IF name \in DOMAIN ctx.refs THEN ctx.refs[name] ELSE initial

----------------------------------------------------------------------------
(***************************************************************************)
(* A ref passed to a component: forwardRef, or the ref prop of React 19.   *)
(* The parent renders WithRef(element, "r"), and the child finds it as      *)
(* props.ref, to use or to pass on as [ref |-> props.ref]. The child lists  *)
(* ImperativeHandle(id, ForwardedRef(props), deps) among its effects, in    *)
(* hook order. ReadRef(ctx, "r", NoHandle) in the parent is then the        *)
(* handle, and its ctx that of the render that made it, so                  *)
(* handle.ctx.state.n is what a method closing over n returns. To call a    *)
(* method, put Invoke(handle, method, arg) among the updates: the child's   *)
(* Do gets <<"method", id, method, arg>> with that ctx. On NoHandle it does *)
(* nothing, as ref.current?.method() does.                                  *)
(***************************************************************************)
WithRef(element, name) == [element EXCEPT !.props = ("$ref" :> name) @@ @]

NoRef == [none |-> TRUE]
NoHandle == [none |-> TRUE]

ForwardedRef(props) == IF "ref" \in DOMAIN props THEN props.ref ELSE NoRef

\* useImperativeHandle. React adds the ref to the dependency array.
ImperativeHandle(id, ref, deps) ==
    [LayoutEffect(id, Append(deps, ref)) EXCEPT !.tag = "handle"]

Invoke(handle, method, arg) ==
    [fn |-> "$invoke", handle |-> handle, method |-> method, arg |-> arg]

----------------------------------------------------------------------------
(* Hooks whose value a render works out. InitState returns them with the   *)
(* state, WithHooks([items |-> <<>>], <<UseMemo("total", <<"items">>)>>),  *)
(* and each gets a field of the state, in that order.                      *)
WithHooks(state, hooks) == state @@ ("$hooks" :> hooks)

(* useId. The value stands for React's string: it can be compared, passed   *)
(* down and listed in deps, and it is the same on the server and after      *)
(* hydration. An instance keeps it, and no other instance, or a later one   *)
(* at the same place, has it. Its text is not modelled.                     *)
UseId(name) == [kind |-> "id", name |-> name]

(***************************************************************************)
(* A class component. InitState returns this.state through ClassState, with *)
(* the names of the methods the class defines, out of                       *)
(* "getDerivedStateFromProps", "shouldComponentUpdate",                     *)
(* "componentDidMount", "componentDidUpdate" and "componentWillUnmount".    *)
(* this.setState is Set and Update, one for each field. Do gets             *)
(* <<"componentDidMount">>, <<"componentDidUpdate", prevProps, prevState>>  *)
(* or <<"componentWillUnmount">>, and ctx.props and ctx.state are           *)
(* this.props and this.state as they are now. (A task that finishes after   *)
(* the instance is gone sees those of the render that started it.)          *)
(* The two others go through Apply, with t the type:                        *)
(*   Apply("getDerivedStateFromProps", state, [type |-> t, props |-> p])    *)
(*     is the whole next state.                                             *)
(*   Apply("shouldComponentUpdate",                                         *)
(*         [type |-> t, props |-> this.props, state |-> this.state],        *)
(*         [props |-> nextProps, state |-> nextState])  is TRUE or FALSE.   *)
(* A class is an error boundary with "getDerivedStateFromError", where     *)
(*   Apply("getDerivedStateFromError", state, [type |-> t, props |-> p])    *)
(* is the next state, and may define "componentDidCatch".                  *)
(***************************************************************************)
ClassState(state, methods) == state @@ ("$class" :> methods)

\* React's own effect for the lifecycle methods of a class.
ClassEffect(prev) ==
    [EveryRender(LayoutEffect("class", prev)) EXCEPT !.tag = "class"]

(* useMemo. The value is Apply(name, state, props), and deps are the names *)
(* of the state and prop fields in the dependency array: a name that is    *)
(* missing leaves the value stale, as it does in React.                    *)
UseMemo(name, deps) == [kind |-> "memo", name |-> name, deps |-> deps]

\* useContext(context), where createContext(default) made the context.
UseContext(name, context, default) ==
    [kind |-> "context", name |-> name, context |-> context, default |-> default]

\* useSyncExternalStore. getSnapshot is Apply(name, world, props), and deps,
\* as for UseMemo, are those of the useCallback around subscribe. React
\* subscribes by itself: Do is not called, and a change of the world that
\* gives another snapshot renders the component at once. When subscribing
\* or unsubscribing does something, list StoreSubscription among the effects.
UseSyncExternalStore(name, deps) == [kind |-> "store", name |-> name, deps |-> deps]

(* The subscribe of the UseSyncExternalStore called name, listed among the  *)
(* effects of Output where the hook is called: React subscribes in a        *)
(* passive effect, in hook order. Do gets <<"setup", name>> for subscribe   *)
(* and <<"cleanup", name>> for the unsubscribe it returned, at the deps the *)
(* hook declares. A change of the world renders the instance at once only   *)
(* between the two; after the setup React reads the snapshot again. Wrap it *)
(* in EveryRender for a subscribe function written inline. List it in every *)
(* render, as a hook is called in every render.                             *)
StoreSubscription(name) == [PassiveEffect(name, <<>>) EXCEPT !.tag = "subscribe"]

(* useDeferredValue of the state or prop field `of`: an urgent render      *)
(* keeps the old value, and a transition-priority render follows.          *)
UseDeferredValue(name, of) == [kind |-> "deferred", name |-> name, of |-> of, initial |-> <<>>]
\* With the initialValue argument, which the first render returns. React 19
\* only: ReactMajor = 18 fails the check.
UseDeferredValueFrom(name, of, initial) ==
    [UseDeferredValue(name, of) EXCEPT !.initial = <<initial>>]

----------------------------------------------------------------------------
(* What an effect, a cleanup or a handler does, returned by Do. *)

Result(world, updates, tasks) ==
    [world |-> world, updates |-> updates, tasks |-> tasks, cancel |-> {}]
Nothing(world) == Result(world, <<>>, <<>>)

\* Also give up this instance's tasks in flight that are in `tasks`: what an
\* AbortController or a `let ignore` flag does in a cleanup.
Cancel(result, tasks) == [result EXCEPT !.cancel = tasks]

(* An Env result that a discrete event of the browser causes, such as a    *)
(* click or the end of a touch: its updates, and those of its listeners,   *)
(* are urgent, as a handler's are. Without it they have the default        *)
(* priority, as those of a storage event, a timer or a message.            *)
Discrete(result) == [discrete |-> TRUE] @@ result

\* Asynchronous work (a fetch, a timer) that finishes later, in any order.
\* When it does, Do gets <<"task", name, arg>> with the ctx that started it,
\* so it sees the props and state of that render: a JavaScript closure.
Task(name, arg) == [name |-> name, arg |-> arg, action |-> FALSE, pending |-> ""]

(* What an async startTransition callback does after its await, as a task.  *)
(* List it beside the updates of StartTransition. While one is in flight,   *)
(* React 19 holds every transition back. Updates made when it finishes are  *)
(* urgent unless wrapped in Transition, as in React.                        *)
Action(name, arg) == [Task(name, arg) EXCEPT !.action = TRUE]

(* flushSync(() => { updates }), in a handler or a task. Do returns         *)
(* FlushSync(result, then), where result is what happens up to the end of   *)
(* the callback. React renders and commits its updates, with their layout   *)
(* and passive effects, and then Do gets <<"flushed", then>> for the rest   *)
(* of the handler, with the same ctx: the props and state of the old        *)
(* render, and the refs and the world as they are by then. The rest may     *)
(* flush again. Every update in result is flushed, also one that a task     *)
(* makes before flushSync, which React 18 would leave for later.            *)
FlushSync(result, then) == result @@ ("$flush" :> then)
Flushes(result) == "$flush" \in DOMAIN result
Unflushed(result) == [f \in DOMAIN result \ {"$flush"} |-> result[f]]

----------------------------------------------------------------------------
(* useOptimistic and useActionState. React 19 only: ReactMajor = 18 fails  *)
(* the check.                                                              *)

\* useOptimistic(value) of the state or prop field `of`.
UseOptimistic(name, of) == [kind |-> "optimistic", name |-> name, of |-> of]

\* addOptimistic(arg): the value shows Apply(reducer, value, arg) until the
\* transition around it commits.
AddOptimistic(self, name, reducer, arg) ==
    Update(self, name, "$optimistic", <<reducer, arg>>)

(* const [name, dispatch, isPending] = useActionState(action, initial):     *)
(* name and isPending are fields of InitState, and this is dispatch(arg)    *)
(* inside a transition. Actions run one at a time. When one finishes, Do    *)
(* gets <<"action", name, previous, arg>> and returns the next state as     *)
(* Set(ctx.self, name, next).                                              *)
DispatchAction(self, name, isPending, arg) ==
    Update(self, name, "$action", <<isPending, arg>>)

----------------------------------------------------------------------------
(***************************************************************************)
(* Events of the world that code listens for: addEventListener on window,  *)
(* an observer's callback, a socket. Listen and Unlisten go among the      *)
(* updates of a Result, as addEventListener and removeEventListener in a   *)
(* setup and its cleanup, and DispatchEvent is the event: among those of an Env     *)
(* result, or of any other, as window.dispatchEvent. Each listener's Do    *)
(* then gets <<"event", name>>, one after the other in the order they      *)
(* started to listen, with the ctx that listened: its props and state are  *)
(* those of that render, as for the closure given to addEventListener. A   *)
(* handler that React keeps current reads a ref. A listener that is not    *)
(* removed stays, also when its instance is gone.                          *)
(***************************************************************************)
Listen(self, name) == [fn |-> "$listen", hook |-> "$listener", to |-> self, name |-> name]
Unlisten(self, name) == [Listen(self, name) EXCEPT !.fn = "$unlisten"]
\* `from` is who dispatched: React's code, the world, or a listener of the world's.
DispatchEvent(name) == [fn |-> "$emit", hook |-> "$listener", name |-> name, from |-> "react"]

----------------------------------------------------------------------------
(* Defaults for constants a component does not use: Apply <- NoUpdaters,   *)
(* Env <- NoEnv.                                                           *)
NoUpdaters(fn, value, arg) == value
NoEnv(world) == {}
=============================================================================
