<!-- written by tests/contract/run.py --write; do not edit -->

| Case | Behaviour | Interpreter prints | Ends with | Category | VM, JIT |
|---|---|---|---|---|---|
| X-01 | a program that ends normally exits with 0, with nothing on stderr | done | — | language | same |
| X-02 | Fogu.exit(n) ends the program with that code | before | exit 3 | language | same |
| X-03 | Fogu.exit runs pending defers or not | — | exit 4 | language | same |
| X-04 | a runtime error at the top level: exit code | — | division by zero | language | same |
| X-05 | a panic in an fg task ends that task only; the program goes on and exits with 0 | main goes on | — | language | same |
| X-06 | a runtime error in an fg task ends that task only | main goes on | — | language | same |
| X-07 | the program ends when the top level ends, without waiting for tasks | main ends | — | language | same |
| X-08 | a task that is ready runs before the program ends or not | task ran<br>main ends | — | language | same |
| X-09 | every task blocked for ever: deadlock is detected | waiting | deadlock: all tasks are blocked waiting on channels | language | same |
| X-10 | a deadlock among tasks while main waits for them | — | deadlock: all tasks are blocked waiting on channels | language | same |
| X-11 | a send on a closed channel | — | send on a closed channel | language | same |
| X-12 | a receive from a closed channel gives nil | 5 nil nil | — | language | same |
| X-13 | closing a channel twice | after | — | language | same |
| X-14 | a send on a closed channel inside a task ends that task only | main goes on | — | language | same |
| X-16 | stack overflow inside a task | main goes on | — | language | same |
| X-17 | output written before a runtime error is kept, and in order | one<br>two | index 5 out of bounds (length 1) | language | same |
| X-18 | defer at the top level | — | 'defer' outside a function | language | same |
| X-19 | a panic inside a deferred function | — | panic: in defer | language | same |
| X-20 | return value of the program: an error returned by the last expression is ignored | — | — | language | same |
| X-21 | a panic while another task holds a defer | — | panic: main stops | language | same |
| X-22 | the program waits or not for a task blocked on a channel when main ends | main ends | — | language | same |
