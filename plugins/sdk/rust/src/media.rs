#[cfg(target_arch = "wasm32")]
use crate::music::music::bindings::wordperch::plugin::media as host;
use crate::service::{Answer, Incoming, ServiceError};
#[cfg(not(target_arch = "wasm32"))]
use crate::test_host::media as host;

const PAST_THE_END: u16 = 416;

#[derive(Debug)]
pub struct Media {
    length: Option<u64>,
    before: u64,
    ended: bool,
    incoming: Incoming,
}

fn part(path: &str, offset: u64) -> Result<Media, ServiceError> {
    let opened = host::open(path, offset)?;
    Ok(Media {
        length: opened.length,
        before: offset.saturating_sub(opened.start),
        ended: false,
        incoming: Incoming(opened.incoming),
    })
}

pub fn open(path: &str, offset: u64) -> Result<Media, ServiceError> {
    let media = part(path, offset)?;
    if offset == 0 || media.answer().status != PAST_THE_END {
        return Ok(media);
    }
    drop(media);
    let mut whole = part(path, 0)?;
    whole.ended = true;
    Ok(whole)
}

impl Media {
    pub fn answer(&self) -> Answer {
        self.incoming.answer()
    }

    pub const fn length(&self) -> Option<u64> {
        self.length
    }

    pub fn read(&mut self) -> Result<Option<Vec<u8>>, ServiceError> {
        while !self.ended {
            let Some(mut part) = self.incoming.read()? else {
                self.ended = true;
                break;
            };
            let skipped = usize::try_from(self.before).unwrap_or(usize::MAX).min(part.len());
            self.before -= u64::try_from(skipped).unwrap_or(u64::MAX);
            if skipped < part.len() {
                return Ok(Some(part.split_off(skipped)));
            }
        }
        Ok(None)
    }
}
