use anyhow::Error as AnyError;
type PtyErrorSource = AnyError;

/// Errors that can occur when creating or managing a PTY.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PtyOperation {
    OpenPty,
    Spawn,
    AgentSetup,
    CloneReader,
    TakeWriter,
    Resize,
}

impl PtyOperation {
    fn context(self) -> &'static str {
        match self {
            Self::OpenPty => "failed to open PTY",
            Self::Spawn => "failed to spawn PTY child",
            Self::AgentSetup => "failed to prepare agent reporting",
            Self::CloneReader => "failed to clone PTY reader",
            Self::TakeWriter => "failed to take PTY writer",
            Self::Resize => "failed to resize PTY",
        }
    }
}

/// Errors that can occur when creating or managing a PTY.
#[derive(Debug)]
pub struct PtyError {
    operation: PtyOperation,
    source: PtyErrorSource,
}

impl PtyError {
    pub(in crate::backend::terminal) fn agent_setup(error: crate::agent::AgentError) -> Self {
        Self::new(PtyOperation::AgentSetup, error)
    }
    pub(super) fn new(operation: PtyOperation, source: impl Into<AnyError>) -> Self {
        Self {
            operation,
            source: source.into(),
        }
    }

    #[must_use]
    pub fn operation(&self) -> PtyOperation {
        self.operation
    }
}

impl std::fmt::Display for PtyError {
    fn fmt(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(fmt, "{}: {}", self.operation.context(), self.source)
    }
}

impl std::error::Error for PtyError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.source.as_ref())
    }
}
