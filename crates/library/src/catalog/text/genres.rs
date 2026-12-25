use std::collections::HashSet;
use std::sync::LazyLock;

use wordperch_core::names::fold;

use super::genre_name;

const MOST_GENRES: usize = 4;

const TRAIL: [char; 5] = ['/', '>', ';', '|', '\u{2014}'];
const NEVER_IN_A_GENRE: [char; 14] = [':', '=', '_', '#', '@', '<', '(', ')', '[', ']', '{', '}', '\\', ','];

const SAYS_NOTHING: &str = "
    adult adults age and audiobook audiobooks body book books chapter chick clean collection collections coming
    corta cortas dark de del desarrollo dying e early ebook ebooks el en fi ficcion fiction first flash for
    general grade hard high house how in la las libro libros life literatura literature los low middle modern
    moderna moderno narrativa new no non nonfiction novel novela novelas novels of on order own para person
    personal portal post relatos s sci second short slice small soft stories story study tale tales the time to
    town un una world y young
";

const SAYS_SOMETHING: &str = "
    absurdist academia academic accion action activism adolescent adolescente adolescentes adventure adventures
    aesthetics afrofuturism aging agriculture alternate alternative amish amor analysis ancient animal animales
    animals animation anthologies anthology anthropology antologia antologias antropologia apocalyptic
    aprendizaje archaeology architecture arquitectura art arte artes arthurian arts astrology astronomia
    astronomy autoayuda autobiografia autobiografias autobiographies autobiography aventura aventuras baking
    belica belico biografia biografias biographical biographies biography biologia biology biopunk bizarre
    botany brujas business campus care chemistry childhood children childrens christian christmas ciencia
    ciencias cine clasica clasico clasicos classic classical classics cli climate clinical cocina comedia comedy
    comic comics computer computers contemporanea contemporaneo contemporary cookbook cookbooks cookery cooking
    cosmic costumbrista cosy cozy crafts creative creatures crime crimen criminal critica criticism cronica
    cronicas cuento cuentos cultivation cultura cultural culture cyberpunk death deporte deportes derecho design
    detective detectives detectivesca diaries diarios dictionaries dieselpunk dinero disaster distopia distopica
    diy dragons drama dungeon dystopia dystopian ecology economia economics educacion education educational
    empresa engineering ensayo ensayos environment environmental epic epica epico epistolar epistolary erotic
    erotica erotismo esoterismo espacial espionage espionaje espiritualidad essay essays ethics experimental
    fable fables fabula fabulas faery fairy faith familia familiar family fanfiction fantasia fantasmas
    fantastic fantastica fantastico fantasy fashion feminism feminismo feminist film filosofia finance finances
    firefighters fisica fitness folclore folk folklore food foreign friendship frontier futuristic gamelit games
    gardening gaslamp gay ghost ghosts gothic gotica gotico government grafica graficas graphic grimdark guerra
    hadas hardboiled health heist heroic historia historica historical historico history hobbies hogar holiday
    holidays home hopepunk horror humor humoristica humorous humour illustrated ilustrado ilustrados imperial
    infantil infantiles informatica inspirational interactive intriga intrigue investigation jardineria
    journalism journals juvenil juvenile juveniles kids killer killers kitchen language languages law legal
    lesbian leyendas lgbt lgbtq linguistics lirica literary litrpg logic love lovecraftian lyrical mafia magia
    magic magical magick magico management manga manhua manhwa manners maritime marketing marriage martial
    matematicas math mathematics media medical medicina medicine medieval memoir memoirs memorias mental
    metaphysics microhistory military mind mindfulness misterio misterios mitologia mitos moda monster monsters
    monstruos mundial murder music musica mysteries mystery mysticism myth mythic mythology myths narrative
    natural naturaleza nature nautical naval navidad negocios negra negro noir noire nostalgia novella novellas
    nursing nutrition occult ocean oeste opera organized paranormal parenting performing pets philosophical
    philosophy photography physics picaresca picaresque picture pirates planetary plants play plays poem poems
    poesia poesias poetry police policiaca policiaco policial politica political politics postapocalyptic
    postmodern postmodernism prehistoric prehistory procedural programming progression psicologia psicologica
    psicologico psychological psychology pulp punk queer realism realismo realista realistic reference regency
    relationships religion religious retelling retellings revenge rhymes robots rom romance romances romantasy
    romantic romantica romanticism romantico royalty rpg rural saga sagas salud satira satire satirical school
    science scientific screenplays seafaring security self serial series sewing shifters shojo shonen shoujo
    shounen slipstream sobrenatural social sociales society sociologia sociology software solarpunk sorcery
    space speculative spiritual spirituality splatterpunk sport sports spy steampunk suburban superacion
    superhero superheroes supernatural surreal survival suspense suspenso sustainability sword teaching teatro
    technology technothriller tecnologia teen teens television terror theater theatre theology thriller
    thrillers traditional tragedia tragedy travel true urban urbana urbano utopia utopian vampire vampires
    vampiros viaje viajes vida video virtual visual war warfare weird wellness werewolves western westerns wicca
    wildlife witches women womens writing wuxia xianxia ya yaoi youth yuri zombie zombies zombis
";

struct Words {
    known: HashSet<&'static str>,
    weak: HashSet<&'static str>,
}

static WORDS: LazyLock<Words> = LazyLock::new(|| {
    let weak: HashSet<&str> = SAYS_NOTHING.split_whitespace().collect();
    Words {
        known: SAYS_SOMETHING.split_whitespace().chain(weak.iter().copied()).collect(),
        weak,
    }
});

const WHOLE: [(&str, &str); 13] = [
    ("sci fi", "science fiction"),
    ("scifi", "science fiction"),
    ("science fiction", "science fiction"),
    ("sciencefiction", "science fiction"),
    ("ciencia ficcion", "ciencia ficcion"),
    ("short stories", "short stories"),
    ("young adult", "young adult"),
    ("new adult", "new adult"),
    ("middle grade", "middle grade"),
    ("coming of age", "coming of age"),
    ("slice of life", "slice of life"),
    ("small town", "small town"),
    ("flash fiction", "flash fiction"),
];

fn known(part: &str) -> Option<String> {
    if part
        .chars()
        .any(|c| c.is_ascii_digit() || NEVER_IN_A_GENRE.contains(&c))
    {
        return None;
    }
    let key = fold(part);
    if let Some((_, whole)) = WHOLE.iter().find(|(written, _)| *written == key) {
        return Some((*whole).to_owned());
    }
    let mut words = key.split(' ').peekable();
    words.peek()?;
    let every = words.clone().all(|word| WORDS.known.contains(word));
    let any = words.any(|word| !WORDS.weak.contains(word));
    (every && any).then_some(key)
}

fn written(part: &str) -> Option<String> {
    if part.chars().any(char::is_lowercase) {
        genre_name(part)
    } else {
        genre_name(&part.to_lowercase())
    }
}

fn genre(raw: &str) -> Option<(String, String)> {
    raw.split("--")
        .flat_map(|part| part.split(TRAIL))
        .filter_map(|part| {
            let part = part.trim().trim_end_matches(['.', ',']).trim_end();
            Some((known(part)?, written(part)?))
        })
        .last()
}

pub fn genres(raw: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    raw.iter()
        .filter_map(|raw| genre(raw))
        .filter(|(key, _)| seen.insert(key.clone()))
        .map(|(_, name)| name)
        .take(MOST_GENRES)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(raw: &[&str]) -> Vec<String> {
        genres(&raw.iter().map(|one| (*one).to_owned()).collect::<Vec<_>>())
    }

    #[test]
    fn codes_and_marks_are_not_genres() {
        for raw in [
            "Fic028000",
            "FIC009020",
            "PS3557.A35",
            "813.54",
            "#shelf",
            "series:Dune",
            "calibre_fantasy",
            "",
            " ",
            "--",
        ] {
            assert_eq!(shown(&[raw]), Vec::<String>::new(), "{raw}");
        }
        assert_eq!(shown(&["Fic028000", "fantasy"]), ["Fantasy"]);
    }

    #[test]
    fn names_and_places_are_not_genres() {
        for raw in [
            "Arrakis",
            "Paul Atreides",
            "Mara Quill",
            "New York",
            "England, Fiction",
            "Dune (Imaginary place) -- Fiction",
            "London (England) -- History -- Fiction.",
            "History of England",
        ] {
            let shown = shown(&[raw]);
            assert!(shown.is_empty() || shown == ["History"], "{raw}: {shown:?}");
        }
    }

    #[test]
    fn words_that_say_nothing_are_left_out() {
        assert_eq!(
            shown(&[
                "Fiction",
                "Nonfiction",
                "Non-Fiction",
                "General",
                "Novels",
                "House",
                "Young",
                "Literature & Fiction"
            ]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn real_genres_made_of_plain_words_stay() {
        for name in [
            "Science",
            "Literary fiction",
            "Young adult",
            "Coming of age",
            "Slice of life",
            "Short stories",
            "Dark fantasy",
            "World history",
            "True crime",
            "Women's fiction",
        ] {
            assert_eq!(shown(&[name]), [name]);
        }
    }

    #[test]
    fn a_trail_gives_its_most_exact_genre() {
        assert_eq!(shown(&["Fiction / Science Fiction / General"]), ["Science Fiction"]);
        assert_eq!(shown(&["Fiction > Fantasy > Epic Fantasy"]), ["Epic Fantasy"]);
        assert_eq!(
            shown(&["Detective and mystery stories."]),
            ["Detective and mystery stories"]
        );
    }

    #[test]
    fn every_genre_comes_once_in_the_librarys_order_and_at_most_four_do() {
        assert_eq!(
            shown(&[
                "HORROR",
                "horror",
                "Sci-Fi",
                "science fiction",
                "Science-Fiction",
                "Children's"
            ]),
            ["Horror", "Sci-Fi", "Children's"]
        );
        assert_eq!(
            shown(&["Fantasy", "Horror", "Romance", "Poetry", "Drama"]),
            ["Fantasy", "Horror", "Romance", "Poetry"]
        );
    }

    #[test]
    fn spanish_genres_are_known_too() {
        assert_eq!(
            shown(&[
                "Ciencia ficción",
                "Novela negra",
                "Realismo mágico",
                "Ficción",
                "Macondo"
            ]),
            ["Ciencia ficción", "Novela negra", "Realismo mágico"]
        );
    }
}
