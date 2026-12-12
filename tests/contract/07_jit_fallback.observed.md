<!-- written by tests/contract/run.py --write; do not edit -->

| Case | Behaviour | Interpreter prints | Ends with | Category | VM, JIT |
|---|---|---|---|---|---|
| J-01 | a function compiled for ints, then called with floats | 3724 4.0 2.0 float | — | language | same |
| J-02 | then with texts: the same error as the interpreter | — | operator not applicable between 'str' and 'int' | language | same |
| J-03 | then with nil | — | operator not applicable between 'nil' and 'int' | language | same |
| J-04 | an overflow in compiled code: the line of the operation | — | integer overflow | language | same |
| J-05 | a loop whose values change type half way | 1560.5 float | — | language | same |
| J-06 | a loop that meets a text half way: what was done before the error stays done | 41 780 | — | language | same |
| J-07 | side effects inside a compiled loop happen once and in order | 435 30 0 29 | — | language | same |
| J-08 | division by zero in a compiled loop: the iterations before it are kept | 24 | — | language | same |
| J-09 | recursion deep in compiled code ends with the same error | — | stack overflow (recursion too deep) | language | same |
| J-10 | a compiled function redefined by a closure variable of another type | 2597<br>3.0 float | operator not applicable between 'int' and 'str' | language | same |
| J-11 | a float written in a call to a function annotated int is refused before the program runs | — | type mismatch: parameter 'a' expects int, got float | language | same |
| J-12 | match and ranges in compiled code agree at the edges | 42 -3 3 -3 | — | language | same |
