# The TypeScript you can write (the dialect)

MTSC-1 understands a useful part of TypeScript. This page lists **everything it
understands**, with a tiny example for each. If you write something it does not
understand yet, it tells you with a clear error (it never silently does the
wrong thing).

> Types you write (like `: number`) are **allowed and ignored**. They help your
> editor, but the board does not check them yet.

## Values

| Kind | Example |
|---|---|
| Number | `let x: number = 42;` and `let y = 0.1 + 0.2;` |
| Boolean | `let ok = true;` |
| String | `let name = "Pico";` |
| undefined | `let z = undefined;` |

Numbers follow the normal computer rules. For example `0.1 + 0.2` is
`0.30000000000000004` — exactly like in a browser.

## Variables

```ts
let count = 0;        // can change
const max = 10;       // does not change
count = count + 1;    // assignment
```

## Math and logic

```ts
let a = 2 + 3 * 4;    // 14 (times before plus)
let b = (2 + 3) * 4;  // 20
let c = 2 ** 10;      // 1024 (power)
let d = 17 % 5;       // 2 (remainder)
let e = -a;           // minus
let f = !true;        // not  -> false
```

Compare and combine:

```ts
3 < 5      // true
5 >= 5     // true
2 === 2    // true (equal)
2 !== 3    // true (not equal)
true && (1 < 2)   // and
false || (2 <= 2) // or
```

## Strings

```ts
console.log("hello");           // prints: hello
console.log("duty = " + 512);   // prints: duty = 512
let msg = "x=" + 1 + " ok=" + true;  // "x=1 ok=true"
```

You can join strings with numbers and true/false using `+`.

## If / else

```ts
let x = 7;
if (x > 5) {
    console.log("big");
} else {
    console.log("small");
}
```

## While loops

```ts
let i = 0;
while (i < 5) {
    console.log(i);   // 0 1 2 3 4
    i = i + 1;
}
```

A `while (true) { ... }` loop is fine on the board — it cannot freeze it.

## Functions

```ts
function add(a, b) {
    return a + b;
}
console.log(add(2, 3));   // 5
```

Functions can call themselves (recursion):

```ts
function fact(n) {
    if (n <= 1) { return 1; }
    return n * fact(n - 1);
}
console.log(fact(5));     // 120
```

## Classes

```ts
class Counter {
    constructor(start) {
        this.n = start;       // a field
    }
    inc(by) {
        this.n = this.n + by; // a method using this
        return this.n;
    }
}

let c = new Counter(10);
console.log(c.inc(5));        // 15
console.log(c.inc(2));        // 17
```

- `class` makes a blueprint.
- `new Counter(10)` makes one.
- `this` means "this object".
- `c.inc(5)` calls a method.

## Many files (import / export)

`pwmled.ts`:
```ts
export class PwmLed {
    constructor(pin) { this.pin = pin; }
    setBrightness(duty) { analogWrite(this.pin, duty); }
}
```

`main.ts`:
```ts
import { PwmLed } from "./pwmled";
let led = new PwmLed(LED);
led.setBrightness(20000);
return 0;
```

On the board, both files live on the USB drive and are compiled together.

## Talking to hardware

These are built-in. Full details and examples: **[HAL.md](HAL.md)**.

```ts
pinMode(LED, 1);
digitalWrite(LED, 1);
let on = digitalRead(16);
analogWrite(LED, 32768);
let v = analogRead(A0);
delay(500);
i2cWriteByte(0, 60, 1);
let b = i2cReadByte(0, 60);
let got = spiTransfer(0, 255);
uartWriteByte(0, 65);
console.log("done");
```

## Pin names (Raspberry Pi Pico)

You can use these names instead of numbers: `LED` (25), `A0` (26), `A1` (27),
`A2` (28). Other pins are just their number, like `16`.

## Comments

```ts
// this is a comment
/* this is also a comment */
```

## Not understood yet (gives a clear error)

- Checking your types (annotations are ignored for now).
- Arrays, `for` loops, `Map`/`Set`, string methods like `.length`.
- `extends` (class inheritance), getters/setters.
- `async`/`await` in your code, generators.
- `eval`, and browser/Node things like `window` or `process`.

If you use one of these, you get a message like
`unknown function 'foo'` or `'this' is only valid inside a method`, with the
line and column — never a silent wrong result.

The error **names the feature and why it is not allowed yet**. For example:

- `for (…)` → *the 'for' loop is an Extended-tier feature, not in the Core
  dialect yet: use 'while' in the Core dialect*
- `[1, 2, 3]` → *array literals are an Extended-tier feature…*
- `let w = window;` → *'window' is not supported in MTSC-TS: there is no browser
  on a microcontroller*
- `eval("…")` → *'eval' is host/emulator-only…*

These are the dialect's **conformance tiers**: **Core** (everything on this page,
runs on every board), **Extended** (planned features for bigger chips), and
**Host/Emulator** (development-only). Today the board compiler accepts the Core
tier and names anything outside it.

## How to get editor help

Add `ts/types/mtsc.d.ts` to your editor's TypeScript project. Then your editor
knows `analogWrite`, `LED`, `console.log`, and the rest, and will autocomplete
them.
