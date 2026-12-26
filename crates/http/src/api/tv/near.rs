use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

const BETWEEN: Duration = Duration::from_secs(3);

struct Phone {
    held: usize,
    left: Instant,
}

#[derive(Default)]
pub(super) struct Phones(Mutex<HashMap<String, Phone>>);

pub(super) struct Here<'a> {
    phones: &'a Phones,
    reader: String,
}

impl Phones {
    pub(super) fn here(&self, reader: &str) -> Here<'_> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.entry(reader.to_owned())
            .or_insert_with(|| Phone {
                held: 0,
                left: Instant::now(),
            })
            .held += 1;
        Here {
            phones: self,
            reader: reader.to_owned(),
        }
    }

    pub(super) fn near(&self, reader: &str) -> bool {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|_, phone| phone.held > 0 || phone.left.elapsed() < BETWEEN);
        all.contains_key(reader)
    }
}

impl Drop for Here<'_> {
    fn drop(&mut self) {
        let mut all = self.phones.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(phone) = all.get_mut(&self.reader) {
            phone.held = phone.held.saturating_sub(1);
            phone.left = Instant::now();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phone_is_near_while_it_waits_and_for_a_moment_between_two_waits() {
        let phones = Phones::default();
        assert!(!phones.near("ann"));
        let first = phones.here("ann");
        let second = phones.here("ann");
        drop(first);
        assert!(phones.near("ann"));
        assert!(!phones.near("bob"));
        drop(second);
        assert!(phones.near("ann"));
        phones.0.lock().unwrap().get_mut("ann").unwrap().left -= BETWEEN;
        assert!(!phones.near("ann"));
        assert!(phones.0.lock().unwrap().is_empty());
    }
}
