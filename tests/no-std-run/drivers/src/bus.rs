//! A simulated bus: the embedded-hal 1.0 traits that the drivers use, with a
//! decoding controller at the other end. It has no clock and never fails.

use core::cell::{Cell, RefCell};
use core::convert::Infallible;

use embedded_hal::{
    delay::DelayNs,
    digital::{self, OutputPin},
    i2c::{self, I2c, NoAcknowledgeSource},
    spi::{self, SpiDevice},
};

use crate::{oled::Oled, tft::Tft};

/// The I2C address of the SSD1306 with SA0 low (datasheet 8.1.5.1).
const OLED_ADDRESS: u8 = 0x3c;

/// What went over a bus.
///
/// A transaction is one start condition to its stop condition on I2C, and one
/// time the chip is selected on SPI. Bytes are those the driver hands over:
/// on I2C the control bytes count, the address byte does not.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Traffic {
    /// Number of transactions.
    pub transactions: u32,
    /// Number of bytes.
    pub bytes: u32,
}

/// A bus with one controller.
pub struct Bus<P> {
    /// The controller at the other end.
    pub panel: RefCell<P>,
    traffic: Cell<Traffic>,
}

impl<P> Bus<P> {
    /// A bus nothing went over yet.
    pub fn new(panel: P) -> Self {
        Self {
            panel: RefCell::new(panel),
            traffic: Cell::new(Traffic::default()),
        }
    }

    /// The traffic since the last call.
    pub fn take_traffic(&self) -> Traffic {
        self.traffic.take()
    }

    fn count(&self, transactions: u32, bytes: usize) {
        let mut traffic = self.traffic.get();
        traffic.transactions += transactions;
        traffic.bytes += bytes as u32;
        self.traffic.set(traffic);
    }
}

/// The I2C peripheral.
pub struct I2cBus<'a>(pub &'a Bus<Oled>);

impl i2c::ErrorType for I2cBus<'_> {
    type Error = i2c::ErrorKind;
}

impl I2c for I2cBus<'_> {
    fn transaction(
        &mut self,
        address: u8,
        operations: &mut [i2c::Operation<'_>],
    ) -> Result<(), Self::Error> {
        self.0.count(1, 0);
        if address != OLED_ADDRESS {
            return Err(i2c::ErrorKind::NoAcknowledge(NoAcknowledgeSource::Address));
        }
        let mut panel = self.0.panel.borrow_mut();
        panel.start();
        for operation in operations {
            match operation {
                i2c::Operation::Write(bytes) => {
                    self.0.count(0, bytes.len());
                    bytes.iter().for_each(|&byte| panel.byte(byte));
                }
                // The drivers write only.
                i2c::Operation::Read(_) => return Err(i2c::ErrorKind::Other),
            }
        }
        Ok(())
    }
}

/// The SPI peripheral together with the chip select pin.
pub struct SpiBus<'a>(pub &'a Bus<Tft>);

impl spi::ErrorType for SpiBus<'_> {
    type Error = spi::ErrorKind;
}

impl SpiDevice for SpiBus<'_> {
    fn transaction(
        &mut self,
        operations: &mut [spi::Operation<'_, u8>],
    ) -> Result<(), Self::Error> {
        self.0.count(1, 0);
        let mut panel = self.0.panel.borrow_mut();
        for operation in operations {
            match operation {
                spi::Operation::Write(bytes) => {
                    self.0.count(0, bytes.len());
                    bytes.iter().for_each(|&byte| panel.byte(byte));
                }
                spi::Operation::DelayNs(_) => {}
                // The drivers write only.
                _ => return Err(spi::ErrorKind::Other),
            }
        }
        Ok(())
    }
}

/// The D/CX pin of the ST7789.
pub struct DataPin<'a>(pub &'a Bus<Tft>);

/// The RESX pin of the ST7789.
pub struct ResetPin<'a>(pub &'a Bus<Tft>);

impl digital::ErrorType for DataPin<'_> {
    type Error = Infallible;
}

impl OutputPin for DataPin<'_> {
    fn set_low(&mut self) -> Result<(), Infallible> {
        self.0.panel.borrow_mut().set_data(false);
        Ok(())
    }

    fn set_high(&mut self) -> Result<(), Infallible> {
        self.0.panel.borrow_mut().set_data(true);
        Ok(())
    }
}

impl digital::ErrorType for ResetPin<'_> {
    type Error = Infallible;
}

impl OutputPin for ResetPin<'_> {
    fn set_low(&mut self) -> Result<(), Infallible> {
        self.0.panel.borrow_mut().set_reset(false);
        Ok(())
    }

    fn set_high(&mut self) -> Result<(), Infallible> {
        self.0.panel.borrow_mut().set_reset(true);
        Ok(())
    }
}

/// A delay that does not wait: timing is not simulated.
pub struct NoDelay;

impl DelayNs for NoDelay {
    fn delay_ns(&mut self, _: u32) {}
}
