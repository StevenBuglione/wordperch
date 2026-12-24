#[cfg(test)]
mod booth;
#[cfg(test)]
mod stand_in;
#[cfg(test)]
mod tests;
mod voice;

use wordperch_harness::acp::{Acp, OverProtocol};
use wordperch_harness::terminal::Call;
use wordperch_harness::{
    AccountState, Failure, Input, Operation, OperationKind, Output, Problem, Replies, Support, Translator,
};

const OWN_TOOLS: [&str; 36] = [
    "ask_custom_permission",
    "ask_permission",
    "ask_question",
    "browser_subagent",
    "call_mcp_tool",
    "command_status",
    "define_subagent",
    "delete_file",
    "edit_file",
    "execute_browser_javascript",
    "find_by_name",
    "generate_image",
    "grep_search",
    "invoke_subagent",
    "list_dir",
    "list_permissions",
    "list_resources",
    "manage_inbox",
    "manage_subagents",
    "manage_task",
    "multi_replace_file_content",
    "open_browser_url",
    "read_browser_page",
    "read_file",
    "read_resource",
    "read_url_content",
    "replace_file_content",
    "run_command",
    "schedule",
    "search_web",
    "send_command_input",
    "send_message",
    "update_steps",
    "view_file",
    "write_file",
    "write_to_file",
];

const ASKS_FIRST: OverProtocol = OverProtocol {
    vendor: "antigravity",
    modes: &["default"],
    own_tools: &OWN_TOOLS,
};

#[derive(Debug)]
enum Antigravity {
    Account,
    Session(Box<Acp>),
    Talk(Call<voice::Screen>),
}

impl Translator for Antigravity {
    fn support() -> Support {
        Support {
            operations: vec![
                OperationKind::Account,
                OperationKind::Task,
                OperationKind::Models,
                OperationKind::Conversation,
            ],
            ..Acp::support()
        }
    }

    fn open(operation: Operation, replies: &mut Replies) -> Result<Self, Failure> {
        match operation {
            Operation::Account => {
                replies.push(Output::CloseInput);
                Ok(Self::Account)
            }
            Operation::Task(_) | Operation::Models(_) => {
                Acp::over_the_protocol(operation, ASKS_FIRST, replies).map(|acp| Self::Session(Box::new(acp)))
            }
            Operation::Conversation(_) => Ok(Self::Talk(Call::default())),
        }
    }

    fn handle(&mut self, input: Input, replies: &mut Replies) {
        match (self, input) {
            (Self::Session(acp), input) => acp.handle(input, replies),
            (Self::Talk(call), input) => call.handle(input, replies),
            (Self::Account, Input::Exited(Some(0))) => signed(AccountState::Connected, replies),
            (Self::Account, Input::Exited(Some(1))) => signed(AccountState::SignedOut, replies),
            (Self::Account, Input::Exited(_)) => {
                replies.fail(Problem::Account.because("did not say whether an account is signed in"));
            }
            (Self::Account, Input::Stop) => replies.fail(Problem::Cancelled.because("was stopped")),
            (
                Self::Account,
                Input::Line(_)
                | Input::Audio(_)
                | Input::Text(_)
                | Input::Noticed(_)
                | Input::Returned(_)
                | Input::Interrupt,
            ) => {}
        }
    }
}

fn signed(state: AccountState, replies: &mut Replies) {
    replies.push(Output::Account(state));
    replies.finish("");
}

wordperch_harness::translator!(Antigravity);
