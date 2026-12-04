const Q16_ONE: i32 = 1 << 16;
const RAIL_LIMIT_Q16: i32 = 7 * Q16_ONE;

pub fn clamp_interceptor_x(x_q16: i32) -> i32 {
    x_q16.clamp(-RAIL_LIMIT_Q16, RAIL_LIMIT_Q16)
}
