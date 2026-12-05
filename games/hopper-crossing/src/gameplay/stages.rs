#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaneKind {
    Road,
    River,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LaneProfile {
    pub kind: LaneKind,
    pub lane: u8,
    pub base_speed_milli: u32,
    pub direction: i8,
}

const ROAD_SPEEDS: [u32; 5] = [1_250, 1_550, 1_850, 1_400, 2_100];
const RIVER_SPEEDS: [u32; 5] = [550, 720, 880, 620, 960];

impl LaneProfile {
    pub const fn new(kind: LaneKind, lane: u8) -> Self {
        let speeds = match kind {
            LaneKind::Road => ROAD_SPEEDS,
            LaneKind::River => RIVER_SPEEDS,
        };
        let index = lane as usize % speeds.len();
        Self {
            kind,
            lane,
            base_speed_milli: speeds[index],
            direction: if lane % 2 == 0 { 1 } else { -1 },
        }
    }

    pub fn speed_q16(self, wave: u8) -> i32 {
        let multiplier = (100 + 12 * u32::from(wave.saturating_sub(1))).min(160);
        let scaled = u64::from(self.base_speed_milli) * u64::from(multiplier) * 65_536;
        ((scaled + 50_000) / 100_000) as i32
    }
}
