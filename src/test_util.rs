//! Shared mocks for unit tests.

use core::future::Future;
use core::task::{Context, Poll, Waker};
use embedded_hal_async::delay::DelayNs;
use embedded_hal_async::i2c::{ErrorKind, ErrorType, I2c, Operation};

use crate::register;

pub fn block_on<F: Future>(f: F) -> F::Output {
    let mut f = core::pin::pin!(f);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
    }
}

/// Delay that records the total time requested.
#[derive(Default)]
pub struct RecDelay {
    total_ns: u64,
}

impl RecDelay {
    pub fn total_ms(&self) -> u64 {
        self.total_ns / 1_000_000
    }
}

impl DelayNs for RecDelay {
    async fn delay_ns(&mut self, ns: u32) {
        self.total_ns += ns as u64;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusError;

impl embedded_hal_async::i2c::Error for BusError {
    fn kind(&self) -> ErrorKind {
        ErrorKind::Other
    }
}

/// Simulated APDS-9930 register file with a command/pointer register and the
/// special-function interrupt clears.
pub struct MockApds9930 {
    pub regs: [u8; 256],
    /// When set, register writes are silently dropped.
    pub ignore_writes: bool,
    /// Every write that carried data (not just a pointer), in order.
    pub writes: Vec<Vec<u8>>,
    /// Number of special-function commands received.
    pub commands: usize,
    pointer: u8,
    ops: usize,
    fail_on_op: Option<usize>,
}

impl Default for MockApds9930 {
    /// Power-on state: genuine ID, ALS and proximity data valid.
    fn default() -> Self {
        let mut regs = [0u8; 256];
        regs[register::ID as usize] = register::ID_APDS9930;
        regs[register::STATUS as usize] = register::STATUS_AVALID | register::STATUS_PVALID;
        regs[register::ATIME as usize] = 0xFF;
        regs[register::PTIME as usize] = 0xFF;
        regs[register::WTIME as usize] = 0xFF;
        Self {
            regs,
            ignore_writes: false,
            writes: Vec::new(),
            commands: 0,
            pointer: 0,
            ops: 0,
            fail_on_op: None,
        }
    }
}

impl MockApds9930 {
    /// Makes the n-th bus operation (1-based) fail.
    pub fn fail_on_op(mut self, n: usize) -> Self {
        self.fail_on_op = Some(n);
        self
    }

    pub fn reg(&self, r: u8) -> u8 {
        self.regs[r as usize]
    }
}

impl ErrorType for MockApds9930 {
    type Error = BusError;
}

impl I2c for MockApds9930 {
    async fn transaction(
        &mut self,
        _address: u8,
        operations: &mut [Operation<'_>],
    ) -> Result<(), Self::Error> {
        for op in operations {
            self.ops += 1;
            if self.fail_on_op == Some(self.ops) {
                return Err(BusError);
            }
            match op {
                Operation::Write(data) => {
                    let cmd = data[0];
                    if cmd & 0xE0 == 0xE0 {
                        self.commands += 1;
                        let status = register::STATUS as usize;
                        match cmd {
                            register::CLEAR_PROXIMITY_INT => {
                                self.regs[status] &= !register::STATUS_PINT;
                            }
                            register::CLEAR_ALS_INT => {
                                self.regs[status] &= !register::STATUS_AINT;
                            }
                            register::CLEAR_ALL_INTS => {
                                self.regs[status] &=
                                    !(register::STATUS_PINT | register::STATUS_AINT);
                            }
                            _ => {}
                        }
                    } else if data.len() > 1 {
                        self.writes.push(data.to_vec());
                        if !self.ignore_writes {
                            let start = (cmd & 0x1F) as usize;
                            let auto_increment = cmd & 0x20 != 0;
                            for (i, &b) in data[1..].iter().enumerate() {
                                let addr = if auto_increment { start + i } else { start };
                                self.regs[addr & 0xFF] = b;
                            }
                        }
                    } else {
                        self.pointer = cmd & 0x1F;
                    }
                }
                Operation::Read(buf) => {
                    for (i, b) in buf.iter_mut().enumerate() {
                        *b = self.regs[(self.pointer as usize + i) & 0xFF];
                    }
                }
            }
        }
        Ok(())
    }
}
