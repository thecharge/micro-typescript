// Sum 1..10 with a while loop (exercises a gas-metered back-edge).
let total: number = 0;
let i: number = 1;
while (i <= 10) {
    total = total + i;
    i = i + 1;
}
console.log(total);
return total;
