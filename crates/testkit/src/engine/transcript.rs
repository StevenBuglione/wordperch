use serde_json::Value;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Transcript {
    pub frames: Vec<(u8, Vec<u8>)>,
    pub exit: i64,
    pub held: bool,
    pub reads: Vec<usize>,
    pub ends_after: Option<std::time::Duration>,
    pub stops: Option<Vec<(u8, Vec<u8>)>>,
}

impl Transcript {
    pub fn new(exit: i64) -> Self {
        Self {
            frames: Vec::new(),
            exit,
            held: false,
            reads: Vec::new(),
            ends_after: None,
            stops: None,
        }
    }

    #[must_use]
    pub fn on_stop(mut self, text: &str) -> Self {
        self.stops
            .get_or_insert_with(Vec::new)
            .push((1, text.as_bytes().to_vec()));
        self
    }

    #[must_use]
    pub const fn ends_after(mut self, after: std::time::Duration) -> Self {
        self.ends_after = Some(after);
        self
    }

    #[must_use]
    pub fn input(mut self) -> Self {
        self.reads.push(self.frames.len());
        self
    }

    #[must_use]
    pub fn held(mut self) -> Self {
        self.held = true;
        self
    }

    #[must_use]
    pub fn stdout(mut self, text: &str) -> Self {
        self.frames.push((1, text.as_bytes().to_vec()));
        self
    }

    #[must_use]
    pub fn stderr(mut self, text: &str) -> Self {
        self.frames.push((2, text.as_bytes().to_vec()));
        self
    }

    pub fn from_json(value: &Value) -> anyhow::Result<Self> {
        let exit = value["exit"]
            .as_i64()
            .ok_or_else(|| anyhow::anyhow!("a transcript needs an exit code"))?;
        let mut out = Self::new(exit);
        for frame in value["frames"].as_array().into_iter().flatten() {
            let stream = frame["stream"]
                .as_u64()
                .and_then(|s| u8::try_from(s).ok())
                .filter(|s| *s == 1 || *s == 2);
            let text = frame["text"].as_str();
            match (stream, text) {
                (Some(stream), Some(text)) => out.frames.push((stream, text.as_bytes().to_vec())),
                _ => anyhow::bail!("a frame needs a stream of 1 or 2 and a text: {frame}"),
            }
        }
        Ok(out)
    }

    pub fn multiplexed(&self) -> Vec<u8> {
        self.multiplexed_range(0, self.frames.len())
    }

    pub fn multiplexed_range(&self, from: usize, to: usize) -> Vec<u8> {
        multiplex(self.frames.get(from..to).unwrap_or_default())
    }
}

pub(super) fn multiplex(frames: &[(u8, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (stream, payload) in frames {
        out.extend_from_slice(&[*stream, 0, 0, 0]);
        let size = u32::try_from(payload.len()).unwrap_or(u32::MAX);
        out.extend_from_slice(&size.to_be_bytes());
        out.extend_from_slice(payload);
    }
    out
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reaction {
    pub frames: Vec<(u8, Vec<u8>)>,
    pub exit: Option<i64>,
    pub dies: bool,
}

impl Reaction {
    #[must_use]
    pub fn stdout(mut self, text: &str) -> Self {
        self.frames.push((1, text.as_bytes().to_vec()));
        self
    }

    #[must_use]
    pub const fn exit(mut self, code: i64) -> Self {
        self.exit = Some(code);
        self
    }

    #[must_use]
    pub const fn dies(mut self, code: i64) -> Self {
        self.dies = true;
        self.exit(code)
    }
}

pub trait Program: Send + Sync {
    fn start(&self, spec: &Value) -> Option<Transcript>;

    fn read(&self, _spec: &Value, _line: &[u8]) -> Reaction {
        Reaction::default()
    }
}
