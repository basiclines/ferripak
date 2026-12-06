pub fn opening_meteors(wave: u16) -> usize {
    match wave {
        0 | 1 => 4,
        2 => 6,
        3 => 8,
        _ => 10,
    }
}

pub fn is_corefront(wave: u16) -> bool {
    wave != 0 && wave.is_multiple_of(4)
}
