use core_protocol::NodeId;

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("node {0} does not exist")]
    UnknownNode(NodeId),
    #[error("node {0} already exists")]
    DuplicateNode(NodeId),
    #[error("node {child} is not a child of {parent}")]
    NotAChild { parent: NodeId, child: NodeId },
    #[error("cannot set text on node {0}: it is not a raw text node")]
    NotText(NodeId),
    #[error("the root node cannot be {0}")]
    RootMutation(&'static str),
    #[error("font for family {family:?} is not a TrueType, OpenType or font collection file")]
    InvalidFont { family: String },
    #[error("layout error: {0}")]
    Layout(#[from] taffy::TaffyError),
}
