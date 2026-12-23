use std::fmt::Debug;

pub use wordperch_plugin::contract::{Checked, Finding};

use crate::bench::Bench;
use crate::manifest::declared::AGENT_HARNESS;
use crate::{
    HarnessSpec, Input, Launch, Model, Operation, OperationKind, Output, Problem, REVISION, Support, Task, Thinking,
    ToolServer, Tools, Translator, Values, manifest,
};

const PROMPT: &str = "[1] Mara left the key beside the river.\n\nThe conversation so far:\nReader: Who is Mara?\n\
                      Another model: The ferryman's daughter. [1]\n\nThe new message:\nWhere is the key?";
const INSTRUCTIONS: &str = "Use only the numbered passages.";
const SCHEMA: &str = r#"{"type":"object"}"#;
const TOOL: &str = "search_book";
const FOREIGN_TOOL: &str = "run_command";
const MOST_TURNS: usize = 10_000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said {
    pub lines: Vec<String>,
    pub exit: Option<i32>,
}

impl Said {
    #[must_use]
    pub fn line(mut self, line: impl Into<String>) -> Self {
        self.lines.push(line.into());
        self
    }

    #[must_use]
    pub const fn exit(mut self, code: i32) -> Self {
        self.exit = Some(code);
        self
    }
}

pub trait StandIn: Sized {
    fn start(arguments: &[String]) -> (Self, Said);
    fn read(&mut self, line: &str) -> Said;
    fn uses(&mut self, tool: &str);

    fn input_closed(&mut self) -> Said {
        Said::default()
    }
}

fn wrong<T>(problem: &str, fix: &str) -> Result<T, Finding> {
    Err(Finding::new(AGENT_HARNESS, problem, fix))
}

fn declared(json: &str) -> Result<HarnessSpec, Finding> {
    let (manifest, report) = manifest::check(json);
    if let Some(problem) = report.problems.first() {
        return wrong(&format!("plugin.json is refused: {problem}"), "Correct plugin.json.");
    }
    let spec = manifest.and_then(|manifest| manifest.harness);
    spec.map_or_else(
        || {
            wrong(
                "plugin.json has no harness section",
                "Add `harness`, which says how WordPerch starts the program and what may be sent to it.",
            )
        },
        Ok,
    )
}

fn launch(spec: &HarnessSpec, kind: OperationKind) -> Option<&Launch> {
    match kind {
        OperationKind::Task => spec.task.as_ref(),
        OperationKind::Conversation => spec.conversation.as_ref(),
        OperationKind::Account => spec.account.as_ref(),
        OperationKind::Models => spec.listing(),
    }
}

fn task(name: &str, spec: &HarnessSpec) -> Task {
    let version = spec.supply.as_ref().map_or("1.0.0", |supply| supply.version.as_str());
    Task {
        name: name.to_owned(),
        instructions: INSTRUCTIONS.to_owned(),
        prompt: PROMPT.to_owned(),
        images: Vec::new(),
        schema: Some(SCHEMA.to_owned()),
        model: None,
        program_version: version.to_owned(),
        tools: tools(),
    }
}

pub fn tools() -> Tools {
    Tools {
        server: "wordperch".to_owned(),
        url: "http://10.88.0.2:8090/mcp".to_owned(),
        token: "wpt_contract-stand-in".to_owned(),
        names: ["list_chapters", TOOL, "read_conversation"].map(str::to_owned).to_vec(),
    }
}

fn arguments(spec: &HarnessSpec, operation: &Operation) -> Result<Vec<String>, Finding> {
    let (kind, values) = match operation {
        Operation::Task(task) => {
            let values = Values {
                model: None,
                instructions: Some(&task.instructions),
                schema: task.schema.as_deref(),
                voice: None,
                tools: Some(ToolServer {
                    url: &task.tools.url,
                    token: &task.tools.token,
                }),
            };
            (OperationKind::Task, values)
        }
        Operation::Conversation(_) => (OperationKind::Conversation, Values::default()),
        Operation::Account => (OperationKind::Account, Values::default()),
        Operation::Models(_) => (OperationKind::Models, Values::default()),
    };
    let filled = launch(spec, kind).and_then(|launch| launch.arguments(values));
    filled.map_or_else(
        || {
            wrong(
                &format!("the program can't be started for {kind:?}"),
                "Give the operation its arguments in plugin.json. Put an argument that needs a model or a schema in a \
                 list of its own, so it is left out when there is none.",
            )
        },
        Ok,
    )
}

fn hear<T: Translator>(bench: &mut Bench<T>, said: Said, heard: &mut impl FnMut(&mut Bench<T>)) {
    for line in said.lines {
        bench.handle(Input::Line(line));
        heard(bench);
    }
    if let Some(code) = said.exit {
        bench.handle(Input::Exited(Some(code)));
    }
}

fn converse<T: Translator, S: StandIn>(spec: &HarnessSpec, operation: Operation) -> Result<Bench<T>, Finding> {
    using::<T, S>(spec, operation, None)
}

fn using<T: Translator, S: StandIn>(
    spec: &HarnessSpec,
    operation: Operation,
    tool: Option<&str>,
) -> Result<Bench<T>, Finding> {
    let mut bench = play::<T, S>(spec, operation, tool, &mut |_| {})?;
    if let Some(refused) = bench.refused.pop() {
        return wrong(
            &format!("it wrote {refused:?}, which the manifest doesn't list"),
            "List the message under harness.<operation>.protocol.lines, or don't send it.",
        );
    }
    Ok(bench)
}

fn play<T: Translator, S: StandIn>(
    spec: &HarnessSpec,
    operation: Operation,
    tool: Option<&str>,
    heard: &mut impl FnMut(&mut Bench<T>),
) -> Result<Bench<T>, Finding> {
    let arguments = arguments(spec, &operation)?;
    let mut bench = Bench::<T>::open(spec, operation);
    let (mut program, said) = S::start(&arguments);
    if let Some(tool) = tool {
        program.uses(tool);
    }
    let (mut read, mut closed) = (0, false);
    hear(&mut bench, said, heard);
    for _ in 0..MOST_TURNS {
        let next = bench
            .written
            .get(read)
            .map(|message| message.as_str().map_or_else(|| message.to_string(), str::to_owned));
        if let Some(line) = next {
            read += 1;
            hear(&mut bench, program.read(&line), heard);
        } else if !closed && bench.outputs.contains(&Output::CloseInput) {
            closed = true;
            hear(&mut bench, program.input_closed(), heard);
        } else {
            break;
        }
    }
    Ok(bench)
}

fn answerable<'a>(spec: &'a HarnessSpec, support: &'a Support) -> &'a [String] {
    spec.supply.as_ref().map_or(&support.tasks, |supply| &supply.tasks)
}

fn answers<T: Translator, S: StandIn>(json: &str) -> Result<Vec<(String, Bench<T>)>, Finding> {
    let (spec, support) = (declared(json)?, Bench::<T>::support());
    let tasks = answerable(&spec, &support).iter();
    tasks
        .map(|name| {
            Ok((
                name.clone(),
                converse::<T, S>(&spec, Operation::Task(task(name, &spec)))?,
            ))
        })
        .collect()
}

fn first_task<T: Translator>(json: &str) -> Result<Option<(HarnessSpec, Operation)>, Finding> {
    let spec = declared(json)?;
    let support = Bench::<T>::support();
    let Some(name) = answerable(&spec, &support).first() else {
        return Ok(None);
    };
    let operation = Operation::Task(task(name, &spec));
    Ok(Some((spec, operation)))
}

pub fn the_manifest_declares_it<T: Translator, S: StandIn>(json: &str) -> Checked {
    let (spec, support) = (declared(json)?, Bench::<T>::support());
    if support.revision != REVISION {
        return wrong(
            "describe() reports another revision",
            "Use the SDK's translator! macro.",
        );
    }
    let absent = support.operations.iter().find(|kind| {
        let started = launch(&spec, **kind).is_some();
        **kind != OperationKind::Models && !started
    });
    if let Some(kind) = absent {
        return wrong(
            &format!("support() offers {kind:?}, but plugin.json doesn't say how to start the program for it"),
            "Add the operation to harness in plugin.json, or stop offering it.",
        );
    }
    let offered = answerable(&spec, &support);
    match offered.iter().find(|name| !support.tasks.contains(name)) {
        Some(name) => wrong(
            &format!("plugin.json promises the task {name}, but support() doesn't list it"),
            "List the same tasks in both.",
        ),
        None => Ok(()),
    }
}

pub fn every_task_gets_a_whole_answer<T: Translator, S: StandIn>(json: &str) -> Checked {
    for (name, bench) in answers::<T, S>(json)? {
        match bench.ending() {
            Some(Ok(text)) if !text.trim().is_empty() => {}
            Some(Ok(_)) => {
                return wrong(
                    &format!("the answer to {name} is empty"),
                    "Pass the whole answer to replies.finish.",
                );
            }
            Some(Err(failure)) => {
                return wrong(
                    &format!("the task {name} failed with {failure:?}"),
                    "Make the stand-in program answer it as the real program does.",
                );
            }
            None => {
                return wrong(
                    &format!("the task {name} never ended"),
                    "Call replies.finish or replies.fail when the program is done.",
                );
            }
        }
    }
    Ok(())
}

pub fn streaming_is_what_it_says<T: Translator, S: StandIn>(json: &str) -> Checked {
    let streaming = Bench::<T>::support().streaming;
    let pieces = |bench: &Bench<T>| bench.outputs.iter().any(|one| matches!(one, Output::Answer(_)));
    let answered = answers::<T, S>(json)?;
    if answered.is_empty() || answered.iter().any(|(_, bench)| pieces(bench)) == streaming {
        return Ok(());
    }
    wrong(
        &format!("support() says streaming is {streaming}, but the answers show otherwise"),
        "Call replies.answer for each piece as it arrives, and set streaming to match.",
    )
}

pub fn thinking_is_what_it_says<T: Translator, S: StandIn>(json: &str) -> Checked {
    let (spec, reasons) = (declared(json)?, Bench::<T>::support().reasoning);
    let form = spec.task.as_ref().and_then(|launch| launch.thinking);
    let promised = Thinking::shown(form, reasons);
    if form.is_some_and(Thinking::has_words) && !reasons {
        return wrong(
            &format!("plugin.json says a task shows its thinking as {form:?}, but support() says reasoning is false"),
            "Set reasoning to true and call replies.reasoning, or declare STEPS.",
        );
    }
    let shown = |bench: &Bench<T>| {
        let words = |one: &Output| matches!(one, Output::Reasoning(piece) if !piece.text.trim().is_empty());
        bench.outputs.iter().any(words)
    };
    let answered = answers::<T, S>(json)?;
    if answered.is_empty() || answered.iter().any(|(_, bench)| shown(bench)) == promised.has_words() {
        return Ok(());
    }
    wrong(
        &format!("a task's thinking is declared as {promised:?}, but the answers show otherwise"),
        "Call replies.reasoning for each piece the program sends of its thinking, make the stand-in program think, and \
         say in harness.task.thinking whether it is FULL, a SUMMARY by the provider, or only STEPS.",
    )
}

pub fn nothing_follows_a_stop<T: Translator, S: StandIn>(json: &str) -> Checked {
    let Some((spec, operation)) = first_task::<T>(json)? else {
        return Ok(());
    };
    let mut lines = 0_usize;
    drop(play::<T, S>(&spec, operation, Some(TOOL), &mut |_| lines += 1)?);
    for stop in 1..=lines {
        let Some((spec, operation)) = first_task::<T>(json)? else {
            return Ok(());
        };
        let (mut line, mut kept) = (0, None);
        let bench = play::<T, S>(&spec, operation, Some(TOOL), &mut |bench| {
            line += 1;
            if line == stop && bench.is_open() {
                bench.handle(Input::Stop);
                kept = Some(bench.outputs.len());
            }
        })?;
        let late = bench
            .outputs
            .iter()
            .skip(kept.unwrap_or(usize::MAX))
            .find(|one| matches!(one, Output::Reasoning(_) | Output::Answer(_) | Output::UsedTool(_)));
        if let Some(late) = late {
            return wrong(
                &format!("after Input::Stop it still sent {late:?}"),
                "Remember that the reader stopped, and send no more thinking, steps or words.",
            );
        }
    }
    Ok(())
}

pub fn wordperchs_tools_are_connected<T: Translator, S: StandIn>(json: &str) -> Checked {
    let Some((spec, operation)) = first_task::<T>(json)? else {
        return Ok(());
    };
    let started = arguments(&spec, &operation)?;
    let bench = converse::<T, S>(&spec, operation)?;
    let Tools { url, token, .. } = tools();
    let sent: Vec<String> = bench.written.iter().map(ToString::to_string).collect();
    let reaches = |wanted: &str| started.iter().chain(&sent).any(|text| text.contains(wanted));
    if reaches(&url) && reaches(&token) {
        return Ok(());
    }
    wrong(
        "the program never got the address and token of WordPerch's tools",
        "Put $toolsUrl and $toolsToken where the program reads its MCP servers, in harness.task.arguments or in a \
         protocol message the translator sends from task.tools.",
    )
}

pub fn a_task_can_use_wordperchs_tools<T: Translator, S: StandIn>(json: &str) -> Checked {
    let Some((spec, operation)) = first_task::<T>(json)? else {
        return Ok(());
    };
    let bench = using::<T, S>(&spec, operation, Some(TOOL))?;
    if !matches!(bench.ending(), Some(Ok(text)) if !text.trim().is_empty()) {
        return wrong(
            &format!("a task that used {TOOL} ended with {:?}", bench.ending()),
            "Accept the program's own report of a call to a tool in task.tools.names, then wait for its answer.",
        );
    }
    if bench.outputs.contains(&Output::UsedTool(TOOL.to_owned())) {
        return Ok(());
    }
    wrong(
        &format!("the program used {TOOL}, but the translator didn't say so"),
        "Call replies.used_tool with the name from task.tools.names. Tools::known reads the usual prefixes.",
    )
}

pub fn any_other_tool_is_refused<T: Translator, S: StandIn>(json: &str) -> Checked {
    let Some((spec, operation)) = first_task::<T>(json)? else {
        return Ok(());
    };
    let bench = using::<T, S>(&spec, operation, Some(FOREIGN_TOOL))?;
    let told = bench
        .outputs
        .iter()
        .any(|one| matches!(one, Output::UsedTool(name) if !tools().names.contains(name)));
    if told || matches!(bench.ending(), Some(Err(_))) {
        return Ok(());
    }
    wrong(
        "the program used a tool of its own and the task still succeeded",
        "Fail with Problem::NotAllowed when the program uses a tool that isn't in task.tools.names.",
    )
}

pub fn the_whole_conversation_reaches_the_program<T: Translator, S: StandIn>(json: &str) -> Checked {
    let Some((name, _)) = answers::<T, S>(json)?.into_iter().find(|(_, bench)| !bench.delivered()) else {
        return Ok(());
    };
    wrong(
        &format!("the program was never sent the whole prompt of the task {name}"),
        "Send task.prompt unchanged. It holds the conversation so far, so a reader can change models at any time.",
    )
}

pub fn a_program_that_ends_early_is_a_failure<T: Translator, S: StandIn>(json: &str) -> Checked {
    let Some((spec, operation)) = first_task::<T>(json)? else {
        return Ok(());
    };
    let mut bench = Bench::<T>::open(&spec, operation);
    bench.handle(Input::Exited(Some(1)));
    match bench.ending() {
        Some(Err(_)) => Ok(()),
        Some(Ok(_)) => wrong(
            "the program ended without an answer, but the task succeeded",
            "Handle Input::Exited with replies.fail unless the whole answer has arrived.",
        ),
        None => wrong(
            "the program ended, but the session stayed open",
            "Handle Input::Exited with replies.fail.",
        ),
    }
}

pub fn output_it_cannot_read_is_never_an_answer<T: Translator, S: StandIn>(json: &str) -> Checked {
    let Some((spec, operation)) = first_task::<T>(json)? else {
        return Ok(());
    };
    let mut bench = Bench::<T>::open(&spec, operation);
    let long = "x".repeat(1 << 20);
    for line in [
        "",
        "starting up",
        "null",
        "[]",
        "{}",
        "{\"kind\":7}",
        "{\"unfinished\":",
        &long,
    ] {
        bench.handle(Input::Line(line.to_owned()));
    }
    bench.handle(Input::Exited(Some(0)));
    match bench.ending() {
        Some(Err(_)) => Ok(()),
        Some(Ok(_)) | None => wrong(
            "output that holds no answer didn't fail the task",
            "Ignore a line you don't know, and fail when the program ends without an answer.",
        ),
    }
}

pub fn stopping_ends_the_session<T: Translator, S: StandIn>(json: &str) -> Checked {
    let Some((spec, operation)) = first_task::<T>(json)? else {
        return Ok(());
    };
    let mut bench = Bench::<T>::open(&spec, operation);
    bench.handle(Input::Stop);
    bench.handle(Input::Exited(None));
    if let Some(refused) = bench.refused.first() {
        return wrong(
            &format!("stopping wrote {refused:?}, which the manifest doesn't list"),
            "List the message that stops the program under protocol.lines.",
        );
    }
    match bench.ending() {
        Some(Err(failure)) if failure.problem == Problem::Cancelled => Ok(()),
        ended => wrong(
            &format!("a stopped task ended with {ended:?}"),
            "After Input::Stop, end with Problem::Cancelled.",
        ),
    }
}

pub fn the_account_is_read<T: Translator, S: StandIn>(json: &str) -> Checked {
    if !Bench::<T>::support().operations.contains(&OperationKind::Account) {
        return Ok(());
    }
    let bench = converse::<T, S>(&declared(json)?, Operation::Account)?;
    let read = bench.outputs.iter().any(|one| matches!(one, Output::Account(_)));
    if read && matches!(bench.ending(), Some(Ok(_))) {
        return Ok(());
    }
    wrong(
        "the account check didn't say who is signed in",
        "Push Output::Account, then call replies.finish.",
    )
}

pub fn its_models_have_names<T: Translator, S: StandIn>(json: &str) -> Checked {
    let spec = declared(json)?;
    if spec.models.is_none() {
        return Ok(());
    }
    let bench = converse::<T, S>(&spec, Operation::Models(None))?;
    let listed = bench.outputs.iter().find_map(|one| {
        let Output::Models(models) = one else { return None };
        Some(models.as_slice())
    });
    let named = |models: &[Model]| {
        !models.is_empty()
            && models
                .iter()
                .all(|one| !one.id.is_empty() && !one.label.trim().is_empty())
    };
    if listed.is_some_and(named) && matches!(bench.ending(), Some(Ok(_))) {
        return Ok(());
    }
    wrong(
        "harness.models is declared, but the translator listed no models with names",
        "Push Output::Models with an id and a label for each, then call replies.finish.",
    )
}

pub fn run(check: impl FnOnce() -> Checked) -> Checked {
    wordperch_plugin::contract::run(AGENT_HARNESS, check)
}

#[doc(hidden)]
pub fn hold(check: impl FnOnce() -> Checked) {
    wordperch_plugin::contract::hold(AGENT_HARNESS, check);
}

#[macro_export]
macro_rules! agent_harness_contract {
    ($translator:ty, $stand_in:ty, $manifest:expr) => {
        $crate::agent_harness_contract! { @checks $translator, $stand_in, $manifest;
            the_manifest_declares_it,
            every_task_gets_a_whole_answer,
            streaming_is_what_it_says,
            thinking_is_what_it_says,
            nothing_follows_a_stop,
            wordperchs_tools_are_connected,
            a_task_can_use_wordperchs_tools,
            any_other_tool_is_refused,
            the_whole_conversation_reaches_the_program,
            a_program_that_ends_early_is_a_failure,
            output_it_cannot_read_is_never_an_answer,
            stopping_ends_the_session,
            the_account_is_read,
            its_models_have_names,
        }
    };
    (@checks $translator:ty, $stand_in:ty, $manifest:expr; $($case:ident,)*) => {
        mod agent_harness_contract {
            use super::*;

            $(
                #[test]
                fn $case() {
                    $crate::contract::hold(|| $crate::contract::$case::<$translator, $stand_in>($manifest));
                }
            )*
        }
    };
}
