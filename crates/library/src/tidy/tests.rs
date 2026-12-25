use super::authors::suggest;
use super::*;

fn place(id: &str) -> Place {
    Place {
        connection: "north".to_owned(),
        id: id.to_owned(),
    }
}

fn sides(names: &[(&str, usize)]) -> Vec<Side> {
    names
        .iter()
        .map(|(name, books)| Side {
            place: place(name),
            name: (*name).to_owned(),
            books: *books,
            covers: Vec::new(),
            titles: Vec::new(),
        })
        .collect()
}

fn recorded(name: &str, record: &str) -> Recorded {
    Recorded {
        place: place(name),
        source: "openlibrary".to_owned(),
        record: record.to_owned(),
    }
}

fn found(names: &[(&str, usize)], recorded: &[Recorded]) -> Vec<(Certainty, String, Vec<Reason>)> {
    suggest(&sides(names), recorded, &Apart::default())
        .into_iter()
        .map(|one| (one.certainty, one.sides[one.stays].name.clone(), one.why))
        .collect()
}

#[test]
fn a_name_that_is_only_written_differently_is_sure_and_the_best_spelling_stays() {
    assert_eq!(
        found(&[("GARCIA, LUCIA", 9), ("Lucia Garcia", 4), ("Lucía García", 1)], &[]),
        [(Certainty::Spelling, "Lucía García".to_owned(), vec![Reason::Spelling])]
    );
}

#[test]
fn an_initial_that_fits_two_people_is_not_suggested() {
    assert_eq!(found(&[("J. Fenn", 1), ("Jory Fenn", 2), ("Jane Fenn", 2)], &[]), []);
    assert_eq!(found(&[("J. Fenn", 1), ("Jory Fenn", 2)], &[]).len(), 1);
    assert_eq!(found(&[("Jane Fenn", 1), ("Jory Fenn", 2)], &[]), []);
}

#[test]
fn a_source_that_knows_both_joins_them_and_one_that_knows_two_keeps_them_apart() {
    let pen = [("Mary Ann Evans", 1), ("George Eliot", 5)];
    let same = [recorded("Mary Ann Evans", "OL1"), recorded("George Eliot", "OL1")];
    assert_eq!(
        found(&pen, &same),
        [(
            Certainty::Likely,
            "George Eliot".to_owned(),
            vec![Reason::Source("openlibrary".to_owned())]
        )]
    );
    let two = [recorded("J. Fenn", "OL2"), recorded("Jory Fenn", "OL3")];
    assert_eq!(found(&[("J. Fenn", 1), ("Jory Fenn", 2)], &two), []);
}

#[test]
fn everything_that_differs_only_in_spelling_can_be_joined_at_once() {
    let names = [
        ("Mara Quill", 3),
        ("QUILL, MARA", 1),
        ("Mara QUILL", 1),
        ("M. Quill", 1),
        ("Jory Fenn", 2),
        ("Fenn, Jory", 1),
    ];
    let suggestions = suggest(&sides(&names), &[], &Apart::default());
    let spelled = suggestions.iter().filter(|one| one.certainty == Certainty::Spelling);
    let sides: Vec<&Place> = spelled.flat_map(|one| &one.sides).map(|side| &side.place).collect();
    let distinct: HashSet<&Place> = sides.iter().copied().collect();
    assert_eq!((sides.len(), distinct.len()), (5, 5));
}
