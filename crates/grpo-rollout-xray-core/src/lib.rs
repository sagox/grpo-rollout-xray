pub mod analyzer;
pub mod chart;
pub mod diff;
pub mod json;
pub mod model;
pub mod parser;
pub mod share;

pub use analyzer::{analyze_batch, analyze_str};
pub use chart::render_chart_svg;
pub use diff::diff_rollouts;
pub use model::{
    AnalysisReport, Diagnostic, DiffReport, GroupStatus, GroupSummary, ParsedBatch, RolloutFormat,
    RolloutPoint, RolloutSample, Severity,
};
pub use parser::{detect_repetition_loop, estimate_tokens, parse_rollouts};
pub use share::{build_share_url, decode_base64url, encode_base64url, DEFAULT_PLAYGROUND_BASE};
