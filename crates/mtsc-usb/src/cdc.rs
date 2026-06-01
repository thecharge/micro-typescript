//! CDC-ACM serial console.
//!
//! A fixed-capacity byte ring in each direction, sized for log lines and short
//! REPL input. The transport drains [`Console::pop_tx`] into the bulk-IN
//! endpoint and feeds host bytes via [`Console::push_rx`]; the firmware writes
//! logs with [`Console::write`] and reads input with [`Console::read`].
//! Allocation-free and `no_std`: safe to touch from the run loop.

/// Per-direction ring capacity (bytes). One screen of log output / input.
const CAP: usize = 256;

struct Ring {
    buf: [u8; CAP],
    head: usize,
    tail: usize,
    full: bool,
}

impl Ring {
    const fn new() -> Self {
        Ring { buf: [0; CAP], head: 0, tail: 0, full: false }
    }

    fn len(&self) -> usize {
        if self.full {
            CAP
        } else {
            self.head.wrapping_sub(self.tail) % CAP
        }
    }

    fn is_empty(&self) -> bool {
        !self.full && self.head == self.tail
    }

    /// Push one byte; drops the oldest byte if full (logs prefer freshest).
    fn push(&mut self, b: u8) {
        self.buf[self.head] = b;
        self.head = (self.head + 1) % CAP;
        if self.full {
            self.tail = (self.tail + 1) % CAP;
        }
        self.full = self.head == self.tail;
    }

    fn pop(&mut self) -> Option<u8> {
        if self.is_empty() {
            return None;
        }
        let b = self.buf[self.tail];
        self.tail = (self.tail + 1) % CAP;
        self.full = false;
        Some(b)
    }
}

/// A bidirectional serial console: device→host (`tx`) and host→device (`rx`).
pub struct Console {
    tx: Ring,
    rx: Ring,
}

impl Default for Console {
    fn default() -> Self {
        Self::new()
    }
}

impl Console {
    pub const fn new() -> Self {
        Console { tx: Ring::new(), rx: Ring::new() }
    }

    /// Firmware: queue bytes to send to the host. Returns bytes accepted.
    pub fn write(&mut self, data: &[u8]) -> usize {
        for &b in data {
            self.tx.push(b);
        }
        data.len()
    }

    /// Firmware: read buffered bytes received from the host into `out`.
    pub fn read(&mut self, out: &mut [u8]) -> usize {
        let mut n = 0;
        while n < out.len() {
            match self.rx.pop() {
                Some(b) => {
                    out[n] = b;
                    n += 1;
                }
                None => break,
            }
        }
        n
    }

    /// Transport: one byte to push toward the host (drains the tx ring).
    pub fn pop_tx(&mut self) -> Option<u8> {
        self.tx.pop()
    }

    /// Transport: a host byte just arrived.
    pub fn push_rx(&mut self, b: u8) {
        self.rx.push(b);
    }

    /// Bytes currently waiting to go to the host.
    pub fn tx_pending(&self) -> usize {
        self.tx.len()
    }

    /// Bytes currently waiting for the firmware to read.
    pub fn rx_available(&self) -> usize {
        self.rx.len()
    }
}
