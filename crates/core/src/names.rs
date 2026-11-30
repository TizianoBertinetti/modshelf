//! Nombres legibles a partir del nombre interno de un CASP.
//!
//! Sims 4 Studio y los creadores suelen generar nombres como
//! `Blue_SEOULSOUL_SEOULSOUL_yfTop_Nude_202503192311047776_202504052059013891`:
//! color, creador (a veces repetido), prefijo de edad y género, nombre de la prenda y
//! marcas de tiempo. Todo lo que sale de acá es una estimación para mostrar.

/// Colores que S4S antepone al nombre de cada swatch.
const COLORS: &[&str] = &[
    "black", "blue", "brown", "gray", "grey", "green", "orange", "pink", "purple", "red", "white",
    "yellow", "beige", "multi", "solidblue", "nude",
];

fn is_timestamp(seg: &str) -> bool {
    seg.len() >= 12 && seg.bytes().all(|b| b.is_ascii_digit())
}

/// Quita marcas de tiempo y segmentos repetidos seguidos.
pub fn clean_name(raw: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for seg in raw.split('_') {
        if seg.is_empty() || is_timestamp(seg) {
            continue;
        }
        if out.last().is_some_and(|l| l.eq_ignore_ascii_case(seg)) {
            continue;
        }
        out.push(seg);
    }
    if out.is_empty() {
        raw.to_string()
    } else {
        out.join("_")
    }
}

/// Nombre para mostrar: sin marcas de tiempo, sin el color de adelante.
pub fn display_name(raw: &str) -> String {
    let clean = clean_name(raw);
    match clean.split_once('_') {
        Some((first, rest)) if COLORS.contains(&first.to_ascii_lowercase().as_str()) && !rest.is_empty() => {
            rest.to_string()
        }
        _ => clean,
    }
}

/// Prefijos de edad y género de los nombres de EA (`yfTop`, `amHair`, `cuBody`…).
fn is_age_prefixed(seg: &str) -> bool {
    let b = seg.as_bytes();
    b.len() > 2
        && matches!(b[0], b'y' | b'a' | b'e' | b't' | b'c' | b'p' | b'i' | b'h')
        && matches!(b[1], b'f' | b'm' | b'u')
        && b[2].is_ascii_uppercase()
}

/// Creador estimado: el primer segmento que no es un color ni un prefijo de edad.
pub fn guess_creator(raw: &str) -> Option<String> {
    let clean = clean_name(raw);
    let first = clean.split('_').find(|s| !COLORS.contains(&s.to_ascii_lowercase().as_str()))?;
    if is_age_prefixed(first) || first.len() < 2 || first.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    // "(MMS)" → "MMS"
    let trimmed = first.trim_matches(|c: char| c == '(' || c == ')' || c == '[' || c == ']');
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_timestamps_and_repeats() {
        let raw = "Blue_SEOULSOUL_SEOULSOUL_yfTop_Nude_202503192311047776_202504052059013891";
        assert_eq!(clean_name(raw), "Blue_SEOULSOUL_yfTop_Nude");
        assert_eq!(display_name(raw), "SEOULSOUL_yfTop_Nude");
        assert_eq!(guess_creator(raw).as_deref(), Some("SEOULSOUL"));
    }

    #[test]
    fn creator_cases() {
        assert_eq!(guess_creator("busra-tr_yfBody_Lingerie_2025").as_deref(), Some("busra-tr"));
        assert_eq!(guess_creator("(MMS)_HannahMontana_Outfit").as_deref(), Some("MMS"));
        assert_eq!(guess_creator("yfTop_Basic"), None);
        assert_eq!(guess_creator("Blue_202603311951333565"), None);
    }

    #[test]
    fn keeps_name_when_only_color() {
        assert_eq!(display_name("Blue"), "Blue");
    }
}
