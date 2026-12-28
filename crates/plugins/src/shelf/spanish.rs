const SAID: &[(&str, &str)] = &[
    (
        "Ask about your books with your ChatGPT plan",
        "Pregunta sobre tus libros con tu plan de ChatGPT",
    ),
    (
        "Explanations, chats, recaps and quizzes from ChatGPT",
        "Explicaciones, chats, resúmenes y cuestionarios de ChatGPT",
    ),
    (
        "Live voice conversations about what you're reading",
        "Conversaciones de voz en directo sobre lo que lees",
    ),
    (
        "It uses your own ChatGPT plan. WordPerch charges nothing.",
        "Usa tu propio plan de ChatGPT. WordPerch no cobra nada.",
    ),
    (
        "Only the person who installs it can use it for now, until OpenAI says how other people's accounts may run on a shared server.",
        "Por ahora solo puede usarlo quien lo instala, hasta que OpenAI diga cómo pueden funcionar las cuentas de otras personas en un servidor compartido.",
    ),
    (
        "Your question and the passages it needs",
        "Tu pregunta y los pasajes que necesita",
    ),
    ("What you say, in live voice", "Lo que dices, en la voz en directo"),
    (
        "Ask about your books with your Claude plan",
        "Pregunta sobre tus libros con tu plan de Claude",
    ),
    (
        "Explanations, chats, recaps and quizzes from Claude",
        "Explicaciones, chats, resúmenes y cuestionarios de Claude",
    ),
    (
        "Each reader signs in with their own Claude account. WordPerch charges nothing.",
        "Cada lector inicia sesión con su propia cuenta de Claude. WordPerch no cobra nada.",
    ),
    (
        "Free and paid models with your own key",
        "Modelos gratuitos y de pago con tu propia clave",
    ),
    (
        "Explanations, chats, recaps and quizzes from many models",
        "Explicaciones, chats, resúmenes y cuestionarios de muchos modelos",
    ),
    (
        "Free models that never spend from your key",
        "Modelos gratuitos que nunca gastan de tu clave",
    ),
    (
        "Each reader adds their own OpenRouter key.",
        "Cada lector añade su propia clave de OpenRouter.",
    ),
    (
        "Free models may keep and use what you send to improve their service.",
        "Los modelos gratuitos pueden guardar y usar lo que envías para mejorar su servicio.",
    ),
    (
        "Ask and talk about your books with your Google account",
        "Pregunta y habla sobre tus libros con tu cuenta de Google",
    ),
    (
        "Explanations, chats, recaps and quizzes from Gemini",
        "Explicaciones, chats, resúmenes y cuestionarios de Gemini",
    ),
    (
        "Live voice conversations, for the server's owner",
        "Conversaciones de voz en directo, para el propietario del servidor",
    ),
    (
        "It uses your own Antigravity plan. WordPerch charges nothing.",
        "Usa tu propio plan de Antigravity. WordPerch no cobra nada.",
    ),
    (
        "Google may keep and review what you send. You choose whether it also helps improve Antigravity.",
        "Google puede guardar y revisar lo que envías. Tú eliges si también ayuda a mejorar Antigravity.",
    ),
    (
        "Google's terms let other apps run its own program. They don't mention starting live voice this way, so voice is a trial for the server's owner only.",
        "Las condiciones de Google permiten que otras apps usen su programa. No mencionan que la voz en directo se inicie así, por lo que la voz es una prueba solo para el propietario del servidor.",
    ),
    (
        "Read the books on your Stump server",
        "Lee los libros de tu servidor Stump",
    ),
    (
        "Your Stump library beside your other books",
        "Tu biblioteca de Stump junto a tus otros libros",
    ),
    (
        "It works with Stump 0.1.16 and needs a personal API key from it.",
        "Funciona con Stump 0.1.16 y necesita una clave de API personal suya.",
    ),
    (
        "Add the library under Libraries once this is installed.",
        "Añade la biblioteca en Bibliotecas cuando esté instalado.",
    ),
    (
        "The books and folders on the Stump server you connect",
        "Los libros y carpetas del servidor Stump que conectes",
    ),
    (
        "Publication years, subjects and page counts, and who wrote what",
        "Años de publicación, temas y número de páginas, y quién escribió qué",
    ),
    (
        "Suggested details for books that are missing them",
        "Datos sugeridos para los libros a los que les faltan",
    ),
    (
        "First publication year, subjects and page count on a book's page",
        "El año de la primera publicación, los temas y el número de páginas en la página de un libro",
    ),
    (
        "Finds out which author wrote a book, so that other sources can say more about them",
        "Averigua qué autor escribió un libro, para que otras fuentes puedan contar más",
    ),
    ("It is free and needs no account.", "Es gratis y no necesita cuenta."),
    (
        "The titles, ISBNs and authors of your books, which it sends to openlibrary.org",
        "Los títulos, ISBN y autores de tus libros, que envía a openlibrary.org",
    ),
    (
        "Biographies and portraits of your authors",
        "Biografías y retratos de tus autores",
    ),
    (
        "A short biography on an author's page",
        "Una biografía breve en la página de un autor",
    ),
    (
        "A portrait when its licence allows it, with the name of who made it",
        "Un retrato cuando su licencia lo permite, con el nombre de quien lo hizo",
    ),
    (
        "The years an author was born and died",
        "Los años en que nació y murió un autor",
    ),
    (
        "It needs Open Library, which finds out who your authors are.",
        "Necesita Open Library, que averigua quiénes son tus autores.",
    ),
    (
        "A large library fills in over about a day.",
        "Una biblioteca grande se completa en más o menos un día.",
    ),
    (
        "The public numbers of your books' authors, which it sends to Wikipedia, Wikidata and Wikimedia Commons",
        "Los números públicos de los autores de tus libros, que envía a Wikipedia, Wikidata y Wikimedia Commons",
    ),
    (
        "Play your own music while you read",
        "Escucha tu propia música mientras lees",
    ),
    (
        "Albums, playlists and songs from folders on your server",
        "Álbumes, listas y canciones de carpetas de tu servidor",
    ),
    (
        "Covers and song details from your files",
        "Portadas y datos de las canciones de tus archivos",
    ),
    (
        "It plays MP3, M4A, FLAC, WAV, Ogg and Opus files.",
        "Reproduce archivos MP3, M4A, FLAC, WAV, Ogg y Opus.",
    ),
    (
        "Choose the folders here or under Music once this is installed.",
        "Elige las carpetas aquí o en Música cuando esté instalado.",
    ),
    (
        "The files in the folders you choose. It can't change them, and nothing leaves your server.",
        "Los archivos de las carpetas que elijas. No puede cambiarlos, y nada sale de tu servidor.",
    ),
    (
        "Your films and series, and the trailers of the films made from your books",
        "Tus películas y series, y los tráileres de las películas basadas en tus libros",
    ),
    (
        "Trailers from folders on your server, on the TV's Home",
        "Tráileres de carpetas de tu servidor, en el Inicio del televisor",
    ),
    (
        "Films and series to watch on your phone, tablet and TV",
        "Películas y series para ver en tu teléfono, tableta y televisor",
    ),
    (
        "It finds MP4, M4V, MOV, WebM and MKV files. MP4 plays everywhere.",
        "Encuentra archivos MP4, M4V, MOV, WebM y MKV. MP4 funciona en todas partes.",
    ),
    (
        "Name a film's folder like Tide (2020) and put trailer.mp4, poster.jpg and fanart.jpg inside. An .nfo file adds what it is about.",
        "Ponle a la carpeta de una película un nombre como Tide (2020) y mete dentro trailer.mp4, poster.jpg y fanart.jpg. Un archivo .nfo añade de qué trata.",
    ),
    (
        "Subtitles beside a film are found too: name them like Tide (2020).en.srt, or put them in a folder called Subs.",
        "También encuentra los subtítulos junto a una película: ponles un nombre como Tide (2020).es.srt, o mételos en una carpeta llamada Subs.",
    ),
    (
        "The names of the files in the folders you choose, and what .nfo files beside your films say. It can't change them, and nothing leaves your server.",
        "Los nombres de los archivos de las carpetas que elijas, y lo que dicen los archivos .nfo junto a tus películas. No puede cambiarlos, y nada sale de tu servidor.",
    ),
    (
        "Read the books on your Kavita server",
        "Lee los libros de tu servidor Kavita",
    ),
    (
        "Your Kavita library beside your other books",
        "Tu biblioteca de Kavita junto a tus otros libros",
    ),
    (
        "Each reader sees what their own Kavita account allows",
        "Cada lector ve lo que permite su propia cuenta de Kavita",
    ),
    (
        "It works with Kavita 0.9.1.4 and needs an administrator's API key from it.",
        "Funciona con Kavita 0.9.1.4 y necesita una clave de API de administrador suya.",
    ),
    (
        "The books, covers and reading lists on the Kavita server you connect",
        "Los libros, portadas y listas de lectura del servidor Kavita que conectes",
    ),
    (
        "Keeps encrypted copies of your backups away from home",
        "Guarda copias cifradas de tus copias de seguridad fuera de casa",
    ),
    (
        "A copy of every new backup in Amazon S3 or a compatible storage service",
        "Una copia de cada copia de seguridad nueva en Amazon S3 o en un servicio compatible",
    ),
    (
        "A way back if the server is lost",
        "Una forma de recuperarlo todo si se pierde el servidor",
    ),
    (
        "You need a bucket and a key from your storage provider, who may charge for it.",
        "Necesitas un bucket y una clave de tu proveedor de almacenamiento, que puede cobrar por ello.",
    ),
    (
        "Set it up under Backups, in Copies elsewhere.",
        "Configúralo en Copias de seguridad, en Copias en otro lugar.",
    ),
    (
        "Encrypted copies of the server's backups. Only your recovery key opens them.",
        "Copias cifradas de las copias de seguridad del servidor. Solo tu clave de recuperación las abre.",
    ),
    (
        "Talk about your books through a voice server you choose",
        "Habla sobre tus libros mediante un servidor de voz que elijas",
    ),
    (
        "You need a voice server of your own, or an account with a compatible voice service.",
        "Necesitas un servidor de voz propio, o una cuenta en un servicio de voz compatible.",
    ),
    (
        "You connect it on this page, with its address and key.",
        "Se conecta en esta página, con su dirección y su clave.",
    ),
    (
        "What you say or type, and the passage on your screen",
        "Lo que dices o escribes, y el pasaje que ves en pantalla",
    ),
];

const USED: &[(&str, &str)] = &[
    (
        "The plugin keeps search answers for 30 days on your server",
        "El complemento guarda las respuestas de búsqueda 30 días en tu servidor",
    ),
    (
        "Titles and ISBNs of your books and the names of their authors",
        "Los títulos y los ISBN de tus libros y los nombres de sus autores",
    ),
    (
        "Encrypted copies of the server's backups. Only your recovery key opens them",
        "Copias cifradas de las copias de seguridad del servidor. Solo tu clave de recuperación las abre",
    ),
    (
        "The S3 storage the owner entered",
        "El almacenamiento S3 que indicó quien es dueño del servidor",
    ),
    (
        "Until WordPerch deletes an old copy",
        "Hasta que WordPerch elimina una copia antigua",
    ),
    (
        "The public numbers of your books' authors in Wikidata and Open Library",
        "Los números públicos de los autores de tus libros en Wikidata y Open Library",
    ),
    (
        "Wikipedia, Wikidata and Wikimedia Commons",
        "Wikipedia, Wikidata y Wikimedia Commons",
    ),
    (
        "The plugin keeps nothing. Your server keeps what it found",
        "El complemento no guarda nada. Tu servidor guarda lo que encontró",
    ),
    (
        "Your conversation, the passages it needs and what WordPerch's tools look up",
        "Tu conversación, los pasajes que necesita y lo que consultan las herramientas de WordPerch",
    ),
    ("Google, through Antigravity", "Google, a través de Antigravity"),
    (
        "Google stores prompts and answers, and people at Google may review them. It states no period",
        "Google guarda las preguntas y las respuestas, y personas de Google pueden revisarlas. No indica durante cuánto tiempo",
    ),
    (
        "Your Claude plan's terms and privacy settings apply",
        "Se aplican las condiciones y los ajustes de privacidad de tu plan de Claude",
    ),
    (
        "The passages you choose, your question and, in live voice, what you say",
        "Los pasajes que eliges, tu pregunta y, en la voz en directo, lo que dices",
    ),
    (
        "Your ChatGPT data settings apply",
        "Se aplican los ajustes de datos de tu ChatGPT",
    ),
    ("Nothing", "Nada"),
    (
        "Nowhere. Your music stays on your server",
        "A ningún sitio. Tu música se queda en tu servidor",
    ),
    (
        "A list of your songs, on your server",
        "Una lista de tus canciones, en tu servidor",
    ),
    (
        "Nowhere. Your videos stay on your server",
        "A ningún sitio. Tus vídeos se quedan en tu servidor",
    ),
    (
        "A list of your videos, on your server",
        "Una lista de tus vídeos, en tu servidor",
    ),
    (
        "The passages you choose and your question",
        "Los pasajes que eliges y tu pregunta",
    ),
    (
        "OpenRouter and the model's provider",
        "OpenRouter y el proveedor del modelo",
    ),
    (
        "Free models may keep and use what you send",
        "Los modelos gratuitos pueden guardar y usar lo que envías",
    ),
    (
        "The voice service the owner entered",
        "El servicio de voz que indicó quien es dueño del servidor",
    ),
    (
        "WordPerch keeps no audio. The voice service has its own rules",
        "WordPerch no guarda audio. El servicio de voz tiene sus propias reglas",
    ),
    ("Music folders", "Carpetas de música"),
    (
        "Choose folders with MP3, M4A, FLAC, WAV, Ogg or Opus files. Playlists in them work too.",
        "Elige carpetas con archivos MP3, M4A, FLAC, WAV, Ogg u Opus. Las listas que contengan también funcionan.",
    ),
    ("Video folders", "Carpetas de vídeo"),
    (
        "Choose folders with MP4, M4V, MOV, WebM or MKV files, such as Tide (2020)/Tide (2020).mp4. A file called trailer.mp4 beside a film is its trailer, and poster.jpg and fanart.jpg are its pictures. Subtitles are .srt or .vtt files with the film's name, such as Tide (2020).en.srt, or in a folder called Subs.",
        "Elige carpetas con archivos MP4, M4V, MOV, WebM o MKV, como Tide (2020)/Tide (2020).mp4. Un archivo llamado trailer.mp4 junto a una película es su tráiler, y poster.jpg y fanart.jpg son sus imágenes. Los subtítulos son archivos .srt o .vtt con el nombre de la película, como Tide (2020).es.srt, o están en una carpeta llamada Subs.",
    ),
    ("Model", "Modelo"),
    (
        "The server's name for the model. Leave it empty for the server's own choice.",
        "El nombre que el servidor da al modelo. Déjalo vacío para que elija el servidor.",
    ),
    ("Voice service", "tu servicio de voz"),
    (
        "The address before realtime, such as https://voice.example.com/v1.",
        "La dirección que va antes de realtime, como https://voice.example.com/v1.",
    ),
];

pub(super) fn said_or_kept(text: String) -> String {
    let said = SAID.iter().chain(USED).find(|(english, _)| *english == text);
    said.map_or(text, |(_, spanish)| (*spanish).to_owned())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::super::build;
    use super::*;

    #[test]
    fn every_sentence_about_our_own_plugins_is_said_in_spanish() {
        let written: BTreeSet<String> = build()
            .into_iter()
            .flat_map(|entry| [vec![entry.summary], entry.gets, entry.know, entry.sees].concat())
            .collect();
        let translated: BTreeSet<String> = SAID.iter().map(|(english, _)| (*english).to_owned()).collect();
        assert_eq!(written, translated);
        assert_eq!(translated.len(), SAID.len());
    }

    const NAMES: [&str; 3] = ["Anthropic", "OpenAI", "openlibrary.org"];

    #[test]
    fn what_our_own_plugins_send_and_ask_for_is_said_in_spanish() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugins/contract-fixtures");
        let mut written = BTreeSet::new();
        for file in std::fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_none_or(|kind| kind != "json") {
                continue;
            }
            let plugin: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
            let mut told = |part: &serde_json::Value, keys: &[&str]| {
                let texts = keys.iter().filter_map(|key| part[*key].as_str());
                written.extend(texts.filter(|text| !text.is_empty()).map(str::to_owned));
            };
            told(&plugin["data"], &["sends", "to", "kept"]);
            told(&plugin["folders"], &["label", "help"]);
            told(&plugin["service"], &["label", "help"]);
            for setting in plugin["settings"].as_array().into_iter().flatten() {
                told(setting, &["label", "help"]);
            }
        }
        for name in NAMES {
            assert!(written.remove(name), "{name}");
        }
        let said = |text: &String| SAID.iter().chain(USED).any(|(english, _)| english == text);
        let missing: Vec<&String> = written.iter().filter(|text| !said(text)).collect();
        assert!(missing.is_empty(), "{missing:#?}");
        let unused: Vec<&str> = USED
            .iter()
            .map(|(english, _)| *english)
            .filter(|english| !written.contains(*english))
            .collect();
        assert!(unused.is_empty(), "{unused:#?}");
    }

    #[test]
    fn a_sentence_another_author_wrote_stays_as_it_is() {
        assert_eq!(said_or_kept("Reads my own shelf".to_owned()), "Reads my own shelf");
        assert_eq!(
            said_or_kept("It is free and needs no account.".to_owned()),
            "Es gratis y no necesita cuenta."
        );
    }
}
