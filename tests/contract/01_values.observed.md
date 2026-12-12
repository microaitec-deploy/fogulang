<!-- written by tests/contract/run.py --write; do not edit -->

| Case | Behaviour | Interpreter prints | Ends with | Category | VM, JIT |
|---|---|---|---|---|---|
| V-01 | typeof of each fundamental value | nil bool int float str duration<br>list map fn struct error chan | — | language | same |
| V-02 | typeof of a tuple returned by a function | tuple | — | language | same |
| V-03 | an int literal at the edges of 64 bits | 9223372036854775807 -9223372036854775808 | — | language | same |
| V-04 | an int literal beyond 64 bits | — | integer '9223372036854775808' out of the 64-bit range | unspecified | same |
| V-05 | int + float promotes to float | 3.5 float 1.0 float | — | language | same |
| V-06 | int / int stays int and truncates toward zero | 3 -3 int 1 -1 1 | — | language | same |
| V-07 | int / float and float / int | 3.5 3.5 float | — | language | same |
| V-08 | str + int is refused | — | operator not applicable between 'str' and 'int' | language | same |
| V-09 | int + str is refused | — | operator not applicable between 'int' and 'str' | language | same |
| V-10 | str + str concatenates | ab str | — | language | same |
| V-11 | int() of text, float, bool | 10 error: cannot convert ' 10 ' to int 3 -3 error: cannot convert '0x10' to int | — | language | same |
| V-12 | int() of a text that is not a number is an error value | nil true<br>cannot convert 'x' to int | — | language | same |
| V-13 | int(true) | 1 0 | — | unspecified | same |
| V-13b | int(nil) | — | cannot convert 'nil' to int | unspecified | same |
| V-14 | float() of int and text | 10.0 float 1.5 1000.0 error: cannot convert '  2 ' to float | — | language | same |
| V-15 | float() of a text that is not a number is an error value | nil cannot convert 'x' to float | — | language | same |
| V-16 | int() of a float out of range, NaN and infinity | — | cannot convert NaN, infinity or a float out of the int range to int | runtime | same |
| V-16b | int() of NaN | — | cannot convert NaN, infinity or a float out of the int range to int | runtime | same |
| V-16c | int() of the largest float below 2**63 and of 2**63 | 9223372036854774784 | cannot convert NaN, infinity or a float out of the int range to int | runtime | same |
| V-17 | str() of each value | 1 1.0 1.5 true nil [1, a] {a: 1} | — | language | same |
| V-18 | how floats print | 1.0 0.30000000000000004 1e21 1e-7 100000000000000000000.0 0.3333333333333333 -0.0 | — | runtime | same |
| V-19 | NaN and infinity print and compare | NaN inf -inf false true true false | — | runtime | same |
| V-20 | truthiness: only false and nil are falsy | truthy<br>truthy<br>truthy<br>truthy<br>truthy<br>falsy<br>falsy | — | language | same |
| V-21 | ! on non-bool values | true false false true | — | language | same |
| V-22 | == across int and float | true false true true | — | language | same |
| V-23 | == across unrelated types is false, not an error | false false false false false | — | language | same |
| V-24 | lists and maps compare by structure | true true false | — | language | same |
| V-25 | structs compare by identity unless equals() is defined | true false true | — | language | same |
| V-26 | < between int and float, and between texts | true true true true true | — | language | same |
| V-27 | < between unrelated types is refused | — | cannot compare 'int' with 'str' | language | same |
| V-28 | < with nil is refused | — | cannot compare 'nil' with 'int' | language | same |
| V-29 | a missing map key reads as nil | nil nil 1 | — | language | same |
| V-30 | a list index out of bounds is a runtime error | — | index 2 out of bounds (length 2) | language | same |
| V-31 | negative list indices count from the end | 3 1 | — | language | same |
| V-32 | maps keep insertion order | {a: 2, k: 3, z: 9} [a, k, z] | — | language | same |
| V-33 | sized conversions wrap | 127 -128 127 0 255 -25536 4294967295 -2147483648 | — | language | same |
| V-34 | an annotation refuses a value of another type | — | type mismatch: parameter 'a' expects int, got str | language | same |
| V-35 | an int annotation refuses a float; a float annotation takes an int | 1.0 float | — | language | same |
| V-35b | an int annotation refuses a float | — | type mismatch: parameter 'a' expects int, got float | language | same |
| V-36 | a sized annotation refuses a value out of its range | 127 | type mismatch: parameter 'a' expects int8, got int out of range (int8 is -128..127) | language | same |
| V-37 | a return annotation is checked | — | type mismatch: function 'f' must return int, got str | language | same |
| V-38 | optional annotation takes nil | nil s | — | language | same |
| V-39 | durations: literals, arithmetic, typeof | 2s 1500ms 2500ms duration 4s true true | — | language | same |
| V-40 | duration with a number | — | operator not applicable between 'duration' and 'int' | unspecified | same |
| V-41 | text length counts characters, not bytes | 4 2 0 ç AÇÃO | — | language | same |
| V-42 | text index out of bounds | — | index 5 out of bounds (length 2) | language | same |
| V-43 | a tuple prints as a list, has len and index, and compares | [1, a] 2 a true | — | language | same |
| V-44 | destructuring follows the type | 1 nil [1, 2] nil nil boom 7 8 | — | language | same |
| V-45 | bool is not a number | — | operator not applicable between 'bool' and 'int' | language | same |
| V-46 | int("") and int of a float text | nil true nil true | — | language | same |
| V-47 | str of a float keeps it a float text; float text round-trips | 2.0 true 1e100 9223372036854775807 | — | runtime | same |
| V-48 | int() of a text beyond 64 bits is an error value | nil true | — | language | same |
| V-49 | bytes and buffer | buffer 3 104 195 | — | language | same |
| V-50 | char values of a text in a loop | a str 1<br>é str 1 | — | language | same |
