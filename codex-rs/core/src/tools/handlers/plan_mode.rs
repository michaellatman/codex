use crate::client_common::tools::ResponsesApiTool;
use crate::client_common::tools::ToolSpec;
use crate::codex::Session;
use crate::codex::TurnContext;
use crate::function_tool::FunctionCallError;
use crate::tools::context::ToolInvocation;
use crate::tools::context::ToolOutput;
use crate::tools::context::ToolPayload;
use crate::tools::registry::ToolHandler;
use crate::tools::registry::ToolKind;
use crate::tools::spec::JsonSchema;
use async_trait::async_trait;
use codex_protocol::plan_tool::EnterPlanModeArgs;
use codex_protocol::plan_tool::ExitPlanModeArgs;
use codex_protocol::plan_tool::PlanApprovalRequestEvent;
use codex_protocol::plan_tool::PlanModeEnteredEvent;
use codex_protocol::protocol::EventMsg;
use std::collections::BTreeMap;
use std::sync::LazyLock;
use uuid::Uuid;

pub struct EnterPlanModeHandler;
pub struct ExitPlanModeHandler;

pub static ENTER_PLAN_MODE_TOOL: LazyLock<ToolSpec> = LazyLock::new(|| {
    let mut properties = BTreeMap::new();
    properties.insert(
        "description".to_string(),
        JsonSchema::String {
            description: Some("Brief description of what this planning session will address".to_string()),
        },
    );

    ToolSpec::Function(ResponsesApiTool {
        name: "enter_plan_mode".to_string(),
        description: r#"Enters plan mode for complex tasks that require careful planning before implementation.

Use this tool when:
- The task can be solved in several different ways with trade-offs
- Significant architectural decisions need to be made
- Large-scale changes touching many files or systems
- Requirements are unclear and need exploration
- You need user input to clarify the approach

In plan mode, you should:
1. Thoroughly explore the codebase
2. Understand existing patterns and architecture
3. Design an implementation approach
4. Present your plan for user approval using exit_plan_mode

Do NOT use for simple, straightforward tasks with obvious implementation.
"#
        .to_string(),
        strict: false,
        parameters: JsonSchema::Object {
            properties,
            required: None,
            additional_properties: Some(false.into()),
        },
    })
});

pub static EXIT_PLAN_MODE_TOOL: LazyLock<ToolSpec> = LazyLock::new(|| {
    let mut plan_item_props = BTreeMap::new();
    plan_item_props.insert("step".to_string(), JsonSchema::String { description: None });
    plan_item_props.insert(
        "status".to_string(),
        JsonSchema::String {
            description: Some("One of: pending, in_progress, completed".to_string()),
        },
    );

    let plan_items_schema = JsonSchema::Array {
        description: Some("The list of planned steps".to_string()),
        items: Box::new(JsonSchema::Object {
            properties: plan_item_props,
            required: Some(vec!["step".to_string(), "status".to_string()]),
            additional_properties: Some(false.into()),
        }),
    };

    let mut properties = BTreeMap::new();
    properties.insert("plan".to_string(), plan_items_schema);
    properties.insert(
        "summary".to_string(),
        JsonSchema::String {
            description: Some("Summary of the approach being proposed".to_string()),
        },
    );

    ToolSpec::Function(ResponsesApiTool {
        name: "exit_plan_mode".to_string(),
        description: r#"Exits plan mode and requests user approval for the proposed plan.

Call this tool after you have:
1. Explored the codebase thoroughly
2. Designed an implementation approach
3. Created a detailed plan with specific steps

The user will be shown the plan and can:
- Approve it to proceed with implementation
- Provide feedback to revise the plan
- Reject the plan entirely

Only call this when you are ready for user review.
"#
        .to_string(),
        strict: false,
        parameters: JsonSchema::Object {
            properties,
            required: Some(vec!["plan".to_string()]),
            additional_properties: Some(false.into()),
        },
    })
});

#[async_trait]
impl ToolHandler for EnterPlanModeHandler {
    fn kind(&self) -> ToolKind {
        ToolKind::Function
    }

    async fn handle(&self, invocation: ToolInvocation) -> Result<ToolOutput, FunctionCallError> {
        let ToolInvocation {
            session,
            turn,
            call_id,
            payload,
            ..
        } = invocation;

        let arguments = match payload {
            ToolPayload::Function { arguments } => arguments,
            _ => {
                return Err(FunctionCallError::RespondToModel(
                    "enter_plan_mode handler received unsupported payload".to_string(),
                ));
            }
        };

        let content =
            handle_enter_plan_mode(session.as_ref(), turn.as_ref(), arguments, call_id).await?;

        Ok(ToolOutput::Function {
            content,
            content_items: None,
            success: Some(true),
        })
    }
}

#[async_trait]
impl ToolHandler for ExitPlanModeHandler {
    fn kind(&self) -> ToolKind {
        ToolKind::Function
    }

    async fn handle(&self, invocation: ToolInvocation) -> Result<ToolOutput, FunctionCallError> {
        let ToolInvocation {
            session,
            turn,
            call_id,
            payload,
            ..
        } = invocation;

        let arguments = match payload {
            ToolPayload::Function { arguments } => arguments,
            _ => {
                return Err(FunctionCallError::RespondToModel(
                    "exit_plan_mode handler received unsupported payload".to_string(),
                ));
            }
        };

        let content =
            handle_exit_plan_mode(session.as_ref(), turn.as_ref(), arguments, call_id).await?;

        Ok(ToolOutput::Function {
            content,
            content_items: None,
            success: Some(true),
        })
    }
}

pub(crate) async fn handle_enter_plan_mode(
    session: &Session,
    turn_context: &TurnContext,
    arguments: String,
    _call_id: String,
) -> Result<String, FunctionCallError> {
    let args = parse_enter_plan_mode_arguments(&arguments)?;
    let plan_id = Uuid::new_v4().to_string();

    session
        .send_event(
            turn_context,
            EventMsg::PlanModeEntered(PlanModeEnteredEvent {
                plan_id: plan_id.clone(),
                description: args.description,
            }),
        )
        .await;

    Ok(format!(
        "Entered plan mode (id: {}). Explore the codebase, design your approach, then call exit_plan_mode with your plan for user approval.",
        plan_id
    ))
}

pub(crate) async fn handle_exit_plan_mode(
    session: &Session,
    turn_context: &TurnContext,
    arguments: String,
    _call_id: String,
) -> Result<String, FunctionCallError> {
    let args = parse_exit_plan_mode_arguments(&arguments)?;
    let plan_id = Uuid::new_v4().to_string();

    session
        .send_event(
            turn_context,
            EventMsg::PlanApprovalRequest(PlanApprovalRequestEvent {
                plan_id: plan_id.clone(),
                plan: args.plan,
                summary: args.summary,
            }),
        )
        .await;

    Ok(format!(
        "Plan submitted for approval (id: {}). Waiting for user response. The user can approve the plan, provide feedback, or reject it.",
        plan_id
    ))
}

fn parse_enter_plan_mode_arguments(arguments: &str) -> Result<EnterPlanModeArgs, FunctionCallError> {
    serde_json::from_str::<EnterPlanModeArgs>(arguments).map_err(|e| {
        FunctionCallError::RespondToModel(format!("failed to parse function arguments: {e}"))
    })
}

fn parse_exit_plan_mode_arguments(arguments: &str) -> Result<ExitPlanModeArgs, FunctionCallError> {
    serde_json::from_str::<ExitPlanModeArgs>(arguments).map_err(|e| {
        FunctionCallError::RespondToModel(format!("failed to parse function arguments: {e}"))
    })
}
