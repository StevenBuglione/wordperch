use wordperch_creations_api::format::{Creation, Deed, Does, How, Look, Point, Rule, Source, Test, Then, When, Work};

pub(super) type Placed<'a> = (&'a Test, String);

pub(super) fn is_event(look: &Look) -> bool {
    let of_event = |test: &Test| test.field == "book" && matches!(test.value, Point::Event(_));
    look.tests.iter().any(of_event)
}

pub(super) fn placed<'a>(tests: &'a [Test], at: &str) -> Vec<Placed<'a>> {
    let place = |(index, test)| (test, format!("{at}.where.{index}"));
    tests.iter().enumerate().map(place).collect()
}

pub(super) fn start_of<'a>(rule: &'a Rule, name: &str, at: &str) -> Option<(&'a Look, Vec<Placed<'a>>)> {
    let mut name = name;
    let mut tests = Vec::new();
    for work in rule.work.iter().rev() {
        if work.name != name {
            continue;
        }
        match &work.does {
            Does::Keep { of, tests: own } => {
                tests.extend(placed(own, &format!("{at}.work.{}.keep", work.name)));
                name = of;
            }
            Does::Matching { of, .. } | Does::First { of, .. } | Does::Pick { of, .. } => name = of,
            Does::Group { .. } | Does::Count(_) | Does::Compare { .. } | Does::Step { .. } | Does::Ask(_) => {}
        }
    }
    let look = rule.look.iter().find(|look| look.name == name)?;
    let mut all = placed(&look.tests, &format!("{at}.look.{name}"));
    all.extend(tests);
    Some((look, all))
}

fn feeds(rule: &Rule, of: &str, look: &Look) -> bool {
    start_of(rule, of, "").is_some_and(|(start, _)| start.name == look.name)
}

pub(super) fn told_later(rule: &Rule, look: &Look) -> bool {
    let by_work = rule.work.iter().any(|work| match &work.does {
        Does::Matching { of, list, wanted, .. } => *list == look.name || *wanted && *of == look.name && is_event(look),
        Does::Pick { of, .. } | Does::First { of, .. } => feeds(rule, of, look),
        Does::Ask(ask) => look.from == Source::Passages && feeds(rule, &ask.about, look),
        Does::Keep { .. } | Does::Group { .. } | Does::Count(_) | Does::Compare { .. } | Does::Step { .. } => false,
    });
    by_work
        || rule.then.iter().any(|then| match &then.does {
            Deed::Join { books, .. } => *books == look.name,
            Deed::Put { .. }
            | Deed::Set { .. }
            | Deed::Message { .. }
            | Deed::Shelve { .. }
            | Deed::Write { .. }
            | Deed::Send { .. } => false,
        })
}

pub(super) fn in_order(rule: &Rule) -> impl Iterator<Item = &Work> {
    let picks = |work: &&Work| matches!(work.does, Does::Pick { .. } | Does::First { .. });
    let (first, rest): (Vec<&Work>, Vec<&Work>) = rule.work.iter().partition(picks);
    first.into_iter().chain(rest)
}

pub(super) fn remembers(rule: &Rule, look: &str) -> bool {
    let list = rule.look.iter().find(|one| one.name == look).map(|one| &one.from);
    rule.then.iter().any(|then| match (&then.does, list) {
        (Deed::Put { list, .. }, Some(Source::List(from))) => list == from,
        _ => false,
    })
}

pub(super) fn never_twice(rule: &Rule) -> bool {
    rule.work
        .iter()
        .any(|work| matches!(&work.does, Does::Matching { list, wanted: false, .. } if remembers(rule, list)))
}

pub(super) fn is_answer(rule: &Rule, then: &Then) -> bool {
    let mut asked = rule.work.iter().filter(|work| matches!(work.does, Does::Ask(_)));
    asked.any(|work| then.each.as_ref() == Some(&work.name))
}

pub(super) fn only_remembers(rule: &Rule, then: &Then) -> bool {
    let Deed::Put { list, .. } = &then.does else {
        return false;
    };
    let of_list = |name: &str| {
        let mut looks = rule.look.iter();
        looks.any(|look| look.name == name && look.from == Source::List(list.clone()))
    };
    rule.work
        .iter()
        .any(|work| matches!(&work.does, Does::Matching { list, wanted: false, .. } if of_list(list)))
}

pub(super) fn told_and_shown(creation: &Creation, rule: &Rule, then: &Then) -> bool {
    let Deed::Put { list, .. } = &then.does else {
        return false;
    };
    let told = |other: &Then| matches!(other.does, Deed::Message { .. }) && other.each == then.each;
    let mut looks = creation.shows.iter().flat_map(|show| &show.look);
    rule.then.iter().any(told) && looks.any(|look| look.from == Source::List(list.clone()))
}

pub(super) fn only_from(rule: &Rule) -> Option<&str> {
    let works = &rule.work;
    let guard = rule.then.first()?.only_if.as_ref()?;
    if rule.then.iter().any(|then| then.only_if.as_ref() != Some(guard)) {
        return None;
    }
    let named = |name: &str| works.iter().find(|work| work.name == name).map(|work| &work.does);
    let Does::Compare {
        left: Point::Value(count),
        how: How::AtLeast,
        right: Point::Number(1),
    } = named(guard)?
    else {
        return None;
    };
    let Does::Count(kept) = named(count)? else {
        return None;
    };
    let Does::Keep { of, tests } = named(kept)? else {
        return None;
    };
    let is_it = |test: &Test| test.field == "book" && test.how == How::Is && matches!(test.value, Point::Event(_));
    let look = rule.look.iter().find(|look| look.name == *of)?;
    (tests.len() == 1 && tests.iter().all(is_it)).then_some(look.shelf.as_deref()?)
}

pub(super) fn comes_back<'a>(creation: &'a Creation, list: &str, row: &'a [(String, Point)]) -> Option<&'a Point> {
    let waits = |field: &str| {
        let mut looks = creation.rules.iter().flat_map(|rule| &rule.look);
        looks.any(|look| {
            look.from == Source::List(list.to_owned())
                && look
                    .tests
                    .iter()
                    .any(|test| test.field == field && test.how == How::AtMost && test.value == Point::Today)
        })
    };
    row.iter().find_map(|(field, value)| {
        if let Point::DaysFromToday(days) = value
            && waits(field)
        {
            return Some(days.as_ref());
        }
        None
    })
}

pub(super) fn typed_for<'a>(creation: &'a Creation, list: &str) -> Option<&'a str> {
    let mut whens = creation.rules.iter().flat_map(|rule| &rule.when);
    whens.find_map(|when| match when {
        When::Press { on, typed, .. } if on.as_deref() == Some(list) => typed.first().map(|(_, label)| label.as_str()),
        When::Press { .. } | When::Time { .. } | When::Event { .. } => None,
    })
}

pub(super) fn picked_by_time(creation: &Creation, list: &str, field: &str) -> bool {
    let timed = |rule: &&Rule| rule.when.iter().any(|when| matches!(when, When::Time { .. }));
    let sets = |then: &Then| match &then.does {
        Deed::Set { list: own, row } => {
            own == list
                && then.each.is_some()
                && row
                    .iter()
                    .any(|(name, value)| name == field && *value == Point::YesNo(true))
        }
        Deed::Put { .. }
        | Deed::Message { .. }
        | Deed::Join { .. }
        | Deed::Shelve { .. }
        | Deed::Write { .. }
        | Deed::Send { .. } => false,
    };
    creation
        .rules
        .iter()
        .filter(timed)
        .flat_map(|rule| &rule.then)
        .any(sets)
}
