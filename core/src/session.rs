//! Session state machine: idle -> active -> paused -> ended.
//! Invalid transitions return an error.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Idle,
    Active,
    Paused,
    Ended,
}

impl SessionState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Active => "active",
            Self::Paused => "paused",
            Self::Ended => "ended",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionError(pub String);

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for SessionError {}

#[derive(Debug, Clone)]
pub struct SessionMachine {
    state: SessionState,
}

impl Default for SessionMachine {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionMachine {
    pub fn new() -> Self {
        Self {
            state: SessionState::Idle,
        }
    }

    pub fn state(&self) -> SessionState {
        self.state
    }

    pub fn is_active(&self) -> bool {
        matches!(self.state, SessionState::Active | SessionState::Paused)
    }

    pub fn is_paused(&self) -> bool {
        self.state == SessionState::Paused
    }

    pub fn start(&mut self) -> Result<(), SessionError> {
        match self.state {
            SessionState::Idle | SessionState::Ended => {
                self.state = SessionState::Active;
                Ok(())
            }
            other => Err(SessionError(format!(
                "Cannot start a session from state '{}'.",
                other.as_str()
            ))),
        }
    }

    pub fn pause(&mut self) -> Result<(), SessionError> {
        match self.state {
            SessionState::Active => {
                self.state = SessionState::Paused;
                Ok(())
            }
            other => Err(SessionError(format!(
                "Cannot pause a session from state '{}'.",
                other.as_str()
            ))),
        }
    }

    pub fn resume(&mut self) -> Result<(), SessionError> {
        match self.state {
            SessionState::Paused => {
                self.state = SessionState::Active;
                Ok(())
            }
            other => Err(SessionError(format!(
                "Cannot resume a session from state '{}'.",
                other.as_str()
            ))),
        }
    }

    pub fn end(&mut self) -> Result<(), SessionError> {
        match self.state {
            SessionState::Active | SessionState::Paused => {
                self.state = SessionState::Ended;
                Ok(())
            }
            other => Err(SessionError(format!(
                "Cannot end a session from state '{}'.",
                other.as_str()
            ))),
        }
    }

    /// Back to idle after a session ended, ready for a new session.
    pub fn reset(&mut self) {
        self.state = SessionState::Idle;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_lifecycle() {
        let mut m = SessionMachine::new();
        assert_eq!(m.state(), SessionState::Idle);
        assert!(!m.is_active());
        m.start().unwrap();
        assert_eq!(m.state(), SessionState::Active);
        assert!(m.is_active());
        m.pause().unwrap();
        assert_eq!(m.state(), SessionState::Paused);
        assert!(m.is_paused());
        m.resume().unwrap();
        assert_eq!(m.state(), SessionState::Active);
        m.end().unwrap();
        assert_eq!(m.state(), SessionState::Ended);
        assert!(!m.is_active());
        // A new session can start after an old one ended.
        m.start().unwrap();
        assert_eq!(m.state(), SessionState::Active);
    }

    #[test]
    fn invalid_transitions_are_rejected() {
        let mut m = SessionMachine::new();
        assert!(m.pause().is_err());
        assert!(m.resume().is_err());
        assert!(m.end().is_err());
        m.start().unwrap();
        assert!(m.start().is_err());
        assert!(m.resume().is_err());
        m.pause().unwrap();
        assert!(m.pause().is_err());
        assert!(m.end().is_ok());
        assert!(m.end().is_err());
        assert!(m.pause().is_err());
    }

    #[test]
    fn end_from_paused_is_allowed() {
        let mut m = SessionMachine::new();
        m.start().unwrap();
        m.pause().unwrap();
        m.end().unwrap();
        assert_eq!(m.state(), SessionState::Ended);
    }
}
