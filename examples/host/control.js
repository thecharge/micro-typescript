#!/usr/bin/env node
// Talk to an MTSC-1 board over USB serial. Send a command, print the reply.
//
//   node examples/host/control.js 1     # turn the LED on
//   node examples/host/control.js 0     # turn the LED off
//   node examples/host/control.js t     # ask for the temperature
//   node examples/host/control.js a     # ask for an ADC reading
//   node examples/host/control.js       # interactive (type 1/0/t/a, Enter to send)
//
// First put examples/board/control.ts on the drive as MAIN.TS:
//   make push SRC=examples/board/control.ts
const fs = require("fs");
const { execSync } = require("child_process");

const PORT = process.env.PORT || "/dev/ttyACM0";
try { execSync(`stty -F ${PORT} 115200 raw -echo clocal`); } catch (_) {}

// Open non-blocking so a read returns immediately when there is no data
// (a plain blocking read would hang waiting for the board).
const fd = fs.openSync(PORT, fs.constants.O_RDWR | fs.constants.O_NONBLOCK);

function sleep(ms) {
  Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);
}

function readFor(ms) {
  const end = Date.now() + ms;
  const buf = Buffer.alloc(256);
  let out = "";
  while (Date.now() < end) {
    try {
      const n = fs.readSync(fd, buf, 0, buf.length, null);
      if (n > 0) out += buf.slice(0, n).toString("utf8");
      else sleep(20);
    } catch (e) {
      if (e.code === "EAGAIN") sleep(20);
      else break;
    }
  }
  return out;
}

function send(ch) {
  fs.writeSync(fd, ch);
  process.stdout.write(readFor(600));
}

const arg = process.argv[2];
if (arg) {
  send(arg[0]);
  process.exit(0);
} else {
  console.log("interactive — type 1/0/t/a then Enter (Ctrl-C to quit)");
  process.stdin.setEncoding("utf8");
  process.stdin.on("data", (line) => {
    const c = line.trim()[0];
    if (c) send(c);
  });
}
