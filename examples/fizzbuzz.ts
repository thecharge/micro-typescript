// Classic control flow with if/else and modulo.
let i: number = 1;
while (i <= 15) {
    if (i % 15 === 0) { console.log(0); }
    else if (i % 3 === 0) { console.log(3); }
    else if (i % 5 === 0) { console.log(5); }
    else { console.log(i); }
    i = i + 1;
}
return 0;
