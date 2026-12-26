use wordperch_accounts::admin_trust::{Appointment, SignedInPhone, appoint};

pub(crate) fn command(reader: Option<&str>, phone: Option<&str>) -> Result<Option<String>, String> {
    let (store, _) = crate::commands::store()?;
    let now = wordperch_store::now();
    let made = store
        .write(|tx| appoint(tx, reader, phone, now))
        .map_err(|e| e.to_string())?;
    said(made, now, &crate::commands::here).map(Some)
}

fn said(made: Appointment, now: i64, here: &impl Fn(&str) -> String) -> Result<String, String> {
    let recover = here("admin recover");
    Err(match made {
        Appointment::Opened { reader, phone } => return Ok(opened(&reader, &phone, now)),
        Appointment::ChooseReader(readers) => choose(
            "Several people read here. Run the command again with one of these names after it:",
            readers,
        ),
        Appointment::ChoosePhone { reader, phones } => choose(
            &format!(
                "{reader} is signed in on several phones. Run the command again with the reader and one of these after it:"
            ),
            listed(&phones, now),
        ),
        Appointment::UnknownPhone { reader, phones } => choose(
            &format!("{reader} isn't signed in on that phone. Choose one of these:"),
            listed(&phones, now),
        ),
        Appointment::UnknownReader(name) => format!("No active reader is called {name}."),
        Appointment::NoOwner => format!("This server has no owner yet. Use `{}`.", here("admin claim")),
        Appointment::NoReader => {
            "Nobody reads here yet. Open the WordPerch app on a phone and set up this server there.".to_owned()
        }
        Appointment::NoPhone(reader) => format!(
            "{reader} isn't signed in on a phone. Use `{recover}`, then enter the code on the app's sign-in page. It \
             opens your server, where you can make a one-time code that lets {reader} in."
        ),
        Appointment::AlreadyAdmin(reader) => format!(
            "{reader} is already the admin. Open Settings, then Your server, in the WordPerch app. If no phone can open \
             it, use `{recover}`."
        ),
        Appointment::AnotherAdmin(reader) => format!(
            "{reader} is already the admin, so nothing changed. Remove that link on Your server first, or use \
             `{recover}` to start again."
        ),
        Appointment::HasPassword(reader) => format!(
            "{reader} already has a WordPerch password, so nothing changed. Use `{recover}`, then enter the code in \
             Settings, Your server."
        ),
    })
}

fn opened(reader: &str, phone: &SignedInPhone, now: i64) -> String {
    format!(
        "{reader} can now become the admin on {}.\n\nOn that phone, within one hour:\n  1. Open WordPerch, then \
         Settings.\n  2. Tap \"Finish your WordPerch account\" at the top.\n  3. Choose a password and save the recovery \
         code.\n\nIt works once, and only in that phone's sign-in. Nothing here is secret. Running this again replaces it.",
        described(phone, now)
    )
}

fn choose(ask: &str, from: Vec<String>) -> String {
    std::iter::once(ask.to_owned())
        .chain(from)
        .collect::<Vec<_>>()
        .join("\n  ")
}

fn listed(phones: &[SignedInPhone], now: i64) -> Vec<String> {
    phones
        .iter()
        .map(|phone| format!("{}  {}", phone.id, described(phone, now)))
        .collect()
}

fn described(phone: &SignedInPhone, now: i64) -> String {
    let name = phone.name.as_deref().unwrap_or("a phone without a name");
    match phone.last_active_at.map(|at| now.saturating_sub(at) / 60) {
        None => name.to_owned(),
        Some(minutes) if minutes < 2 => format!("{name} (used just now)"),
        Some(minutes) if minutes < 120 => format!("{name} (used {minutes} minutes ago)"),
        Some(minutes) if minutes < 48 * 60 => format!("{name} (used {} hours ago)", minutes / 60),
        Some(minutes) => format!("{name} (used {} days ago)", minutes / (24 * 60)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 10_000_000;

    fn here(words: &str) -> String {
        format!("./start {words}")
    }

    fn phone(ago: Option<i64>) -> SignedInPhone {
        SignedInPhone {
            id: "p1".to_owned(),
            name: Some("Ada\u{2019}s iPhone".to_owned()),
            last_active_at: ago.map(|ago| NOW - ago),
        }
    }

    #[test]
    fn the_answer_names_the_reader_the_phone_and_the_next_steps() {
        let made = Appointment::Opened {
            reader: "Ada".to_owned(),
            phone: phone(Some(300)),
        };
        let words = said(made, NOW, &here).unwrap();
        assert!(words.starts_with("Ada can now become the admin on Ada\u{2019}s iPhone (used 5 minutes ago).\n"));
        assert!(words.contains("Finish your WordPerch account"));
    }

    #[test]
    fn every_refusal_that_needs_a_code_names_the_command_for_this_server() {
        let ada = || "Ada".to_owned();
        for made in [
            Appointment::NoPhone(ada()),
            Appointment::AlreadyAdmin(ada()),
            Appointment::AnotherAdmin(ada()),
            Appointment::HasPassword(ada()),
        ] {
            let words = said(made, NOW, &here).unwrap_err();
            assert!(words.contains("`./start admin recover`"), "{words}");
        }
        assert!(
            said(Appointment::NoOwner, NOW, &here)
                .unwrap_err()
                .contains("`./start admin claim`")
        );
    }

    #[test]
    fn a_choice_lists_what_can_be_typed_next() {
        let made = Appointment::ChoosePhone {
            reader: "Ada".to_owned(),
            phones: vec![phone(Some(10)), phone(Some(3 * 86_400))],
        };
        let words = said(made, NOW, &here).unwrap_err();
        let lines: Vec<&str> = words.lines().skip(1).collect();
        assert_eq!(
            lines,
            [
                "  p1  Ada\u{2019}s iPhone (used just now)",
                "  p1  Ada\u{2019}s iPhone (used 3 days ago)"
            ]
        );
        assert_eq!(described(&phone(None), NOW), "Ada\u{2019}s iPhone");
    }
}
