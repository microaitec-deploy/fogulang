<!-- written by tests/contract/run.py --write; do not edit -->

| Case | Behaviour | Interpreter prints | Ends with | Category | VM, JIT |
|---|---|---|---|---|---|
| N-01 | int + int beyond 64 bits ends the program | 9223372036854775807 | integer overflow | language | same |
| N-02 | int - int beyond 64 bits | — | integer overflow | language | same |
| N-03 | int * int beyond 64 bits | — | integer overflow | language | same |
| N-04 | negating the smallest int | — | integer overflow | language | same |
| N-05 | the smallest int divided by -1 | — | integer overflow | language | same |
| N-06 | the smallest int remainder -1 | 0 | — | language | same |
| N-07 | int division by zero | — | division by zero | language | same |
| N-08 | int remainder by zero | — | division by zero | language | same |
| N-09 | float division by zero gives infinity or NaN, not an error | inf -inf NaN inf inf | — | language | same |
| N-10 | float remainder by zero | NaN 1.5 -1.5 | — | language | same |
| N-11 | float arithmetic beyond its range gives infinity, not an error | inf -inf 0.0 | — | language | same |
| N-12 | int ** int beyond 64 bits | 4611686018427387904 -9223372036854775808 | integer overflow | language | same |
| N-13 | int ** negative int is refused | — | negative integer exponent in '**' (use float) | language | same |
| N-14 | ** with floats, and right associativity | 0.5 1.4142135623730951 1 1.0 512 int float | — | language | same |
| N-15 | shifts: by 63, by 64 and beyond | 4611686018427387904 -9223372036854775808 0 0 -2 | — | language | same |
| N-16 | right shifts keep the sign | -4 -1 -1 0 -1 | — | language | same |
| N-17 | a negative shift count is refused | — | negative shift count | language | same |
| N-18 | bit operators on negative ints | -2 255 -1 -9223372036854775808 -1 -9223372036854775808 | — | language | same |
| N-19 | += overflows like + | — | integer overflow | language | same |
| N-20 | a loop counter that overflows | 9223372036854775807 | integer overflow | language | same |
| N-21 | int to float loses precision above 2**53 without an error | 9007199254740992.0 9223372036854775808.0 true | — | language | same |
| N-22 | int + float at the limit promotes and does not overflow | 9223372036854775808.0 -9223372036854775808.0 float | — | language | same |
| N-23 | comparing a large int with a float | false false true | — | language | same |
| N-24 | math functions at the limits | 5 NaN -1 3 -3 1 2.0 -0.0 | — | runtime | same |
| N-25 | math.abs of the smallest int | — | integer overflow | runtime | same |
| N-26 | a sized return annotation refuses a result out of its range (text of the error) | 127 | type mismatch: function 'f' must return int8, got int out of range (int8 is -128..127) | language | DIFFER: jit, vm, vm-nojit |
| N-26b | the line reported for a value refused by a return annotation | — | type mismatch: function 'f' must return int, got str | unspecified | DIFFER: vm, vm-nojit |
| N-27 | a sized local declared with an annotation | 255<br>256 | — | language | same |
| N-28 | a sized list refuses a value out of range | [1, 2, 255] | type mismatch: a list<u8> holds u8, got int out of range (u8 is 0..255) | language | same |
| N-29 | recursion without end stops with an error, not a crash | — | stack overflow (recursion too deep) | language | same |
| N-30 | durations overflow | — | integer overflow | language | same |
| N-31 | unary minus on a literal at the edge and float negative zero | -9223372036854775808 true -inf | — | language | same |
| N-32 | int() and float() of each other at the limits | — | cannot convert NaN, infinity or a float out of the int range to int | language | same |
| N-33 | an overflow inside a task ends the program too | after | — | language | same |
