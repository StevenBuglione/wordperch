use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use rusty_opus::OpusEncoder;
use serde_json::Value;
use str0m::channel::ChannelId;
use str0m::media::{Frequency, MediaTime, Mid, Pt};
use str0m::net::{DatagramRecv, Protocol, Receive};
use str0m::{Event, IceConnectionState, Input as RtcInput, Output as RtcOutput, Rtc};
use tokio::net::UdpSocket;
use tokio::sync::{mpsc, oneshot};
use wordperch_harness_api::{Failure, Outcome, Output, Problem};

use super::microphone::{Beat, Due, Frame, Microphone};
use super::sound::Ear;
use super::state::{Answers, Turns, nested_str, take_utf16, to_i16};
use super::{
    CHANNEL_LABEL, Command, FIRST_CHUNK_BYTES, FLUSH_IDLE, FRAME_SAMPLES, MAX_TEXT, MAX_UDP, READY_GRACE,
    RTP_FRAME_STEP, SILENCE_PEAK, STREAM_CHUNK_BYTES,
};

enum DrainStep {
    Continue,
    Timeout(Instant),
    Stop,
}

pub(super) struct Driver {
    pub(super) rtc: Box<Rtc>,
    pub(super) socket: UdpSocket,
    pub(super) local_addr: SocketAddr,
    pub(super) mid: Mid,
    pub(super) expected_channel: ChannelId,
    pub(super) encoder: Box<OpusEncoder>,
    pub(super) ear: Ear,
    pub(super) cmd: mpsc::Receiver<Command>,
    pub(super) out: mpsc::Sender<Output>,
    pub(super) ready: Option<oneshot::Sender<Result<(), Failure>>>,
    pub(super) channel_opened_at: Option<Instant>,
    pub(super) connected: bool,
    pub(super) send_pt: Option<Pt>,
    pub(super) rtp_ts: u64,
    pub(super) beat: Beat,
    pub(super) microphone: Microphone,
    pub(super) waited: Arc<AtomicU64>,
    pub(super) behind: bool,
    pub(super) out_pcm: Vec<u8>,
    pub(super) out_answer: Option<u32>,
    pub(super) last_audio_at: Option<Instant>,
    pub(super) answers: Answers,
    pub(super) turns: Turns,
    pub(super) stopping: bool,
}

impl Driver {
    pub(super) async fn run(mut self) {
        let mut udp = vec![0u8; MAX_UDP];
        let mut tick = tokio::time::interval(Duration::from_millis(20));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        while self.rtc.is_alive() && !self.behind {
            let Some(timeout) = self.drain().await else {
                break;
            };
            let wait = timeout.saturating_duration_since(Instant::now());
            let awake = tokio::select! {
                biased;
                cmd = self.cmd.recv() => self.handle_command(cmd),
                recv = self.socket.recv_from(&mut udp) => self.handle_udp(&recv, &udp),
                _ = tick.tick(), if self.connected => self.handle_tick().await,
                () = tokio::time::sleep(wait) => self.handle_timeout(),
            };
            if !awake {
                break;
            }
        }
        self.shutdown().await;
    }

    async fn drain(&mut self) -> Option<Instant> {
        loop {
            match self.step_output().await {
                DrainStep::Continue => {}
                DrainStep::Timeout(at) => return Some(at),
                DrainStep::Stop => return None,
            }
        }
    }

    async fn step_output(&mut self) -> DrainStep {
        match self.rtc.poll_output() {
            Ok(RtcOutput::Timeout(at)) => DrainStep::Timeout(at),
            Ok(RtcOutput::Transmit(tx)) => {
                drop(self.socket.send_to(&tx.contents, tx.destination).await);
                DrainStep::Continue
            }
            Ok(RtcOutput::Event(event)) => {
                if self.handle_event(event) {
                    DrainStep::Continue
                } else {
                    DrainStep::Stop
                }
            }
            Err(error) => {
                self.poll_failed(&error);
                DrainStep::Stop
            }
        }
    }

    fn poll_failed(&mut self, error: &str0m::RtcError) {
        tracing::warn!(%error, "codex webrtc poll error");
        self.fail(Failure::new(Problem::Unavailable, "voice connection failed"));
    }

    fn handle_command(&mut self, cmd: Option<Command>) -> bool {
        match cmd {
            Some(Command::Audio(pcm)) => {
                self.microphone.hear(&pcm);
                self.waits();
                true
            }
            Some(Command::Ask) => {
                self.flush_audio();
                self.answers.ask();
                true
            }
            Some(Command::Interrupt) => {
                self.answers.interrupt();
                self.forget_audio();
                true
            }
            Some(Command::Stop) | None => {
                self.stopping = true;
                false
            }
        }
    }

    fn handle_udp(&mut self, recv: &std::io::Result<(usize, SocketAddr)>, buf: &[u8]) -> bool {
        let Ok(&(len, source)) = recv.as_ref() else {
            return true;
        };
        let Some(slice) = buf.get(..len) else {
            return true;
        };
        let Ok(contents) = DatagramRecv::try_from(slice) else {
            return true;
        };
        let packet = Receive {
            proto: Protocol::Udp,
            source,
            destination: self.local_addr,
            contents,
        };
        if let Err(error) = self.rtc.handle_input(RtcInput::Receive(Instant::now(), packet)) {
            tracing::warn!(%error, "codex webrtc receive error");
        }
        true
    }

    async fn handle_tick(&mut self) -> bool {
        let now = Instant::now();
        if let Some(opened) = self.channel_opened_at
            && self.ready.is_some()
            && now.saturating_duration_since(opened) >= READY_GRACE
        {
            self.mark_ready();
        }
        if let Some(last) = self.last_audio_at
            && !self.out_pcm.is_empty()
            && now.saturating_duration_since(last) >= FLUSH_IDLE
        {
            self.flush_audio();
        }
        self.send_sound().await
    }

    fn handle_timeout(&mut self) -> bool {
        if let Err(error) = self.rtc.handle_input(RtcInput::Timeout(Instant::now())) {
            tracing::warn!(%error, "codex webrtc timeout error");
        }
        true
    }

    fn handle_event(&mut self, event: Event) -> bool {
        #[expect(clippy::wildcard_enum_match_arm, reason = "str0m::Event is non_exhaustive")]
        match event {
            Event::Connected => {
                self.connected = true;
                true
            }
            Event::IceConnectionStateChange(IceConnectionState::Disconnected) => {
                self.fail(Failure::new(Problem::Unavailable, "voice connection dropped"));
                false
            }
            Event::ChannelOpen(id, label) => {
                if id == self.expected_channel || label == CHANNEL_LABEL {
                    self.channel_opened_at = Some(Instant::now());
                }
                true
            }
            Event::ChannelClose(id) => {
                if id == self.expected_channel {
                    self.fail(Failure::new(Problem::Unavailable, "voice channel closed"));
                    return false;
                }
                true
            }
            Event::ChannelData(data) => {
                if data.binary {
                    return true;
                }
                let Ok(text) = std::str::from_utf8(&data.data) else {
                    return true;
                };
                self.handle_oai_event(text)
            }
            Event::MediaData(media) => {
                self.handle_media(**media.seq_range.start(), &media.data);
                true
            }
            _ => true,
        }
    }

    fn handle_oai_transcript(&mut self, kind: &str, value: &Value) -> bool {
        match kind {
            "input_transcript.added" => {
                if let Some(text) = nested_str(value, &["item", "text"]) {
                    self.emit_heard(text, false);
                }
            }
            "conversation.item.input_audio_transcription.delta" => {
                if let Some(text) = value.get("delta").and_then(Value::as_str) {
                    self.emit_heard(text, false);
                }
            }
            "conversation.item.input_audio_transcription.completed" => {
                if let Some(text) = value.get("transcript").and_then(Value::as_str) {
                    self.emit_heard(text, true);
                }
            }
            "output_transcript.added" => {
                if let Some(text) = nested_str(value, &["item", "text"]) {
                    self.emit_answer(text, false);
                }
            }
            "response.output_audio_transcript.delta" | "response.audio_transcript.delta" => {
                if let Some(text) = value.get("delta").and_then(Value::as_str) {
                    self.emit_answer(text, false);
                }
            }
            "response.output_audio_transcript.done" | "response.audio_transcript.done" => {
                if let Some(text) = value.get("transcript").and_then(Value::as_str) {
                    self.emit_answer(text, true);
                }
            }
            _ => return false,
        }
        true
    }

    fn handle_oai_event(&mut self, raw: &str) -> bool {
        let Ok(value) = serde_json::from_str::<Value>(raw) else {
            return true;
        };
        let Some(kind) = value.get("type").and_then(Value::as_str) else {
            return true;
        };
        if self.handle_oai_transcript(kind, &value) {
            return true;
        }
        match kind {
            "session.started" | "session.created" => {
                self.mark_ready();
                true
            }
            "turn.done" => self.handle_turn_done(&value),
            "session.ended" => {
                self.flush_audio();
                self.fail(Failure::new(Problem::Unavailable, "closed the voice"));
                false
            }
            "error" => {
                let code = nested_str(&value, &["error", "code"]).unwrap_or("unknown");
                tracing::warn!(code, "codex webrtc realtime error");
                self.fail(Failure::new(Problem::Unavailable, "voice error"));
                false
            }
            other => {
                tracing::debug!(event = other, "codex webrtc oai-event");
                true
            }
        }
    }

    fn handle_turn_done(&mut self, value: &Value) -> bool {
        let Some(role) = nested_str(value, &["turn", "role"]) else {
            return true;
        };
        let transcript = nested_str(value, &["turn", "transcript"]).unwrap_or("");
        match role {
            "user" if !transcript.trim().is_empty() => {
                self.emit_heard(transcript, true);
            }
            "assistant" => {
                self.flush_audio();
                self.emit_answer(transcript, true);
            }
            _ => {}
        }
        true
    }

    fn emit_heard(&mut self, text: &str, last: bool) {
        if self.turns.begins() {
            self.answers.talked_over(Instant::now());
            self.forget_audio();
        }
        let turn = self.turns.heard(last);
        if last {
            self.answers.turn_ended();
        }
        let text = take_utf16(text, MAX_TEXT).to_owned();
        self.tell(Output::Heard { turn, text, last });
    }

    fn emit_answer(&mut self, text: &str, last: bool) {
        let Some(answer) = self.answers.transcript(last) else {
            return;
        };
        let text = take_utf16(text, MAX_TEXT).to_owned();
        self.tell(Output::Answer { answer, text, last });
    }

    fn handle_media(&mut self, number: u64, packet: &[u8]) {
        let sound = self.ear.hear(number, packet);
        if sound.is_empty() {
            return;
        }
        let mut pcm = Vec::with_capacity(sound.len() * 2);
        let mut peak: i16 = 0;
        for sample in sound {
            let value = to_i16(sample);
            peak = peak.max(value.saturating_abs());
            pcm.extend_from_slice(&value.to_le_bytes());
        }
        let now = Instant::now();
        let voiced = peak > SILENCE_PEAK;
        let Some(answer) = self.answers.audio(voiced, now) else {
            self.flush_audio();
            return;
        };
        if self.out_answer.is_some_and(|prev| prev != answer) {
            self.flush_audio();
        }
        self.out_answer = Some(answer);
        self.out_pcm.extend_from_slice(&pcm);
        self.last_audio_at = Some(now);
        let threshold = if self.answers.sent_in_answer == 0 {
            FIRST_CHUNK_BYTES
        } else {
            STREAM_CHUNK_BYTES
        };
        if self.out_pcm.len() >= threshold {
            self.flush_audio();
        }
    }

    fn tell(&mut self, output: Output) {
        self.behind |= self.out.try_send(output).is_err();
    }

    fn forget_audio(&mut self) {
        self.out_pcm.clear();
        self.out_answer = None;
        self.last_audio_at = None;
    }

    fn flush_audio(&mut self) {
        if self.out_pcm.is_empty() {
            return;
        }
        let Some(answer) = self.out_answer else {
            self.out_pcm.clear();
            return;
        };
        let pcm = std::mem::take(&mut self.out_pcm);
        self.answers.sent_in_answer += 1;
        self.tell(Output::Audio { answer, pcm });
    }

    fn waits(&self) {
        let longest = u64::try_from(self.microphone.longest().as_millis()).unwrap_or(u64::MAX);
        self.waited.store(longest, Ordering::Relaxed);
    }

    async fn send_sound(&mut self) -> bool {
        let Due { skipped, frames } = self.beat.due(Instant::now());
        self.rtp_ts = self.rtp_ts.wrapping_add(skipped * RTP_FRAME_STEP);
        for _ in 0..frames {
            let frame = self.microphone.frame();
            self.send_frame(&frame);
            if self.drain().await.is_none() {
                return false;
            }
        }
        true
    }

    fn send_frame(&mut self, frame: &Frame) {
        let time = MediaTime::new(self.rtp_ts, Frequency::FORTY_EIGHT_KHZ);
        self.rtp_ts = self.rtp_ts.wrapping_add(RTP_FRAME_STEP);
        let mut encoded = [0u8; 1_500];
        let Ok(len) = self.encoder.encode(frame, FRAME_SAMPLES, &mut encoded) else {
            return;
        };
        let Some(payload) = encoded.get(..len) else {
            return;
        };
        let Some(writer) = self.rtc.writer(self.mid) else {
            return;
        };
        let pt = if let Some(pt) = self.send_pt {
            pt
        } else {
            let Some(found) = writer.payload_params().next().map(str0m::format::PayloadParams::pt) else {
                return;
            };
            self.send_pt = Some(found);
            found
        };
        drop(writer.write(pt, Instant::now(), time, payload));
    }

    fn mark_ready(&mut self) {
        if let Some(ready) = self.ready.take() {
            drop(ready.send(Ok(())));
        }
    }

    fn fail(&mut self, failure: Failure) {
        if let Some(ready) = self.ready.take() {
            drop(ready.send(Err(failure)));
            return;
        }
        if !self.stopping {
            self.tell(Output::Ended(Outcome::Failed(failure)));
        }
    }

    async fn shutdown(mut self) {
        self.flush_audio();
        if let Some(ready) = self.ready.take() {
            drop(ready.send(Err(Failure::new(Problem::Unavailable, "voice connection closed"))));
        }
        drop(self.rtc.close());
        for _ in 0..8 {
            match self.rtc.poll_output() {
                Ok(RtcOutput::Transmit(tx)) => {
                    drop(self.socket.send_to(&tx.contents, tx.destination).await);
                }
                Ok(RtcOutput::Timeout(_) | RtcOutput::Event(_)) | Err(_) => break,
            }
        }
    }
}
