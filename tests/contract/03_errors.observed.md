<!-- written by tests/contract/run.py --write; do not edit -->

| Case | Behaviour | Interpreter prints | Ends with | Category | VM, JIT |
|---|---|---|---|---|---|
| E-01 | an error value: typeof, message, printing | error boom error: boom error: boom false true | — | language | same |
| E-02 | an error with a cause | outer inner nil nil | — | language | same |
| E-03 | the trace of an error | list | — | unspecified | same |
| E-04 | two errors with the same message are equal or not | false false<br>true | — | language | same |
| E-05 | ? returns (nil, error) from a function without a declared type | nil bad | — | language | same |
| E-06 | ? on a tuple ending in nil gives the value | [8, nil] | — | language | same |
| E-07 | ? on a plain value gives the value, a list included | 2 | — | language | same |
| E-08 | ? on a bare error value | tuple<br>nil only | — | language | same |
| E-09 | ? with a declared tuple of three | 3 nil nil bad | — | language | same |
| E-10 | ? with a declared return type that is the error alone | error bad | — | language | same |
| E-11 | ? at the top level ends the program | — | error: bad (propagated by '?' outside a function) | language | same |
| E-12 | ? keeps the same error value through several functions | deep nil | — | language | same |
| E-13 | an error that is not handled and not propagated is just a value | goes on tuple | — | language | same |
| E-14 | destructuring an error gives nil and the error | nil e | — | language | same |
| E-15 | destructuring a tuple with more or fewer names | 1 2 1 2 3 nil | — | language | same |
| E-16 | using a failed result without checking: a method on nil | — | access '.name' not applicable to 'nil' | language | same |
| E-17 | ?. on nil gives nil; ?? gives the default | nil nil default 3 false | — | language | same |
| E-18 | defer runs when the function returns, in reverse order | body<br>second deferred<br>first deferred<br>1 | — | language | same |
| E-19 | defer runs when ? propagates | cleanup<br>nil bad | — | language | same |
| E-20 | defer runs when a runtime error ends the program | cleanup | division by zero | language | same |
| E-21 | defer runs on panic | cleanup | panic: stop | language | same |
| E-22 | panic ends the program: text and exit code | — | panic: impossible state | language | same |
| E-23 | panic with a value that is not text | — | panic: {code: 7} | language | same |
| E-24 | a runtime error names the file and line of the failing operation | — | index 5 out of bounds (length 1) | language | same |
| E-25 | an error value from a native function: file not found | nil true error | — | language | same |
| E-26 | json.parse of bad text is an error value | nil true | — | language | same |
| E-27 | a wrong argument type to a native function ends the program | — | fs.readText: argument 1 must be str, got 'int' | language | same |
| E-28 | calling a value that is not a function | — | value of type 'int' is not callable | language | same |
| E-29 | a name that does not exist is refused before the program runs | — | variable 'undefinedName' is not defined | language | same |
| E-30 | an unknown method on a value | — | 'str' has no method 'nope' | language | same |
| E-31 | an unknown field of a struct | — | field or method 'y' does not exist on 'P' | language | same |
| E-32 | wrong number of arguments | 1 | — | language | same |
| E-33 | too many arguments | — | function 'f' expects at most 1 arguments, got 2 | language | same |
| E-34 | a non-exhaustive match | — | non-exhaustive match | language | same |
| E-35 | error() with a value that is not text | 42 | — | language | same |
| E-36 | ? inside a closure returns from the closure only | outer goes on: bad | — | language | same |
| E-37 | ? in a loop compiled by the JIT | nil at 40 | — | language | same |
