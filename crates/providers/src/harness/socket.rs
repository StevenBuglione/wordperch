use tokio::sync::mpsc;
use wordperch_voice_api::Line;

use super::{Heard, MOST_LINE};

pub(super) async fn carry(mut line: Box<dyn Line>, mut outgoing: mpsc::Receiver<String>, heard: mpsc::Sender<Heard>) {
    loop {
        let (room, told) = tokio::select! {
            biased;
            message = outgoing.recv() => {
                let Some(message) = message else { return };
                match line.send(message).await {
                    Ok(()) => continue,
                    Err(failure) => return drop(heard.send(Heard::Lost(failure)).await),
                }
            }
            told = next(line.as_mut(), &heard) => match told {
                Some(told) => told,
                None => return,
            },
        };
        let last = !matches!(told, Heard::Line(_));
        room.send(told);
        if last {
            return;
        }
    }
}

async fn next<'a>(line: &mut dyn Line, heard: &'a mpsc::Sender<Heard>) -> Option<(mpsc::Permit<'a, Heard>, Heard)> {
    let room = heard.reserve().await.ok()?;
    let told = match line.receive().await {
        Ok(Some(text)) if text.len() > MOST_LINE => Heard::TooMuch,
        Ok(Some(text)) => Heard::Line(text),
        Ok(None) => return None,
        Err(failure) => Heard::Lost(failure),
    };
    Some((room, told))
}
