//! The save RAM: 4096 bytes RetroArch keeps in an .srm file next to the game. A game that has never
//! saved reads zeros.

use crate::sys;

/// Bytes of save RAM.
pub const SIZE: usize = 4096;

/// Copies the start of the save RAM into `data` and returns how many bytes it copied.
pub fn read(data: &mut [u8]) -> usize {
    unsafe { sys::save_read(data.as_mut_ptr(), data.len()) }
}

/// Overwrites the start of the save RAM. RetroArch writes it to disk when the game closes. More
/// than [`SIZE`] bytes stops the game.
pub fn write(data: &[u8]) {
    unsafe { sys::save_write(data.as_ptr(), data.len()) };
}
