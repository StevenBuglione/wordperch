use wordperch_core::language::Language;
use wordperch_core::said;

const SAID: &[said::Pair] = &[
    (
        "WordPerch blocked the key that signed this plugin: {}",
        "WordPerch bloqueó la clave que firmó este complemento: {}",
    ),
    (
        "WordPerch blocked this version: {}",
        "WordPerch bloqueó esta versión: {}",
    ),
    (
        "The registry it came from blocked the key that signed this plugin: {}",
        "El registro del que procede bloqueó la clave que firmó este complemento: {}",
    ),
    (
        "The registry it came from blocked this version: {}",
        "El registro del que procede bloqueó esta versión: {}",
    ),
    (
        "A newer version is available. Look at it again.",
        "Hay una versión más nueva. Míralo de nuevo.",
    ),
    (
        "The plugin now asks for different permissions. Review them again.",
        "Ahora el complemento pide otros permisos. Revísalos de nuevo.",
    ),
    (
        "Say whether to keep or delete the sign-ins to it.",
        "Indica si quieres conservar o eliminar los inicios de sesión.",
    ),
    (
        "The sign-ins can't be deleted while the AI sandbox isn't running. Try again later, or keep them.",
        "Los inicios de sesión no se pueden eliminar mientras el entorno aislado de la IA no esté en marcha. Inténtalo más tarde o consérvalos.",
    ),
    (
        "Read and accept {}'s terms first.",
        "Primero lee y acepta las condiciones de {}.",
    ),
    (
        "There's no earlier version to go back to.",
        "No hay una versión anterior a la que volver.",
    ),
    (
        "Plugins can't run on this server right now.",
        "Ahora mismo este servidor no puede ejecutar complementos.",
    ),
    (
        "Java plugins no longer run here. Install this plugin's WebAssembly version.",
        "Aquí ya no funcionan los complementos de Java. Instala la versión WebAssembly de este complemento.",
    ),
    (
        "The block list isn't readable.",
        "No se puede leer la lista de bloqueados.",
    ),
    (
        "The block list is in a format this server doesn't know.",
        "La lista de bloqueados tiene un formato que este servidor no conoce.",
    ),
    (
        "The block list is older than the one this server already has.",
        "La lista de bloqueados es más antigua que la que ya tiene este servidor.",
    ),
    (
        "The block list changed without a new number.",
        "La lista de bloqueados cambió sin un número nuevo.",
    ),
    (
        "The block list on the shelf isn't signed by WordPerch.",
        "La lista de bloqueados incluida no está firmada por WordPerch.",
    ),
    (
        "The block list isn't signed by a key you trust for this registry.",
        "La lista de bloqueados no está firmada con una clave en la que confías para este registro.",
    ),
    (
        "This plugin doesn't say which program to run. Its manifest needs a harness.supply section.",
        "Este complemento no dice qué programa ejecutar. A su manifiesto le falta la sección harness.supply.",
    ),
    (
        "The plugin is larger than 64 MiB.",
        "El complemento ocupa más de 64 MiB.",
    ),
    (
        "The plugin disappeared during installation.",
        "El complemento desapareció durante la instalación.",
    ),
    (
        "Approve the exact permissions the plugin requests.",
        "Aprueba exactamente los permisos que pide el complemento.",
    ),
    ("Unknown setting '{}'.", "Ajuste desconocido: «{}»."),
    (
        "Setting values are limited to 4000 characters.",
        "El valor de un ajuste puede tener hasta 4000 caracteres.",
    ),
    (
        "This is a WebAssembly module, not a component.",
        "Esto es un módulo de WebAssembly, no un componente.",
    ),
    (
        "The file is not a WebAssembly component.",
        "El archivo no es un componente de WebAssembly.",
    ),
    (
        "The component needs exactly one wordperch-plugin section holding its manifest.",
        "El componente necesita exactamente una sección wordperch-plugin con su manifiesto.",
    ),
    (
        "The manifest is larger than 64 KiB.",
        "El manifiesto ocupa más de 64 KiB.",
    ),
    (
        "The wordperch-plugin section is not a readable plugin manifest.",
        "La sección wordperch-plugin no contiene un manifiesto que se pueda leer.",
    ),
    (
        "The plugin uses an interface that isn't ready for other plugins yet.",
        "El complemento usa una interfaz que aún no está disponible para otros complementos.",
    ),
    ("The component is not valid: {}", "El componente no es válido: {}"),
    (
        "Library providers require the library-plugin interface and only library permissions.",
        "Los proveedores de bibliotecas necesitan la interfaz library-plugin y solo permisos de biblioteca.",
    ),
    (
        "Library writes need a provider.",
        "Para escribir en una biblioteca hace falta un proveedor.",
    ),
    (
        "The plugin imports {}, which is not part of the WordPerch plugin API.",
        "El complemento importa {}, que no forma parte de la API de complementos de WordPerch.",
    ),
    ("The plugin does not export {}.", "El complemento no exporta {}."),
    (
        "This server can't use '{}' from this kind of plugin yet.",
        "Este servidor aún no puede usar «{}» de este tipo de complemento.",
    ),
    ("That plugin isn't available.", "Ese complemento no está disponible."),
    ("The database didn't answer.", "La base de datos no respondió."),
    ("The plugin couldn't be saved.", "No se pudo guardar el complemento."),
    ("This version asks for more: {}.", "Esta versión pide más: {}."),
    (
        "Only plugins WordPerch reviewed update themselves.",
        "Solo se actualizan solos los complementos que WordPerch ha revisado.",
    ),
    (
        "The plugin failed its check.",
        "El complemento no superó la comprobación.",
    ),
    ("It didn't start.", "No se inició."),
    (
        "The earlier version's file was changed on the server, so it can't be used.",
        "El archivo de la versión anterior se modificó en el servidor, así que no se puede usar.",
    ),
    ("The plugin could not be read.", "No se pudo leer el complemento."),
    ("Another file already provides '{}'.", "Otro archivo ya ofrece «{}»."),
    ("Could not start: {}", "No se pudo iniciar: {}"),
    ("The plugins couldn't be read.", "No se pudieron leer los complementos."),
    (
        "Older than the installed {}.",
        "Más antiguo que la versión instalada, {}.",
    ),
    (
        "The owner went back from this version.",
        "El administrador volvió atrás desde esta versión.",
    ),
    (
        "Could not read the pending plugin installation.",
        "No se pudo leer la instalación pendiente del complemento.",
    ),
    (
        "The channel record is unreadable.",
        "No se puede leer el registro del canal.",
    ),
    (
        "A previous check found a newer or conflicting channel revision.",
        "Una comprobación anterior encontró una revisión del canal más nueva o en conflicto.",
    ),
    ("Could not record the channel.", "No se pudo guardar el canal."),
    ("Invalid channel name.", "El nombre del canal no es válido."),
    (
        "Check the channel name, plugin list, trust roles and build fingerprints.",
        "Revisa el nombre del canal, la lista de complementos, los roles de confianza y las huellas de las compilaciones.",
    ),
    (
        "No supported local program builder for this platform.",
        "Esta plataforma no tiene una forma compatible de preparar el programa.",
    ),
    (
        "A channel needs one consistent revision, publisher and curator.",
        "Un canal necesita una sola revisión, un editor y un responsable coherentes.",
    ),
    (
        "The channel is stale or does not match this source.",
        "El canal está caducado o no corresponde a este origen.",
    ),
    (
        "The channel moved backwards or replaced an existing revision.",
        "El canal retrocedió o sustituyó una revisión existente.",
    ),
    (
        "The channel has duplicate plugins or too many entries.",
        "El canal tiene complementos repetidos o demasiadas entradas.",
    ),
    (
        "The channel does not include this plugin.",
        "El canal no incluye este complemento.",
    ),
    (
        "A release document has the wrong format.",
        "Un documento de la versión tiene un formato incorrecto.",
    ),
    (
        "A release document lacks its required signature.",
        "A un documento de la versión le falta la firma obligatoria.",
    ),
    (
        "The release references an artifact outside this repository.",
        "La versión hace referencia a un archivo que está fuera de este repositorio.",
    ),
    (
        "An artifact reference is not a pinned digest.",
        "La referencia a un archivo no incluye su huella.",
    ),
    ("The channel repeats a platform.", "El canal repite una plataforma."),
    (
        "No qualification is available for this platform.",
        "No hay una comprobación disponible para esta plataforma.",
    ),
    (
        "This release does not match the requested plugin, repository or server.",
        "Esta versión no corresponde al complemento, al repositorio o al servidor pedidos.",
    ),
    ("The component is too large.", "El componente es demasiado grande."),
    (
        "The program inputs have a different publisher.",
        "Los archivos del programa son de otro editor.",
    ),
    (
        "Only harnesses can declare program transcripts.",
        "Solo los complementos de programas de IA pueden declarar transcripciones.",
    ),
    (
        "The program recipe is too large.",
        "La receta del programa es demasiado grande.",
    ),
    (
        "Channel, publisher and qualification keys must be independent.",
        "Las claves del canal, del editor y de la comprobación deben ser distintas.",
    ),
    ("Invalid channel address.", "La dirección del canal no es válida."),
    (
        "This channel is outside the selected repository.",
        "Este canal está fuera del repositorio elegido.",
    ),
    ("Unreadable channel.", "No se puede leer el canal."),
    (
        "Unreadable qualification evidence.",
        "No se pueden leer las pruebas de la comprobación.",
    ),
    (
        "Each declared platform needs its own proof in order.",
        "Cada plataforma declarada necesita su propia prueba, en orden.",
    ),
    (
        "The package and release publishers disagree.",
        "El editor del paquete y el de la versión no coinciden.",
    ),
    (
        "The package has no usable manifest.",
        "El paquete no tiene un manifiesto que se pueda usar.",
    ),
    (
        "This registry's address isn't an OCI registry. Remove it and add its new address.",
        "La dirección de este registro no es un registro OCI. Quítalo y añade su nueva dirección.",
    ),
    (
        "The registry's catalog isn't readable.",
        "No se puede leer el catálogo del registro.",
    ),
    (
        "The registry's catalog isn't signed by a key you trust for it.",
        "El catálogo del registro no está firmado con una clave en la que confías.",
    ),
    (
        "The registry's catalog is in a format this server doesn't know.",
        "El catálogo del registro tiene un formato que este servidor no conoce.",
    ),
    (
        "The registry lists more than 500 packages.",
        "El registro ofrece más de 500 paquetes.",
    ),
    (
        "The registry's address isn't valid.",
        "La dirección del registro no es válida.",
    ),
    (
        "The package address isn't valid.",
        "La dirección del paquete no es válida.",
    ),
    (
        "The package isn't signed by a key you trust for this registry. Nothing was installed.",
        "El paquete no está firmado con una clave en la que confías para este registro. No se instaló nada.",
    ),
    (
        "The package isn't a WebAssembly component in the OCI format. Nothing was installed.",
        "El paquete no es un componente de WebAssembly en formato OCI. No se instaló nada.",
    ),
    (
        "The package or its publisher changed. Review it again.",
        "El paquete o su editor cambió. Revísalo de nuevo.",
    ),
    (
        "Review this channel release before installing it.",
        "Revisa esta versión del canal antes de instalarla.",
    ),
    (
        "The server cannot unlock this source.",
        "El servidor no puede abrir este origen.",
    ),
    (
        "Check the source path, expiry, credential and CA certificate.",
        "Revisa la ruta del origen, la caducidad, la credencial y el certificado de la CA.",
    ),
    (
        "The registry no longer lists that version.",
        "El registro ya no ofrece esa versión.",
    ),
    (
        "Name the registry in 1 to 60 characters.",
        "Ponle al registro un nombre de 1 a 60 caracteres.",
    ),
    (
        "Enter the registry's address, such as ghcr.io/example/plugins.",
        "Escribe la dirección del registro, por ejemplo ghcr.io/example/plugins.",
    ),
    ("Add one to five public keys.", "Añade de una a cinco claves públicas."),
    (
        "Paste the publisher's cosign public key, a P-256 key in PEM.",
        "Pega la clave pública de cosign del editor, una clave P-256 en PEM.",
    ),
    ("That registry is already added.", "Ese registro ya está añadido."),
    (
        "The package needs its original publisher's signature.",
        "El paquete necesita la firma de su editor original.",
    ),
    (
        "The package says something different from its listing. Nothing was installed.",
        "El paquete dice algo distinto de lo que indica su ficha. No se instaló nada.",
    ),
    ("That registry isn't added.", "Ese registro no está añadido."),
    ("That version is already installed.", "Esa versión ya está instalada."),
    (
        "The server couldn't make an id.",
        "El servidor no pudo crear un identificador.",
    ),
    (
        "The plugins that ship with WordPerch couldn't be read on this server.",
        "En este servidor no se pudieron leer los complementos que vienen con WordPerch.",
    ),
    (
        "Enter the key again for the new address.",
        "Vuelve a escribir la clave para la nueva dirección.",
    ),
    ("The registry didn't answer.", "El registro no respondió."),
    ("The registry answered {}.", "El registro respondió {}."),
    (
        "The registry requires a valid pull credential.",
        "El registro pide una credencial de descarga válida.",
    ),
    (
        "The registry sent more than it listed.",
        "El registro envió más de lo que indicaba.",
    ),
    (
        "The download doesn't match the digest the registry signed.",
        "La descarga no coincide con la huella que firmó el registro.",
    ),
    (
        "The registry sent an unreadable manifest.",
        "El registro envió un manifiesto que no se puede leer.",
    ),
    ("The connection couldn't be set up.", "No se pudo preparar la conexión."),
    (
        "The plugin for this storage isn't running.",
        "El complemento de este almacenamiento no está en marcha.",
    ),
    (
        "The manifest provides '{}', but the plugin does not export {}.",
        "El manifiesto ofrece «{}», pero el complemento no exporta {}.",
    ),
    ("The component is {}.", "El componente no se puede usar: {}."),
    (
        "WordPerch hasn't reviewed this plugin. To use it, turn on Developer plugins under Plugins, Custom plugins.",
        "WordPerch no ha revisado este complemento. Para usarlo, activa Complementos de desarrollador en Complementos, Complementos propios.",
    ),
];

pub fn said(kept: &str, language: Language) -> String {
    said::again(SAID, kept, language).unwrap_or_else(|| kept.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_sentence_is_said_in_the_readers_language() {
        let kept = "That version is already installed.";
        assert_eq!(said(kept, Language::English), kept);
        assert_eq!(said(kept, Language::Spanish), "Esa versión ya está instalada.");
    }

    #[test]
    fn the_values_in_a_sentence_stay_as_they_are() {
        assert_eq!(
            said("Older than the installed 2.1.0.", Language::Spanish),
            "Más antiguo que la versión instalada, 2.1.0."
        );
        assert_eq!(
            said(
                "The manifest provides 'voice', but the plugin does not export wordperch:voice/calls.",
                Language::Spanish
            ),
            "El manifiesto ofrece «voice», pero el complemento no exporta wordperch:voice/calls."
        );
    }

    #[test]
    fn a_sentence_nobody_knows_is_shown_as_it_is() {
        assert_eq!(
            said("Written by the plugin's author", Language::Spanish),
            "Written by the plugin's author"
        );
    }

    #[test]
    fn both_languages_carry_the_same_values() {
        assert_eq!(said::uneven(SAID), Vec::<&str>::new());
    }
}
