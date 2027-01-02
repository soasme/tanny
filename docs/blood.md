# Checking Blood code

**Experimental.** `tanny check` reads a [Blood](https://blood-lang.org)
package and checks it as it checks Python and TypeScript code: no flag, no
annotations. The reading can change, and it is not part of a release until the
maintainer says so. The program is not run, and Tanny does not parse Blood:
Blood's own compiler reads it, and Tanny reads what the compiler says.

It needs a Blood compiler, release 0.0.26 (`blood` on `PATH`, or the command in
`TANNY_BLOOD`), and refuses any other release, whose IR and printed types may mean
something else. Blood is pre-alpha and changes without notice. Tanny asks it three things, each in a copy of the package in a
temporary directory:

- `blood map` and `blood show`: the signatures of the functions, and the text the
  compiler prints of each type: the struct of the state, its enums, its refinements;
- `blood build --emit ir`: the IR the compiler lowers each function body to, with
  its overflow checks and traps. Loops, branches, `match`, calls and assertions are
  as the compiler built them, not as Tanny guesses them from the source;
- the same build of one more function for each field of the state, which sets only
  that field, so the compiler says where it keeps the field.

Tanny then writes a [Temporal IR](https://github.com/soasme/temporal-typing/blob/main/docs/ir.md)
document, as it does for TypeScript, and checks that. `tanny translate` prints the
TLA⁺ of it.

## What a package is

Blood has no mutable globals: a program passes its state as `mut s: S`. So:

- The **state** is the struct `S` that public functions take first as `mut`. Its
  fields are the variables; a field written `n: u64 = 0` starts at its default, and
  a field with no default is refused.
- Each such public function is an **action**. Tanny calls them in any order, and
  after every call it looks for a failing `assert`, or a trap of the compiler.
- A parameter needs a **domain**, the values Tanny calls the action with: a `bool`, an
  enum of plain variants, or a refinement of an integer,
  `type Small = u8 where self >= 1 && self <= 3`, whose `where` is `self` compared
  with a number by `<`, `<=`, `>`, `>=` or `==`, joined by `&&`. A bare `u8` has no
  domain, and is refused saying so.
- A function that is not an action, but an action calls, is **inlined**. Recursion is
  refused.
- `main` and the tests of the package are not read.

An example, `tests/blood/account_race/main.blood`: a withdrawal is approved in one
call and paid in another, and an approval forgets the ones before it.

```blood
namespace account_race

type Amount = u64 where self >= 1 && self <= 2

// a withdrawal is approved in one call and paid in another
pub struct Account { balance: u64 = 2, approved: u64 = 0 }

pub fn approve(mut a: Account, amount: Amount) {
    if a.balance >= amount {
        a.approved = a.approved + amount
    }
}

pub fn pay(mut a: Account) {
    assert a.approved <= a.balance
    a.balance = a.balance - a.approved
    a.approved = 0
}
```

```sh
tanny check tests/blood/account_race
```

```text
FAIL tests/blood/account_race/main.blood::account_race (extracted)  assertion pay at tests/blood/account_race/main.blood:15: assert at line 15
    1. init: balance=2, approved=0
    2. approve(amount=1) at tests/blood/account_race/main.blood:8: approved=1
    3. approve(amount=2) at tests/blood/account_race/main.blood:8: approved=3
    4. pay() at tests/blood/account_race/main.blood:14: assertion at tests/blood/account_race/main.blood:15
```

Blood itself agrees: a `test` that makes the three calls traps with
`assertion_failed in account_race.pay at main.blood:15`. Where an approval counts
the ones before it (`a.balance >= a.approved + amount`), the same command prints
`PASS tests/blood/account_fixed/main.blood::account_fixed (extracted)  6 states; approve.amount ∈ {1, 2}`.

The word `(extracted)` says, as for Python, that the package was read as code.
`check --json`, `--quiet`, `--workers`, `--timeout` and the other flags of `check`
work as they do for a document; a directory is checked package by package.
`--inductive`, `--replay` and `tanny mutate` do not read Blood, and say so: to run a
trace, write a `test` that makes its calls, and run `blood test`.

## What it reads

| Blood | Tanny |
| --- | --- |
| `u8`, `u16`, `u32`, `u64`, `bool` | state, parameters and results. A number above 2³¹ − 1 is more than TLC holds: an addition or a multiplication that reaches it is a `FAIL` as an overflow, which is a false alarm for a `u32` or a `u64` that holds one, and a constant above it is an `ERROR` |
| `enum E { A, B }` with no data | a field of the state, a parameter and a `match`: `FAIL` and `PASS` show `mode=Busy` |
| `type T = u8 where self <= 2` | the values of a parameter |
| `if`, `match`, `is`, `for`, `while`, `loop` and `continue(..)` | as the compiler lowers them. An action takes at most 1000 steps of its blocks, as a loop of Python or TypeScript does: a longer one is a `FAIL` that says which loop |
| `+`, `-`, `*`, `/`, `%`, comparisons, `&&`, `\|\|`, `!` | the compiler's own: an overflow, a subtraction below zero, a division by zero is a `FAIL runtime` |
| `assert cond` | a `FAIL assertion` on its line, with the calls that lead to it |
| a call to a function of the package | inlined |
| `requires` of an action | its guard: a call that breaks it is not made. Of a function an action calls, a call that breaks it is a `FAIL` |
| `ensures`, `defer` | as the compiler lowers them: an `ensures` that fails is a `FAIL runtime` |
| `std.sync.Atomic<u64>` (or `u8`, `u16`, `u32`, `bool`) in the state, with `load`, `store`, `fetch_add`, `fetch_sub` and `swap` | tasks that share the state: [below](#atomics-and-tasks) |

A runtime error of the compiler is on the line of the function, not of the
expression: the IR has no source lines.

## Atomics and tasks

Where the state has atomics, its functions are tasks that share it, and they take
it as a shared borrow, `pub fn reserve(s: Seats)`, not as `mut`. Tanny runs **two
tasks**. Each is idle, or in a call of a function; `start_reserve_1` starts a call
in task 1, and `step_1` runs it to the end of its next atomic operation. The tasks
interleave at the atomic operations, and only there: between two of them a task
cannot be seen by another. A race that needs three tasks is not found.

`tests/blood/seats_race`: each task reads the seat, and then takes it.

```blood
pub fn reserve(s: Seats) {
    let n = s.free.load(.SeqCst)
    if n > 0 {
        s.free.store(n - 1, .SeqCst)
        let _b = s.booked.fetch_add(1, .SeqCst)
    }
    assert s.booked.load(.SeqCst) <= 1
}
```

```sh
tanny check tests/blood/seats_race
```

```text
FAIL tests/blood/seats_race/main.blood::seats_race (extracted)  assertion step_1 at tests/blood/seats_race/main.blood:15: assert at line 15
    1. init: free=1, booked=0, t1_pc=0, t2_pc=0
    2. start_reserve_1() at tests/blood/seats_race/main.blood:9: t1_pc=1
    3. step_1() at tests/blood/seats_race/main.blood:9: t1_pc=9
    4. start_reserve_2() at tests/blood/seats_race/main.blood:9: t2_pc=1
    5. step_2() at tests/blood/seats_race/main.blood:9: t2_pc=9
    6. step_1() at tests/blood/seats_race/main.blood:9: free=0, t1_pc=10
    7. step_1() at tests/blood/seats_race/main.blood:9: booked=1, t1_pc=11
    8. step_2() at tests/blood/seats_race/main.blood:9: t2_pc=10
    9. step_2() at tests/blood/seats_race/main.blood:9: booked=2, t2_pc=11
    10. step_1() at tests/blood/seats_race/main.blood:9: t1_pc=12
    11. step_1() at tests/blood/seats_race/main.blood:9: assertion at tests/blood/seats_race/main.blood:15
```

`t1_pc` is where task 1 is, a number of the block of the compiler's IR; a trace
leaves out the locals of a task. `tests/blood/seats_fixed` takes the seat with one
`swap`, and passes. An atomic `fetch_add` or `fetch_sub` that wraps is a `FAIL`.

## What it refuses

Each is an `ERROR` with the line and the construct, and no verdict, never a `PASS`:

| Blood | Why |
| --- | --- |
| concurrency: `fork`, `scope`, `race`, `Mutex`, `Shared`, channels, `needs { std.tasks.Tasks }`, `compare_exchange`, and a state that has atomics and a function that takes it as `mut` | A function that is not a task runs to its end as one step, so a race inside one would be missed. Tanny will not give a `PASS` that holds only for callers one at a time |
| effects: `needs`, `provide`, `std.sys` | a service is the caller's, which Tanny does not model |
| `fails { E }` | a failure is a value the caller handles |
| collections, `str`, floats, signed integers, other structs, generics, closures | not read yet |
| a field of the state with no default, a parameter with no domain | there is no initial state or no call to make |
| more than one state struct in a package | one state for each package |

A race between the calls of a package is found, as `account_race` shows: the
calls are the actions, and Tanny tries them in every order. A race inside a call
is found only between atomic operations, as above.

## Trust

Tanny does not run the program, but the compiler may: it evaluates `comptime` code and
derives of the package and of its dependencies when it builds. Check a package in a
checkout you would `blood build` in; Tanny builds it with `--offline`, so it fetches no
dependency, and `TANNY_BLOOD` names the command it runs.

A `PASS` trusts the Blood compiler, whose IR Tanny reads, on top of what
[trust.md](trust.md) lists: the compiler's `nuw` and `nsw` (it proved that an
addition does not wrap) are taken as true, and the layout of the state is the one
the compiler's IR shows, found by a probe for each field.

The tests are `crates/tanny/tests/blood.rs`, with the programs of `tests/blood` and
their models in `tests/blood/expected`. They need the compiler at the release of
the goldens, skip without it, and fail without it where `TANNY_REQUIRE_BLOOD` is
set, as in CI. `BLESS=1` writes the goldens again.
