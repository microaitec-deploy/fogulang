<!-- written by tests/contract/run.py --write; do not edit -->

| Case | Behaviour | Interpreter prints | Ends with | Category | VM, JIT |
|---|---|---|---|---|---|
| C-01 | a const name cannot be assigned again | — | cannot assign to 'x' because it is a const binding | language | same |
| C-02 | a list held by a const is frozen | — | cannot change a value held by a const | language | same |
| C-03 | an index write to a frozen list | — | cannot change a value held by a const | language | same |
| C-04 | a map held by a const is frozen: field and index writes | — | cannot change a value held by a const | language | same |
| C-05 | a new key on a frozen map | — | cannot change a value held by a const | language | same |
| C-06 | everything reachable is frozen | — | cannot change a value held by a const | language | same |
| C-07 | frozen through another name | — | cannot change a value held by a const | language | same |
| C-08 | frozen inside a function that receives it | — | cannot change a value held by a const | language | same |
| C-09 | a copy is a new value | [1, [2]] [1, [2], 3] | — | language | same |
| C-10 | a shallow copy still shares the frozen inner values | — | cannot change a value held by a const | language | same |
| C-11 | deepClone gives a value that can change everywhere | [1, [2]] [1, [2, 9]] | — | language | same |
| C-12 | a struct instance held by a const is frozen | — | cannot change a value held by a const | language | same |
| C-13 | a method that changes this on a frozen instance | — | cannot change a value held by a const | language | same |
| C-14 | reads of a frozen value are unchanged | 2 2 [a, b] [2, 4] true | — | language | same |
| C-15 | a let variable holding a value is not frozen | [1, 2] {a: 1, b: 2} | — | language | same |
| C-16 | const [a, b] = ... freezes what it takes | — | cannot change a value held by a const | language | same |
| C-17 | let [a, b] = ... does not | [1, 9] [2] | — | language | same |
| C-18 | a loop variable and a parameter are not const declarations | [5, 1] | — | language | same |
| C-19 | not frozen: a channel, a buffer, a function held by a const | 1 9 | — | language | same |
| C-20 | a value frozen once stays frozen after the const goes out of scope | — | cannot change a value held by a const | language | same |
| C-21 | assigning a frozen value to a let does not unfreeze it | — | cannot change a value held by a const | language | same |
| C-22 | a let name can take another value and another type | [1] | — | language | same |
| C-23 | a write to a frozen list inside a compiled loop | [48, 49, 47] | cannot change a value held by a const | language | same |
| C-24 | += on a field of a frozen map, and on a const number | — | cannot change a value held by a const | language | same |
| C-25 | compound assignment to a const number | — | cannot assign to 'n' because it is a const binding | language | same |
| C-26 | a const in a module frozen for whoever imports it (same file: a closure) | — | cannot change a value held by a const | language | same |
| C-27 | sort, reverse and friends on a frozen list | [1, 2, 3] [3, 1, 2]<br>[3, 1, 2] | — | language | same |
| C-28 | pop and clear on a frozen list | — | cannot change a value held by a const | language | same |
| C-29 | a frozen value sent on a channel arrives frozen or not | — | cannot change a value held by a const | language | same |
| C-30 | redeclaring a name in the same scope | — | 'a' is already declared in this scope | language | same |
| C-31 | shadowing in an inner scope is allowed | 3<br>1 | — | language | same |
