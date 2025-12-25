use schemars::JsonSchema;
use serde::Deserialize;
use serde::Serialize;
use ts_rs::TS;

// Types for the TODO tool arguments matching codex-vscode/todo-mcp/src/main.rs
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    Pending,
    InProgress,
    Completed,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct PlanItemArg {
    pub step: String,
    pub status: StepStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct UpdatePlanArgs {
    #[serde(default)]
    pub explanation: Option<String>,
    pub plan: Vec<PlanItemArg>,
}

/// Arguments for the enter_plan_mode tool
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct EnterPlanModeArgs {
    /// Brief description of what the plan will address
    #[serde(default)]
    pub description: Option<String>,
}

/// Arguments for the exit_plan_mode tool
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct ExitPlanModeArgs {
    /// The finalized plan to be approved
    pub plan: Vec<PlanItemArg>,
    /// Summary of the approach being proposed
    #[serde(default)]
    pub summary: Option<String>,
}

/// Event payload when entering plan mode
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
pub struct PlanModeEnteredEvent {
    /// Unique ID for this plan mode session
    pub plan_id: String,
    /// Brief description of what the plan will address
    #[serde(default)]
    pub description: Option<String>,
}

/// Event payload requesting plan approval from the user
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
pub struct PlanApprovalRequestEvent {
    /// Unique ID for this plan approval request
    pub plan_id: String,
    /// The proposed plan steps
    pub plan: Vec<PlanItemArg>,
    /// Summary of the approach being proposed
    #[serde(default)]
    pub summary: Option<String>,
}

/// User's decision on a plan approval request
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum PlanDecision {
    /// User approved the plan - proceed with execution
    Approved,
    /// User provided feedback - revise the plan
    Feedback { message: String },
    /// User rejected the plan entirely
    Rejected,
}
