#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClockState {
    pub player_timespace: u32,
    pub player_time: f64,
    pub player_delta: f32,
}
