use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rusty_opus::{OpusDecoder, OpusEncoder};
use serde_json::json;
use str0m::change::SdpOffer;
use str0m::channel::ChannelId;
use str0m::media::{Frequency, MediaTime, Mid, Pt};
use str0m::net::{DatagramRecv, Protocol, Receive};
use str0m::{Candidate, Event, Input as RtcInput, Output as RtcOutput, Rtc};
use tokio::net::UdpSocket;
use tokio::sync::mpsc;
use wordperch_harness_api::Output;

use super::state::to_i16;
use super::{
    FRAME_SAMPLES, MAX_DECODE_SAMPLES, MAX_UDP, PendingWebRtc, RTP_FRAME_STEP, SAMPLE_RATE, SILENCE_PEAK,
    WebRtcSession, build_encoder,
};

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

async fn heard(session: &mut WebRtcSession, whole: bool) -> Vec<Output> {
    let mut before = Vec::new();
    loop {
        match next_output(session).await {
            Some(Output::Heard { last, .. }) if last == whole => return before,
            Some(output) => before.push(output),
            None => return before,
        }
    }
}

async fn sounding(session: &mut WebRtcSession) -> u32 {
    for _ in 0..16 {
        if let Some(Output::Audio { answer, .. }) = next_output(session).await {
            return answer;
        }
    }
    0
}

#[tokio::test]
async fn talking_over_an_answer_drops_the_rest_of_it_and_the_next_one_is_heard() {
    let pending = PendingWebRtc::prepare_at(Some(IpAddr::V4(Ipv4Addr::LOCALHOST)))
        .await
        .unwrap();
    let (remote, answer_sdp) = RemotePeer::accept(pending.offer()).await;
    let (event_tx, event_rx) = mpsc::channel(16);
    let (tone_tx, tone_rx) = mpsc::channel(32);
    let (peak_tx, _peaks) = mpsc::channel(16);
    let remote_task = tokio::spawn(remote.run(event_rx, tone_rx, peak_tx));
    let mut session = pending
        .connect(&answer_sdp, Vec::new(), Duration::from_secs(5))
        .await
        .unwrap();
    let say = async |event: serde_json::Value| event_tx.send(event.to_string()).await.unwrap();
    let tones = async |count: usize| {
        for _ in 0..count {
            tone_tx.send(sine_frame()).await.unwrap();
        }
    };

    say(json!({"type": "turn.done", "turn": {"role": "user", "transcript": "Tell me."}})).await;
    heard(&mut session, true).await;
    tones(4).await;
    assert_eq!(sounding(&mut session).await, 1);

    say(json!({"type": "input_transcript.added", "item": {"text": "Wait"}})).await;
    heard(&mut session, false).await;
    tones(6).await;
    say(json!({"type": "turn.done", "turn": {"role": "assistant", "transcript": "Old."}})).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    say(json!({"type": "turn.done", "turn": {"role": "user", "transcript": "Wait, who?"}})).await;
    assert_eq!(heard(&mut session, true).await, [], "nothing of the old answer");
    tones(4).await;
    assert_eq!(sounding(&mut session).await, 2);

    session.close().await;
    remote_task.abort();
}
