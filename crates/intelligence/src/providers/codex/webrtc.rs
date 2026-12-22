use std::collections::VecDeque;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rusty_opus::{Application, OpusDecoder, OpusEncoder};
use serde_json::Value;
use str0m::change::{SdpAnswer, SdpPendingOffer};
use str0m::channel::ChannelId;
use str0m::media::{Direction, Frequency, MediaKind, MediaTime, Mid, Pt};
use str0m::net::{DatagramRecv, Protocol, Receive};
use str0m::{Candidate, Event, IceConnectionState, Input as RtcInput, Output as RtcOutput, Rtc};
use tokio::net::UdpSocket;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use wordperch_harness_api::{Failure, Outcome, Output, Problem};

const SAMPLE_RATE: i32 = 24_000;
const FRAME_SAMPLES: usize = 480;
const MAX_DECODE_SAMPLES: usize = 2_880;
const RTP_FRAME_STEP: u64 = 960;
const MAX_MIC_SAMPLES: usize = 48_000;
const OPUS_BITRATE_BPS: i32 = 32_000;
const FIRST_CHUNK_BYTES: usize = FRAME_SAMPLES * 2 * 2;
const STREAM_CHUNK_BYTES: usize = FRAME_SAMPLES * 2 * 5;
const FLUSH_IDLE: Duration = Duration::from_millis(60);
const TRAIL_SILENCE_FRAMES: u32 = 15;
const TRAIL_MAX: Duration = Duration::from_secs(3);
const SILENCE_PEAK: i16 = 64;
const READY_GRACE: Duration = Duration::from_secs(2);
const CHANNEL_LABEL: &str = "oai-events";
const COMMAND_QUEUE: usize = 64;
const OUTPUT_QUEUE: usize = 64;
const MAX_UDP: usize = 4_096;
const MAX_TEXT: usize = 4_000;

enum Command {
    Audio(Vec<u8>),
    Ask,
    Interrupt,
    Stop,
}

enum DrainStep {
    Continue,
    Timeout(Instant),
    Stop,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Words {
    #[default]
    Coming,
    Said,
    Stopped,
}

#[derive(Debug, Default)]
struct Answers {
    current: u32,
    asked: bool,
    muted: bool,
    audio_open: bool,
    words: Words,
    ended_at: Option<Instant>,
    trailing_silence: u32,
    sent_in_answer: usize,
}

impl Answers {
    const fn begins(&self) -> bool {
        self.asked || (self.current == 0 && !self.muted)
    }

    fn begin(&mut self) {
        self.current += 1;
        self.asked = false;
        self.muted = false;
        self.audio_open = true;
        self.words = Words::Coming;
        self.ended_at = None;
        self.trailing_silence = 0;
        self.sent_in_answer = 0;
    }

    fn transcript(&mut self, last: bool) -> Option<u32> {
        if self.words == Words::Stopped && !self.asked {
            return None;
        }
        if self.begins() {
            self.begin();
        }
        if last {
            self.words = Words::Said;
            self.ended_at = Some(Instant::now());
            self.trailing_silence = 0;
        }
        (!self.muted).then_some(self.current)
    }

    fn trail_open(&mut self, voiced: bool, now: Instant) -> bool {
        if self
            .ended_at
            .is_some_and(|at| now.saturating_duration_since(at) >= TRAIL_MAX)
        {
            self.audio_open = false;
            return false;
        }
        if voiced {
            self.trailing_silence = 0;
            return true;
        }
        self.trailing_silence += 1;
        if self.trailing_silence >= TRAIL_SILENCE_FRAMES {
            self.audio_open = false;
            return false;
        }
        true
    }

    fn audio(&mut self, voiced: bool, now: Instant) -> Option<u32> {
        if self.muted {
            return None;
        }
        if self.audio_open {
            let open = self.words != Words::Said || self.trail_open(voiced, now);
            return open.then_some(self.current);
        }
        if self.asked && voiced {
            self.begin();
            return Some(self.current);
        }
        None
    }

    const fn interrupt(&mut self) {
        if self.current > 0 && !self.muted && matches!(self.words, Words::Coming) {
            self.words = Words::Stopped;
        }
        self.muted = true;
        self.asked = false;
        self.audio_open = false;
        self.ended_at = None;
    }

    const fn ask(&mut self) {
        self.asked = true;
        self.muted = false;
    }

    const fn speaks(&mut self) {
        self.asked = true;
        if self.muted {
            self.muted = false;
        }
    }
}

#[derive(Debug, Default)]
struct Turns {
    current: u32,
    speaking: bool,
    finished: Option<u32>,
}

impl Turns {
    fn heard(&mut self, last: bool) -> u32 {
        if !self.speaking {
            self.current += 1;
        }
        self.speaking = !last;
        if last {
            self.finished = Some(self.current);
        }
        self.current
    }
}

pub(crate) struct PendingWebRtc {
    rtc: Box<Rtc>,
    socket: UdpSocket,
    local_addr: SocketAddr,
    mid: Mid,
    channel: ChannelId,
    pending: SdpPendingOffer,
    offer: String,
}

impl std::fmt::Debug for PendingWebRtc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PendingWebRtc")
            .field("local_addr", &self.local_addr)
            .finish_non_exhaustive()
    }
}

pub(crate) struct WebRtcSession {
    cmd: mpsc::Sender<Command>,
    out: mpsc::Receiver<Output>,
    task: JoinHandle<()>,
    patience: Duration,
}

impl std::fmt::Debug for WebRtcSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WebRtcSession").finish_non_exhaustive()
    }
}

impl PendingWebRtc {
    pub(crate) async fn prepare() -> Result<Self, Failure> {
        Self::prepare_at(None).await
    }

    pub(crate) async fn prepare_at(local_ip: Option<IpAddr>) -> Result<Self, Failure> {
        let bind_ip = local_ip.unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
        let socket = UdpSocket::bind(SocketAddr::new(bind_ip, 0))
            .await
            .map_err(|_| Failure::new(Problem::Unavailable, "could not open voice socket"))?;
        let bound_port = socket
            .local_addr()
            .map_err(|_| Failure::new(Problem::Unavailable, "could not read voice socket address"))?
            .port();
        let candidate_ip = local_ip.unwrap_or_else(discover_local_ip);
        let local_addr = SocketAddr::new(candidate_ip, bound_port);
        let provider = Arc::new(str0m::crypto::from_feature_flags());
        let mut rtc = Box::new(
            Rtc::builder()
                .set_crypto_provider(provider)
                .clear_codecs()
                .enable_opus(true, false)
                .build(Instant::now()),
        );
        let candidate = Candidate::host(local_addr, Protocol::Udp)
            .map_err(|_| Failure::new(Problem::Unavailable, "could not configure voice candidate"))?;
        rtc.add_local_candidate(candidate);
        let mut api = rtc.sdp_api();
        let mid = api.add_media(MediaKind::Audio, Direction::SendRecv, None, None, None);
        let channel = api.add_channel(CHANNEL_LABEL.to_owned());
        let (offer, pending) = api
            .apply()
            .ok_or_else(|| Failure::new(Problem::Failed, "could not build voice offer"))?;
        Ok(Self {
            rtc,
            socket,
            local_addr,
            mid,
            channel,
            pending,
            offer: offer.to_sdp_string(),
        })
    }

    pub(crate) fn offer(&self) -> &str {
        &self.offer
    }

    pub(crate) async fn connect(
        mut self,
        answer_sdp: &str,
        actions: Vec<String>,
        patience: Duration,
    ) -> Result<WebRtcSession, Failure> {
        let answer = SdpAnswer::from_sdp_string(answer_sdp)
            .map_err(|_| Failure::new(Problem::Failed, "returned an invalid voice answer"))?;
        self.rtc
            .sdp_api()
            .accept_answer(self.pending, answer)
            .map_err(|_| Failure::new(Problem::Failed, "could not accept voice answer"))?;
        let encoder = Box::new(build_encoder()?);
        let decoder = Box::new(
            OpusDecoder::new(SAMPLE_RATE, 1)
                .map_err(|_| Failure::new(Problem::Failed, "could not start voice decoder"))?,
        );
        let (cmd_tx, cmd_rx) = mpsc::channel(COMMAND_QUEUE);
        let (out_tx, out_rx) = mpsc::channel(OUTPUT_QUEUE);
        let (ready_tx, ready_rx) = oneshot::channel();
        let driver = Driver {
            rtc: self.rtc,
            socket: self.socket,
            local_addr: self.local_addr,
            mid: self.mid,
            expected_channel: self.channel,
            actions,
            encoder,
            decoder,
            cmd: cmd_rx,
            out: out_tx,
            ready: Some(ready_tx),
            channel_opened_at: None,
            connected: false,
            send_pt: None,
            rtp_ts: 0,
            mic: VecDeque::new(),
            out_pcm: Vec::new(),
            out_answer: None,
            last_audio_at: None,
            answers: Answers::default(),
            turns: Turns::default(),
            stopping: false,
        };
        let task = tokio::spawn(driver.run());
        let connected = tokio::time::timeout(patience, ready_rx).await;
        match connected {
            Ok(Ok(Ok(()))) => Ok(WebRtcSession {
                cmd: cmd_tx,
                out: out_rx,
                task,
                patience,
            }),
            Ok(Ok(Err(failure))) => {
                task.abort();
                Err(failure)
            }
            Ok(Err(_)) => {
                task.abort();
                Err(Failure::new(Problem::Unavailable, "voice connection closed early"))
            }
            Err(_) => {
                task.abort();
                Err(Failure::new(Problem::OutcomeUnknown, "voice connection timed out"))
            }
        }
    }
}

impl WebRtcSession {
    pub(crate) async fn audio(&self, pcm: Vec<u8>) {
        drop(self.cmd.send(Command::Audio(pcm)).await);
    }

    pub(crate) async fn ask(&self) {
        drop(self.cmd.send(Command::Ask).await);
    }

    pub(crate) async fn interrupt(&self) {
        drop(self.cmd.send(Command::Interrupt).await);
    }

    pub(crate) async fn stop(&self) {
        drop(self.cmd.send(Command::Stop).await);
    }

    pub(crate) async fn heard(&mut self) -> Option<Output> {
        self.out.recv().await
    }

    pub(crate) async fn close(self) {
        drop(self.cmd.send(Command::Stop).await);
        drop(self.out);
        let handle = self.task.abort_handle();
        if tokio::time::timeout(self.patience.min(Duration::from_secs(3)), self.task)
            .await
            .is_err()
        {
            handle.abort();
        }
    }
}

struct Driver {
    rtc: Box<Rtc>,
    socket: UdpSocket,
    local_addr: SocketAddr,
    mid: Mid,
    expected_channel: ChannelId,
    actions: Vec<String>,
    encoder: Box<OpusEncoder>,
    decoder: Box<OpusDecoder>,
    cmd: mpsc::Receiver<Command>,
    out: mpsc::Sender<Output>,
    ready: Option<oneshot::Sender<Result<(), Failure>>>,
    channel_opened_at: Option<Instant>,
    connected: bool,
    send_pt: Option<Pt>,
    rtp_ts: u64,
    mic: VecDeque<f32>,
    out_pcm: Vec<u8>,
    out_answer: Option<u32>,
    last_audio_at: Option<Instant>,
    answers: Answers,
    turns: Turns,
    stopping: bool,
}

impl Driver {
    async fn run(mut self) {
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
                self.answers.speaks();
                true
            }
            Some(Command::Ask) => {
                self.flush_audio().await;
                self.answers.ask();
                true
            }
            Some(Command::Interrupt) => {
                self.answers.interrupt();
                self.out_pcm.clear();
                self.out_answer = None;
                self.last_audio_at = None;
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
        let turn = self.turns.heard(last);
        if last {
            self.answers.ask();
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
            if self.mic.len() >= MAX_MIC_SAMPLES {
                self.mic.pop_front();
            }
            let sample = i16::from_le_bytes([lo, hi]);
            self.mic.push_back(f32::from(sample) / 32_768.0);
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

fn build_encoder() -> Result<OpusEncoder, Failure> {
    let mut encoder = OpusEncoder::new(SAMPLE_RATE, 1, Application::Voip)
        .map_err(|_| Failure::new(Problem::Failed, "could not start voice encoder"))?;
    encoder.bitrate_bps = OPUS_BITRATE_BPS;
    encoder.lsb_depth = 16;
    Ok(encoder)
}

fn discover_local_ip() -> IpAddr {
    std::net::UdpSocket::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0))
        .and_then(|socket| {
            socket.connect(SocketAddr::new(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), 443))?;
            socket.local_addr().map(|addr| addr.ip())
        })
        .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST))
}

fn nested_str<'a>(value: &'a Value, path: &[&str]) -> Option<&'a str> {
    let mut cursor = value;
    for key in path {
        cursor = cursor.get(*key)?;
    }
    cursor.as_str()
}

fn take_utf16(text: &str, units: usize) -> &str {
    let mut used = 0;
    let end = text.char_indices().find_map(|(at, ch)| {
        used += ch.len_utf16();
        (used > units).then_some(at)
    });
    end.and_then(|at| text.get(..at)).unwrap_or(text)
}

#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "clamped PCM sample in [-32767, 32767] fits in i16"
)]
fn to_i16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * 32_767.0).round() as i16
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use str0m::change::SdpOffer;

    struct RemotePeer {
        socket: UdpSocket,
        local_addr: SocketAddr,
        rtc: Rtc,
        mid: Option<Mid>,
        channel: Option<ChannelId>,
        connected: bool,
        send_pt: Option<Pt>,
        rtp_ts: u64,
        encoder: OpusEncoder,
        decoder: OpusDecoder,
    }

    impl RemotePeer {
        async fn accept(offer_sdp: &str) -> (Self, String) {
            let socket = UdpSocket::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0))
                .await
                .unwrap();
            let local_addr = socket.local_addr().unwrap();
            let provider = Arc::new(str0m::crypto::from_feature_flags());
            let mut rtc = Rtc::builder()
                .set_crypto_provider(provider)
                .clear_codecs()
                .enable_opus(true, false)
                .build(Instant::now());
            rtc.add_local_candidate(Candidate::host(local_addr, Protocol::Udp).unwrap());
            let offer = SdpOffer::from_sdp_string(offer_sdp).unwrap();
            let answer = rtc.sdp_api().accept_offer(offer).unwrap();
            let encoder = build_encoder().unwrap();
            let decoder = OpusDecoder::new(SAMPLE_RATE, 1).unwrap();
            (
                Self {
                    socket,
                    local_addr,
                    rtc,
                    mid: None,
                    channel: None,
                    connected: false,
                    send_pt: None,
                    rtp_ts: 0,
                    encoder,
                    decoder,
                },
                answer.to_sdp_string(),
            )
        }

        async fn drain(&mut self, started_sent: &mut bool, heard_peak: &mpsc::Sender<i16>) -> Instant {
            loop {
                match self.rtc.poll_output().unwrap() {
                    RtcOutput::Timeout(at) => return at,
                    RtcOutput::Transmit(tx) => drop(self.socket.send_to(&tx.contents, tx.destination).await),
                    RtcOutput::Event(event) => self.on_event(event, started_sent, heard_peak),
                }
            }
        }

        fn open_channel(&mut self, id: ChannelId, started_sent: &mut bool) {
            self.channel = Some(id);
            if *started_sent {
                return;
            }
            *started_sent = true;
            if let Some(mut ch) = self.rtc.channel(id) {
                drop(ch.write(false, br#"{"type":"session.started"}"#));
            }
        }

        fn on_event(&mut self, event: Event, started_sent: &mut bool, heard_peak: &mpsc::Sender<i16>) {
            #[expect(clippy::wildcard_enum_match_arm, reason = "str0m::Event is non_exhaustive")]
            match event {
                Event::Connected => self.connected = true,
                Event::MediaAdded(added) => self.mid = Some(added.mid),
                Event::ChannelOpen(id, _) => self.open_channel(id, started_sent),
                Event::MediaData(media) => self.decode_peak(&media.data, heard_peak),
                _ => {}
            }
        }

        fn decode_peak(&mut self, data: &[u8], heard_peak: &mpsc::Sender<i16>) {
            let mut out = [0.0f32; MAX_DECODE_SAMPLES];
            let Ok(n) = self.decoder.decode(data, MAX_DECODE_SAMPLES, &mut out) else {
                return;
            };
            let Some(slice) = out.get(..n) else {
                return;
            };
            let peak = slice.iter().map(|s| to_i16(*s).saturating_abs()).max().unwrap_or(0);
            if peak > SILENCE_PEAK {
                let _ = heard_peak.try_send(peak);
            }
        }

        fn write_tone(&mut self, samples: &[f32]) {
            let mut encoded = [0u8; 1_500];
            let Ok(len) = self.encoder.encode(samples, FRAME_SAMPLES, &mut encoded) else {
                return;
            };
            let Some(payload) = encoded.get(..len) else {
                return;
            };
            let Some(mid) = self.mid else {
                return;
            };
            let Some(writer) = self.rtc.writer(mid) else {
                return;
            };
            let pt = self
                .send_pt
                .or_else(|| writer.payload_params().next().map(str0m::format::PayloadParams::pt));
            let Some(pt) = pt else {
                return;
            };
            self.send_pt = Some(pt);
            let time = MediaTime::new(self.rtp_ts, Frequency::FORTY_EIGHT_KHZ);
            self.rtp_ts += RTP_FRAME_STEP;
            drop(writer.write(pt, Instant::now(), time, payload));
        }

        async fn run(
            mut self,
            mut send_events: mpsc::Receiver<String>,
            mut send_tones: mpsc::Receiver<Vec<f32>>,
            heard_peak: mpsc::Sender<i16>,
        ) {
            let mut buf = vec![0u8; MAX_UDP];
            let mut started_sent = false;
            while self.rtc.is_alive() {
                let timeout = self.drain(&mut started_sent, &heard_peak).await;
                let wait = timeout.saturating_duration_since(Instant::now());
                tokio::select! {
                    biased;
                    Some(msg) = send_events.recv(), if self.channel.is_some() => {
                        if let Some(id) = self.channel
                            && let Some(mut ch) = self.rtc.channel(id)
                        {
                            drop(ch.write(false, msg.as_bytes()));
                        }
                    }
                    Some(samples) = send_tones.recv(), if self.connected && self.mid.is_some() => {
                        self.write_tone(&samples);
                    }
                    Ok((len, source)) = self.socket.recv_from(&mut buf) => {
                        if let Some(slice) = buf.get(..len)
                            && let Ok(contents) = DatagramRecv::try_from(slice)
                        {
                            let packet = Receive {
                                proto: Protocol::Udp,
                                source,
                                destination: self.local_addr,
                                contents,
                            };
                            drop(self.rtc.handle_input(RtcInput::Receive(Instant::now(), packet)));
                        }
                    }
                    () = tokio::time::sleep(wait) => {
                        drop(self.rtc.handle_input(RtcInput::Timeout(Instant::now())));
                    }
                }
            }
        }
    }

    fn sine_pcm(frames: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(frames * FRAME_SAMPLES * 2);
        for index in 0..(frames * FRAME_SAMPLES) {
            let phase = (f32::from(u16::try_from(index % 48).unwrap_or(0)) / 48.0) * std::f32::consts::TAU;
            let sample = to_i16(phase.sin() * 0.5);
            out.extend_from_slice(&sample.to_le_bytes());
        }
        out
    }

    fn sine_frame() -> Vec<f32> {
        (0..FRAME_SAMPLES)
            .map(|index| {
                let phase = (f32::from(u16::try_from(index % 48).unwrap_or(0)) / 48.0) * std::f32::consts::TAU;
                phase.sin() * 0.5
            })
            .collect()
    }

    async fn next_output(session: &mut WebRtcSession) -> Option<Output> {
        tokio::time::timeout(Duration::from_secs(3), session.heard())
            .await
            .unwrap()
    }

    async fn wait_final_answer(session: &mut WebRtcSession) -> String {
        for _ in 0..8 {
            if let Some(Output::Answer {
                answer: 1,
                text,
                last: true,
            }) = next_output(session).await
            {
                return text;
            }
        }
        String::new()
    }

    #[tokio::test]
    async fn loopback_webrtc_roundtrips_audio_transcripts_and_interrupt() {
        let pending = PendingWebRtc::prepare_at(Some(IpAddr::V4(Ipv4Addr::LOCALHOST)))
            .await
            .unwrap();
        let (remote, answer_sdp) = RemotePeer::accept(pending.offer()).await;
        let (event_tx, event_rx) = mpsc::channel(16);
        let (tone_tx, tone_rx) = mpsc::channel(32);
        let (peak_tx, mut peak_rx) = mpsc::channel(16);
        let remote_task = tokio::spawn(remote.run(event_rx, tone_rx, peak_tx));
        let mut session = pending
            .connect(&answer_sdp, vec!["bookmark".to_owned()], Duration::from_secs(5))
            .await
            .unwrap();

        session.audio(sine_pcm(4)).await;
        let peak = tokio::time::timeout(Duration::from_secs(3), peak_rx.recv())
            .await
            .unwrap()
            .unwrap();
        assert!(peak > SILENCE_PEAK, "expected voiced mic audio, got peak {peak}");

        event_tx
            .send(json!({"type": "input_transcript.added", "item": {"text": "Who"}}).to_string())
            .await
            .unwrap();
        assert_eq!(
            next_output(&mut session).await,
            Some(Output::Heard {
                turn: 1,
                text: "Who".to_owned(),
                last: false,
            })
        );

        event_tx
            .send(json!({"type": "turn.done", "turn": {"role": "user", "transcript": "Who keeps it?"}}).to_string())
            .await
            .unwrap();
        assert_eq!(
            next_output(&mut session).await,
            Some(Output::Heard {
                turn: 1,
                text: "Who keeps it?".to_owned(),
                last: true,
            })
        );

        for _ in 0..3 {
            tone_tx.send(sine_frame()).await.unwrap();
        }
        let audio = next_output(&mut session).await;
        assert!(
            matches!(audio, Some(Output::Audio { answer: 1, ref pcm }) if !pcm.is_empty()),
            "expected decoded assistant audio, got {audio:?}"
        );

        event_tx
            .send(json!({"type": "output_transcript.added", "item": {"text": "Jory."}}).to_string())
            .await
            .unwrap();
        event_tx
            .send(json!({"type": "turn.done", "turn": {"role": "assistant", "transcript": "Jory."}}).to_string())
            .await
            .unwrap();
        assert_eq!(wait_final_answer(&mut session).await, "Jory.");

        session.close().await;
        remote_task.abort();
    }
}
