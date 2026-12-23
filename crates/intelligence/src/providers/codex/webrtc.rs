use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use rusty_opus::{Application, OpusEncoder};
use str0m::change::{SdpAnswer, SdpPendingOffer};
use str0m::channel::ChannelId;
use str0m::media::{Direction, MediaKind, Mid};
use str0m::net::Protocol;
use str0m::{Candidate, Rtc};
use tokio::net::UdpSocket;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use wordperch_harness_api::{Failure, Output, Problem};

mod driver;
mod microphone;
mod sound;
mod state;
#[cfg(test)]
mod tests;

use driver::Driver;
use microphone::{Beat, Microphone};
use sound::Ear;
use state::{Answers, Turns};

const SAMPLE_RATE: i32 = 24_000;
const FRAME_SAMPLES: usize = 480;
const MAX_DECODE_SAMPLES: usize = 2_880;
const RTP_FRAME_STEP: u64 = 960;
const OPUS_BITRATE_BPS: i32 = 32_000;
const FIRST_CHUNK_BYTES: usize = FRAME_SAMPLES * 2 * 2;
const STREAM_CHUNK_BYTES: usize = FRAME_SAMPLES * 2 * 5;
const FLUSH_IDLE: Duration = Duration::from_millis(60);
const SILENCE_PEAK: i16 = 64;
const READY_GRACE: Duration = Duration::from_secs(2);
const CHANNEL_LABEL: &str = "oai-events";
const COMMAND_QUEUE: usize = 64;
const OUTPUT_QUEUE: usize = 1_024;
const MAX_UDP: usize = 4_096;
const MAX_TEXT: usize = 4_000;

enum Command {
    Audio(Vec<u8>),
    Ask,
    Interrupt,
    Stop,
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
    waited: Arc<AtomicU64>,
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

    pub(crate) async fn connect(mut self, answer_sdp: &str, patience: Duration) -> Result<WebRtcSession, Failure> {
        let answer = SdpAnswer::from_sdp_string(answer_sdp)
            .map_err(|_| Failure::new(Problem::Failed, "returned an invalid voice answer"))?;
        self.rtc
            .sdp_api()
            .accept_answer(self.pending, answer)
            .map_err(|_| Failure::new(Problem::Failed, "could not accept voice answer"))?;
        let encoder = Box::new(build_encoder()?);
        let ear = Ear::new()?;
        let (cmd_tx, cmd_rx) = mpsc::channel(COMMAND_QUEUE);
        let (out_tx, out_rx) = mpsc::channel(OUTPUT_QUEUE);
        let (ready_tx, ready_rx) = oneshot::channel();
        let waited = Arc::new(AtomicU64::new(0));
        let driver = Driver {
            rtc: self.rtc,
            socket: self.socket,
            local_addr: self.local_addr,
            mid: self.mid,
            expected_channel: self.channel,
            encoder,
            ear,
            cmd: cmd_rx,
            out: out_tx,
            ready: Some(ready_tx),
            channel_opened_at: None,
            connected: false,
            send_pt: None,
            rtp_ts: 0,
            beat: Beat::default(),
            microphone: Microphone::default(),
            waited: Arc::clone(&waited),
            behind: false,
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
                waited,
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
    pub(crate) fn waited(&self) -> Duration {
        Duration::from_millis(self.waited.load(Ordering::Relaxed))
    }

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
