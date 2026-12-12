<!-- written by tests/contract/run.py --write; do not edit -->

| Case | Behaviour | Interpreter prints | Ends with | Category | VM, JIT |
|---|---|---|---|---|---|
| T-01 | when a new fg task first runs | task<br>main first | — | language | same |
| T-02 | tasks started in order run in that order when the starter waits | 0<br>1<br>2<br>3<br>4 | — | language | same |
| T-03 | an unbuffered channel: the send waits for the receiver | sending<br>received 1<br>sent | — | language | same |
| T-04 | a buffered channel keeps order and blocks when full | sent 0<br>sent 1<br>receiving<br>got 0<br>got 1<br>sent 2<br>sent 3<br>got 2<br>got 3 | — | language | same |
| T-05 | for over a channel ends when it is closed | 3 | — | language | same |
| T-06 | len of a channel | 2 | — | language | same |
| T-07 | select takes the ready case; default when none is ready | b b<br>none ready | — | language | same |
| T-08 | what a new task reads from a variable its starter changes next | 1 | — | language | same |
| T-09 | a value sent on a channel is the same value, not a copy | [1, 2] | — | language | same |
| T-10 | a WaitGroup waits for every task | 10 | — | language | same |
| T-11 | a Mutex serves waiters in the order they asked | got 0<br>got 1<br>got 2<br>got 3 | — | language | same |
| T-12 | a worker has its own globals: nothing is shared | 101 102 0 | — | language | same |
| T-13 | what goes to a worker is copied | [1, 2] [1, 2, 9] | — | language | same |
| T-14 | a struct instance given to a worker call | — | Worker.call echo: argument: a value of type 'struct' cannot cross to another thread (numbers, text, bools, nil, buffers, lists, maps, tuples, errors and sync.Channel do) | language | same |
| T-15 | a function given to a worker call | — | Worker.call echo: argument: a value of type 'fn' cannot cross to another thread (numbers, text, bools, nil, buffers, lists, maps, tuples, errors and sync.Channel do) | language | same |
| T-16 | a runtime error inside a worker call is the call's error value | nil error: Worker.call bad: index 5 out of bounds (length 1)<br>1 | — | language | same |
| T-17 | a call to a function the worker does not have | nil error: Worker.call nope: the worker has no function 'nope' | — | language | same |
| T-18 | a worker whose source does not compile | nil true | — | language | same |
| T-19 | done after close: the reason, then closed; a call after close | closed 0 nil<br>nil error: Worker.call: the worker is closed | — | language | same |
| T-20 | calls from several tasks to one worker are served one at a time, in order | [0, 1, 2, 3] | — | language | same |
| T-21 | a sync.Channel carries copies between a worker and its creator | 3<br>0 10 20 | — | language | same |
| T-22 | time.sleep(0) and yielding: other tasks run | other<br>main | — | language | same |
