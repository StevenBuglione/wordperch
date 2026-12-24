use wordperch_harness_api as api;

use super::world::exports::wordperch::plugin::harness as wit;

const DETAIL: usize = 200;

const fn kind(kind: wit::OperationKind) -> api::OperationKind {
    match kind {
        wit::OperationKind::Account => api::OperationKind::Account,
        wit::OperationKind::Models => api::OperationKind::Models,
        wit::OperationKind::Task => api::OperationKind::Task,
        wit::OperationKind::Conversation => api::OperationKind::Conversation,
    }
}

pub(super) fn support(support: wit::Support) -> api::Support {
    api::Support {
        revision: support.revision,
        operations: support.operations.into_iter().map(kind).collect(),
        tasks: support.tasks,
        streaming: support.streaming,
        reasoning: support.reasoning,
        chooses_model: support.chooses_model,
        images: support.images,
        actions: support.actions,
    }
}

fn tools(tools: api::Tools) -> wit::Tools {
    wit::Tools {
        server: tools.server,
        url: tools.url,
        token: tools.token,
        names: tools.names,
    }
}

fn earlier(message: api::EarlierMessage) -> wit::EarlierMessage {
    wit::EarlierMessage {
        speaker: match message.speaker {
            api::Speaker::Reader => wit::Speaker::Reader,
            api::Speaker::Agent => wit::Speaker::Agent,
        },
        text: message.text,
    }
}

const fn work(state: wit::WorkState) -> api::WorkState {
    match state {
        wit::WorkState::Started => api::WorkState::Started,
        wit::WorkState::Finished => api::WorkState::Finished,
        wit::WorkState::Stopped => api::WorkState::Stopped,
        wit::WorkState::Failed => api::WorkState::Failed,
    }
}

pub(super) fn operation(operation: api::Operation) -> wit::Operation {
    match operation {
        api::Operation::Account => wit::Operation::Account,
        api::Operation::Models(text) => wit::Operation::Models(text),
        api::Operation::Task(task) => wit::Operation::Task(wit::Task {
            name: task.name,
            instructions: task.instructions,
            prompt: task.prompt,
            images: task
                .images
                .into_iter()
                .map(|image| wit::Image {
                    media_type: image.media_type,
                    data: image.data,
                })
                .collect(),
            schema: task.schema,
            model: task.model,
            program_version: task.program_version,
            tools: tools(task.tools),
        }),
        api::Operation::Conversation(talk) => wit::Operation::Conversation(wit::Conversation {
            instructions: talk.instructions,
            context: talk.context,
            language: talk.language,
            model: talk.model,
            voice: talk.voice,
            offer: talk.offer,
            actions: talk.actions,
            functions: talk
                .functions
                .into_iter()
                .map(|tool| wit::VoiceFunction {
                    name: tool.name,
                    description: tool.description,
                    parameters: tool.parameters,
                    waits: tool.waits,
                })
                .collect(),
            tools: tools(talk.tools),
            work: talk.work,
            earlier: talk.earlier.into_iter().map(earlier).collect(),
        }),
    }
}

pub(super) fn input(input: api::Input) -> wit::Input {
    match input {
        api::Input::Line(line) => wit::Input::Line(line),
        api::Input::Exited(code) => wit::Input::Exited(code),
        api::Input::Audio(pcm) => wit::Input::Audio(pcm),
        api::Input::Text(text) => wit::Input::Text(text),
        api::Input::Noticed(what) => wit::Input::Noticed(what),
        api::Input::Returned { call, text } => wit::Input::Returned(wit::FunctionResult { call, text }),
        api::Input::Interrupt => wit::Input::Interrupt,
        api::Input::Stop => wit::Input::Stop,
    }
}

const fn problem(problem: wit::Problem) -> api::Problem {
    match problem {
        wit::Problem::SignedOut => api::Problem::SignedOut,
        wit::Problem::Account => api::Problem::Account,
        wit::Problem::Cancelled => api::Problem::Cancelled,
        wit::Problem::Unavailable => api::Problem::Unavailable,
        wit::Problem::Failed => api::Problem::Failed,
        wit::Problem::Unsupported => api::Problem::Unsupported,
        wit::Problem::Credit => api::Problem::Credit,
        wit::Problem::Quota => api::Problem::Quota,
        wit::Problem::OutcomeUnknown => api::Problem::OutcomeUnknown,
        wit::Problem::NotAllowed => api::Problem::NotAllowed,
    }
}

const fn account(state: wit::AccountState) -> api::AccountState {
    match state {
        wit::AccountState::SignedOut => api::AccountState::SignedOut,
        wit::AccountState::Connected => api::AccountState::Connected,
        wit::AccountState::OtherAccount => api::AccountState::OtherAccount,
    }
}

fn model(model: wit::Model) -> api::Model {
    api::Model {
        id: model.id,
        label: model.label,
        about: model.about,
        context: model.context,
        reasoning: model.reasoning,
        images: model.images,
    }
}

fn outcome(outcome: wit::Outcome) -> api::Outcome {
    match outcome {
        wit::Outcome::Finished(text) => api::Outcome::Finished(text),
        wit::Outcome::Failed(failure) => api::Outcome::Failed(api::Failure {
            problem: problem(failure.problem),
            detail: failure.detail.map(|detail| detail.chars().take(DETAIL).collect()),
            seen: None,
        }),
    }
}

pub(super) fn output(output: wit::Output) -> api::Output {
    match output {
        wit::Output::Write(text) => api::Output::Write(text),
        wit::Output::CloseInput => api::Output::CloseInput,
        wit::Output::Started(model) => api::Output::Started(model),
        wit::Output::Reference(id) => api::Output::Reference(id),
        wit::Output::Answer(piece) => api::Output::Answer {
            answer: piece.answer,
            text: piece.text,
            last: piece.last,
        },
        wit::Output::Reasoning(piece) => api::Output::Reasoning {
            text: piece.text,
            last: piece.last,
        },
        wit::Output::Heard(piece) => api::Output::Heard {
            turn: piece.turn,
            text: piece.text,
            last: piece.last,
        },
        wit::Output::Audio(audio) => api::Output::Audio {
            answer: audio.answer,
            pcm: audio.pcm,
        },
        wit::Output::Proposed(proposal) => api::Output::Proposed {
            action: proposal.action,
            turn: proposal.turn,
        },
        wit::Output::Called(called) => api::Output::Called {
            answer: called.answer,
            call: called.call,
            name: called.name,
            arguments: called.arguments,
        },
        wit::Output::Work(done) => api::Output::Work {
            id: done.id,
            state: work(done.state),
        },
        wit::Output::UsedTool(name) => api::Output::UsedTool(name),
        wit::Output::Usage(usage) => api::Output::Usage(api::Usage {
            model: usage.model,
            input_units: usage.input_units,
            output_units: usage.output_units,
        }),
        wit::Output::Account(state) => api::Output::Account(account(state)),
        wit::Output::Models(models) => api::Output::Models(models.into_iter().map(model).collect()),
        wit::Output::Question(passed) => api::Output::Question(passed),
        wit::Output::Ended(end) => api::Output::Ended(outcome(end)),
    }
}

pub(super) const fn ends(output: &wit::Output) -> bool {
    matches!(output, wit::Output::Ended(_))
}
