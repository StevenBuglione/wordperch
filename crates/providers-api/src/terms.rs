use wordperch_core::language::Language;

pub const fn open_router_cost(language: Language) -> &'static str {
    match language {
        Language::English => {
            "With Free models only on, WordPerch checks that the endpoint's every price is zero before sending. Turned \
             off, a zero-retention endpoint answers from your own credits, within the limits you set. A key without a \
             credit limit is refused."
        }
        Language::Spanish => {
            "Con Solo modelos gratuitos activado, WordPerch comprueba antes de enviar que todos los precios del servicio \
             sean cero. Desactivado, responde con tus propios créditos un servicio que no guarda datos, dentro de los \
             límites que pongas. Se rechaza una clave sin límite de crédito."
        }
    }
}

pub const fn open_router_data(language: Language) -> &'static str {
    match language {
        Language::English => {
            "The passages go through the AI sandbox on this server to OpenRouter and the one endpoint WordPerch names. \
             Your key stays in your vault on this server and never enters the sandbox."
        }
        Language::Spanish => {
            "Los pasajes pasan por el entorno aislado de IA de este servidor hasta OpenRouter y el único servicio que \
             WordPerch indica. Tu clave se queda guardada y sellada en este servidor y nunca entra en ese entorno."
        }
    }
}

pub const fn open_ai_cost(language: Language) -> &'static str {
    match language {
        Language::English => {
            "Billed to your own OpenAI API account at OpenAI's prices. WordPerch and your household pay nothing."
        }
        Language::Spanish => {
            "Se cobra en tu propia cuenta de la API de OpenAI, a los precios de OpenAI. Ni WordPerch ni tu hogar pagan \
             nada."
        }
    }
}

pub const fn open_ai_data(language: Language) -> &'static str {
    match language {
        Language::English => {
            "The passage goes to OpenAI's API with storage off. Your API organization's data settings apply."
        }
        Language::Spanish => {
            "El pasaje va a la API de OpenAI con el almacenamiento desactivado. Se aplican los ajustes de datos de tu \
             organización en la API."
        }
    }
}

pub fn chatgpt_chooses(language: Language) -> &'static str {
    language.pick(
        "ChatGPT picks the model for your plan.",
        "ChatGPT elige el modelo según tu plan.",
    )
}

pub fn claude_model(alias: &str, language: Language) -> Option<&'static str> {
    Some(match alias {
        "haiku" => language.pick("Fastest, for quick questions.", "El más rápido, para preguntas breves."),
        "sonnet" => language.pick(
            "Balanced speed and depth for most reading.",
            "Equilibra rapidez y profundidad para casi cualquier lectura.",
        ),
        "opus" => language.pick(
            "Most capable, for long and careful answers.",
            "El más capaz, para respuestas largas y cuidadas.",
        ),
        _ => return None,
    })
}
