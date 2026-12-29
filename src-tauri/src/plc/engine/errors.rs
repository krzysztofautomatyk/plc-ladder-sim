//! Why the engine did not start or a scan failed.

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("engine already running")]
    AlreadyRunning,
    #[error("failed to spawn engine thread: {0}")]
    Spawn(String),
}

#[derive(Debug, thiserror::Error)]
pub enum ScanError {
    #[error("memory error: {0}")]
    Memory(String),
    #[error("arithmetic overflow")]
    ArithmeticOverflow,
    #[error("divide by zero")]
    DivideByZero,
}
impl ScanError {
    pub fn code(&self) -> u16 {
        match self {
            ScanError::Memory(_) => 1,
            ScanError::ArithmeticOverflow => 2,
            ScanError::DivideByZero => 3,
        }
    }
}
