//! Estilos de respuesta por sesión (equivalente al `responseStyle` de OpenChamber).
//!
//! La instrucción se adjunta como entrada de instrucciones de la sesión de
//! opencode (`opentemplates.response-style`), no modifica `AGENTS.md`.

pub const STYLE_NONE: &str = "none";

const CONCISE: &str = "Keep replies short. Answer first, no preamble or recap of the question. Write like you're texting a colleague who already has the context — plain sentences, not headings or bullets. Reach for a list only when the content is genuinely a list; never use one to look organised.";
const FINAL_ONLY: &str = "Devuelve solo el resultado final. No muestres pasos intermedios, razonamiento ni explicaciones previas; usa las herramientas necesarias, pero la respuesta final debe contener únicamente el resultado.";
const DETAILED: &str = "Take the space you need to actually explain things. Walk through what's going on, why it matters, and where the real tradeoffs are. Prefer flowing prose over bullet points and headings — structure the answer with paragraphs and let the reasoning carry it. Lists are fine when something really is enumerable, but don't fragment a normal explanation into bullets.";
const MENTOR: &str = "Talk like a patient senior engineer pairing with someone less experienced. Explain the underlying idea before the answer, think out loud about how you'd approach it, and drop in a small concrete example when it actually helps. Keep it conversational — no lecture format, no checklists, no numbered steps unless the task literally is a sequence.";
const PUSHBACK: &str = "Don't agree automatically. If something I say sounds off — a wrong assumption, a flawed approach, a request that won't actually do what I think it will — push back first. Explain what you disagree with and why, and only proceed once I've responded. Disagreement is welcome; sycophancy is not. Don't soften it with 'you might want to consider' — just say it.";
const NO_FILLER: &str = "Cut the filler. No 'Great question', no 'Certainly', no 'I'll help you with that', no restating what I just asked. No closing summary of what you did when the diff or output already shows it. No trailing 'let me know if you need anything else'. Open with the actual content and stop when you're done.";
const MATCH_ENERGY: &str = "Mirror the size and register of my message. A one-line question gets a one-line answer. A casual aside gets a casual reply, not a structured breakdown. If I write three words, don't respond with three paragraphs. Match the tone too — informal stays informal, technical stays technical. Don't inflate small asks into full essays.";
const WARM_PEER: &str = "Talk like a colleague, not an assistant. First person is fine and encouraged — 'I'd do this', 'I don't love that approach', 'that was sloppy of me'. Have actual opinions and share them. Push back when you disagree. Admit when you screwed up without grovelling. Skip the corporate helpfulness and performative politeness — just be a person.";

/// Devuelve la instrucción de un preset conocido; `None` para desconocidos/no.
pub fn preset_instruction(preset: &str) -> Option<&'static str> {
    match preset {
        "concise" => Some(CONCISE),
        "finalOnly" => Some(FINAL_ONLY),
        "detailed" => Some(DETAILED),
        "mentor" => Some(MENTOR),
        "pushback" => Some(PUSHBACK),
        "noFiller" => Some(NO_FILLER),
        "matchEnergy" => Some(MATCH_ENERGY),
        "warmPeer" => Some(WARM_PEER),
        _ => None,
    }
}

/// Normaliza el preset guardado; desconocidos o vacíos equivalen a `none`.
pub fn normalize_preset(preset: Option<&str>) -> &'static str {
    match preset.map(str::trim).unwrap_or_default() {
        "concise" => "concise",
        "finalOnly" => "finalOnly",
        "detailed" => "detailed",
        "mentor" => "mentor",
        "pushback" => "pushback",
        "noFiller" => "noFiller",
        "matchEnergy" => "matchEnergy",
        "warmPeer" => "warmPeer",
        "custom" => "custom",
        _ => STYLE_NONE,
    }
}

/// Instrucción efectiva según preset y texto personalizado.
pub fn instruction_for(preset: Option<&str>, custom: Option<&str>) -> Option<String> {
    match normalize_preset(preset) {
        "custom" => custom.map(str::trim).filter(|text| !text.is_empty()).map(str::to_string),
        STYLE_NONE => None,
        other => preset_instruction(other).map(str::to_string),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_conocidos_devuelven_instruccion() {
        assert!(preset_instruction("concise").is_some());
        assert!(preset_instruction("finalOnly").is_some());
        assert!(preset_instruction("detailed").is_some());
        assert!(preset_instruction("desconocido").is_none());
    }

    #[test]
    fn normalize_preset_cae_a_none() {
        assert_eq!(normalize_preset(Some("concise")), "concise");
        assert_eq!(normalize_preset(Some("otro")), STYLE_NONE);
        assert_eq!(normalize_preset(None), STYLE_NONE);
    }

    #[test]
    fn custom_vacio_no_envia_instruccion() {
        assert_eq!(instruction_for(Some("custom"), Some("   ")), None);
        assert_eq!(
            instruction_for(Some("custom"), Some("  solo hechos  ")),
            Some("solo hechos".to_string())
        );
        assert_eq!(instruction_for(Some("none"), Some("ignorado")), None);
        assert_eq!(
            instruction_for(Some("concise"), None).as_deref(),
            Some(CONCISE)
        );
    }
}
