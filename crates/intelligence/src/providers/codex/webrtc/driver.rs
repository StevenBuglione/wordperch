use std::collections::VecDeque;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use rusty_opus::{OpusDecoder, OpusEncoder};
use serde_json::Value;
use str0m::channel::ChannelId;
use str0m::media::{Frequency, MediaTime, Mid, Pt};
use str0m::net::{DatagramRecv, Protocol, Receive};
use str0m::{Event, IceConnectionState, Input as RtcInput, Output as RtcOutput, Rtc};
use tokio::net::UdpSocket;
use tokio::sync::{mpsc, oneshot};
use wordperch_harness_api::{Failure, Outcome, Output, Problem};

use super::state::{Answers, Turns, nested_str, take_utf16, to_i16};
use super::{
    CHANNEL_LABEL, Command, FIRST_CHUNK_BYTES, FLUSH_IDLE, FRAME_SAMPLES, KEPT_MIC_SAMPLES, LATE_MIC_SAMPLES,
    MAX_DECODE_SAMPLES, MAX_TEXT, MAX_UDP, READY_GRACE, RTP_FRAME_STEP, SILENCE_PEAK, STREAM_CHUNK_BYTES,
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
    pub(super) actions: Vec<String>,
    pub(super) encoder: Box<OpusEncoder>,
    pub(super) decoder: Box<OpusDecoder>,
    pub(super) cmd: mpsc::Receiver<Command>,
    pub(super) out: mpsc::Sender<Output>,
    pub(super) ready: Option<oneshot::Sender<Result<(), Failure>>>,
    pub(super) channel_opened_at: Option<Instant>,
    pub(super) connected: bool,
    pub(super) send_pt: Option<Pt>,
    pub(super) rtp_ts: u64,
    pub(super) mic: VecDeque<f32>,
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
        while self.rtc.is_alive() {
            let Some(timeout) = self.drain().await else {
                break;
            };
            let wait = timeout.saturating_duration_since(Instant::now());
            let awake = tokio::select! {
                biased;
                cmd = self.cmd.recv() => self.handle_command(cmd).await,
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
                if self.handle_event(event).await {
                    DrainStep::Continue
                } else {
                    DrainStep::Stop
                }
            }
            Err(error) => {
                self.poll_failed(&error).await;
                DrainStep::Stop
            }
        }
    }

    async fn poll_failed(&mut self, error: &str0m::RtcError) {
        tracing::warn!(%error, "codex webrtc poll error");
        self.fail(Failure::new(Problem::Unavailable, "voice connection failed"))
            .await;
    }

    async fn handle_command(&mut self, cmd: Option<Command>) -> bool {
        match cmd {
            Some(Command::Audio(pcm)) => {
                self.queue_mic(&pcm);
                true
            }
            Some(Command::Ask) => {
                self.flush_audio().await;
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
            self.flush_audio().await;
        }
        self.send_opus_frame(now);
        true
    }

    fn handle_timeout(&mut self) -> bool {
        if let Err(error) = self.rtc.handle_input(RtcInput::Timeout(Instant::now())) {
            tracing::warn!(%error, "codex webrtc timeout error");
        }
        true
    }

    async fn handle_event(&mut self, event: Event) -> bool {
        #[expect(clippy::wildcard_enum_match_arm, reason = "str0m::Event is non_exhaustive")]
        match event {
            Event::Connected => {
                self.connected = true;
                true
            }
            Event::IceConnectionStateChange(IceConnectionState::Disconnected) => {
                self.fail(Failure::new(Problem::Unavailable, "voice connection dropped"))
                    .await;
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
                    self.fail(Failure::new(Problem::Unavailable, "voice channel closed"))
                        .await;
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
                self.handle_oai_event(text).await
            }
            Event::MediaData(media) => {
                self.handle_media(&media.data).await;
                true
            }
            _ => true,
        }
    }

    async fn handle_oai_transcript(&mut self, kind: &str, value: &Value) -> bool {
        match kind {
            "input_transcript.added" => {
                if let Some(text) = nested_str(value, &["item", "text"]) {
                    self.emit_heard(text, false).await;
                }
            }
            "conversation.item.input_audio_transcription.delta" => {
                if let Some(text) = value.get("delta").and_then(Value::as_str) {
                    self.emit_heard(text, false).await;
                }
            }
            "conversation.item.input_audio_transcription.completed" => {
                if let Some(text) = value.get("transcript").and_then(Value::as_str) {
                    self.emit_heard(text, true).await;
                }
            }
            "output_transcript.added" => {
                if let Some(text) = nested_str(value, &["item", "text"]) {
                    self.emit_answer(text, false).await;
                }
            }
            "response.output_audio_transcript.delta" | "response.audio_transcript.delta" => {
                if let Some(text) = value.get("delta").and_then(Value::as_str) {
                    self.emit_answer(text, false).await;
                }
            }
            "response.output_audio_transcript.done" | "response.audio_transcript.done" => {
                if let Some(text) = value.get("transcript").and_then(Value::as_str) {
                    self.emit_answer(text, true).await;
                }
            }
            _ => return false,
        }
        true
    }

    async fn handle_oai_event(&mut self, raw: &str) -> bool {
        let Ok(value) = serde_json::from_str::<Value>(raw) else {
            return true;
        };
        let Some(kind) = value.get("type").and_then(Value::as_str) else {
            return true;
        };
        if self.handle_oai_transcript(kind, &value).await {
            return true;
        }
        match kind {
            "session.started" | "session.created" => {
                self.mark_ready();
                true
            }
            "turn.done" => self.handle_turn_done(&value).await,
            "delegation.created" => {
                self.handle_delegation(&value).await;
                true
            }
            "session.ended" => {
                self.flush_audio().await;
                self.fail(Failure::new(Problem::Unavailable, "closed the voice")).await;
                false
            }
            "error" => {
                let code = nested_str(&value, &["error", "code"]).unwrap_or("unknown");
                tracing::warn!(code, "codex webrtc realtime error");
                self.fail(Failure::new(Problem::Unavailable, "voice error")).await;
                false
            }
            other => {
                tracing::debug!(event = other, "codex webrtc oai-event");
                true
            }
        }
    }

    async fn handle_turn_done(&mut self, value: &Value) -> bool {
        let Some(role) = nested_str(value, &["turn", "role"]) else {
            return true;
        };
        let transcript = nested_str(value, &["turn", "transcript"]).unwrap_or("");
        match role {
            "user" if !transcript.trim().is_empty() => {
                self.emit_heard(transcript, true).await;
            }
            "assistant" => {
                self.flush_audio().await;
                self.emit_answer(transcript, true).await;
            }
            _ => {}
        }
        true
    }

    async fn handle_delegation(&mut self, value: &Value) {
        if nested_str(value, &["item", "target"]) != Some("client") {
            return;
        }
        let asked = nested_str(value, &["item", "input_transcript"])
            .or_else(|| nested_str(value, &["item", "text"]))
            .map(str::trim);
        let Some(asked) = asked else {
            return;
        };
        let Some(action) = self.actions.iter().find(|action| action.as_str() == asked).cloned() else {
            return;
        };
        let Some(turn) = self.turns.finished.take() else {
            return;
        };
        drop(self.out.send(Output::Proposed { action, turn }).await);
    }

    async fn emit_heard(&mut self, text: &str, last: bool) {
        if self.turns.begins() {
            self.answers.talked_over(Instant::now());
            self.forget_audio();
        }
        let turn = self.turns.heard(last);
        if last {
            self.answers.turn_ended();
        }
        let text = take_utf16(text, MAX_TEXT).to_owned();
        drop(self.out.send(Output::Heard { turn, text, last }).await);
    }

    async fn emit_answer(&mut self, text: &str, last: bool) {
        let Some(answer) = self.answers.transcript(last) else {
            return;
        };
        let text = take_utf16(text, MAX_TEXT).to_owned();
        drop(self.out.send(Output::Answer { answer, text, last }).await);
    }

    async fn handle_media(&mut self, packet: &[u8]) {
        if packet.is_empty() {
            return;
        }
        let mut decoded = [0.0f32; MAX_DECODE_SAMPLES];
        let Ok(samples) = self.decoder.decode(packet, MAX_DECODE_SAMPLES, &mut decoded) else {
            return;
        };
        let Some(slice) = decoded.get(..samples) else {
            return;
        };
        let mut pcm = Vec::with_capacity(samples * 2);
        let mut peak: i16 = 0;
        for &sample in slice {
            let value = to_i16(sample);
            peak = peak.max(value.saturating_abs());
            pcm.extend_from_slice(&value.to_le_bytes());
        }
        let now = Instant::now();
        let voiced = peak > SILENCE_PEAK;
        let Some(answer) = self.answers.audio(voiced, now) else {
            self.flush_audio().await;
            return;
        };
        if self.out_answer.is_some_and(|prev| prev != answer) {
            self.flush_audio().await;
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
            self.flush_audio().await;
        }
    }

    fn forget_audio(&mut self) {
        self.out_pcm.clear();
        self.out_answer = None;
        self.last_audio_at = None;
    }

    async fn flush_audio(&mut self) {
        if self.out_pcm.is_empty() {
            return;
        }
        let Some(answer) = self.out_answer else {
            self.out_pcm.clear();
            return;
        };
        let pcm = std::mem::take(&mut self.out_pcm);
        self.answers.sent_in_answer += 1;
        drop(self.out.send(Output::Audio { answer, pcm }).await);
    }

    fn queue_mic(&mut self, pcm: &[u8]) {
        for &[lo, hi] in pcm.as_chunks::<2>().0 {
            let sample = i16::from_le_bytes([lo, hi]);
            self.mic.push_back(f32::from(sample) / 32_768.0);
        }
        if self.mic.len() > LATE_MIC_SAMPLES {
            self.mic.drain(..self.mic.len() - KEPT_MIC_SAMPLES);
        }
    }

    fn send_opus_frame(&mut self, now: Instant) {
        let mut frame = [0.0f32; FRAME_SAMPLES];
        for slot in &mut frame {
            *slot = self.mic.pop_front().unwrap_or(0.0);
        }
        let mut encoded = [0u8; 1_500];
        let Ok(len) = self.encoder.encode(&frame, FRAME_SAMPLES, &mut encoded) else {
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
        let time = MediaTime::new(self.rtp_ts, Frequency::FORTY_EIGHT_KHZ);
        self.rtp_ts = self.rtp_ts.wrapping_add(RTP_FRAME_STEP);
        drop(writer.write(pt, now, time, payload));
    }

    fn mark_ready(&mut self) {
        if let Some(ready) = self.ready.take() {
            drop(ready.send(Ok(())));
        }
    }

    async fn fail(&mut self, failure: Failure) {
        if let Some(ready) = self.ready.take() {
            drop(ready.send(Err(failure)));
            return;
        }
        if !self.stopping {
            drop(self.out.send(Output::Ended(Outcome::Failed(failure))).await);
        }
    }

    async fn shutdown(mut self) {
        self.flush_audio().await;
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
