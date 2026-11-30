//! Nombres de los tipos de recurso más comunes de Los Sims 4.
//!
//! La tabla no es exhaustiva: un tipo que no figura se muestra por su número.

/// Descripción legible de un tipo de recurso.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypeInfo {
    /// Etiqueta corta, como la usan s4pe y Sims 4 Studio (p. ej. `CASP`).
    pub tag: &'static str,
    /// Nombre en español.
    pub name: &'static str,
}

const TYPES: &[(u32, &str, &str)] = &[
    (0x034A_EECB, "CASP", "Parte de CAS"),
    (0x015A_1849, "GEOM", "Malla de CAS"),
    (0x3C1A_F1F2, "THUM", "Miniatura de CAS"),
    (0x3C2A_8647, "THUM", "Miniatura de objeto"),
    (0x00B2_D882, "_IMG", "Imagen DST"),
    (0x3453_CF95, "RLE2", "Imagen RLE"),
    (0x2BC0_4EDF, "LRLE", "Imagen RLE sin pérdida"),
    (0x01A5_27DB, "SNR", "Audio"),
    (0xBC4A_5044, "CLHD", "Cabecera de animación"),
    (0xBA85_6C78, "RLES", "Imagen RLE especular"),
    (0x2F7D_0004, "PNG", "Imagen PNG"),
    (0xAC16_FBEC, "RMAP", "Mapa de regiones"),
    (0x0354_796A, "TONE", "Tono de piel"),
    (0xC0DB_5AE7, "OBJD", "Definición de objeto"),
    (0x319E_4F1D, "COBJ", "Objeto de catálogo"),
    (0x0166_1233, "MODL", "Modelo"),
    (0x01D1_0F34, "MLOD", "Modelo (LOD)"),
    (0x8EAF_13DE, "_RIG", "Esqueleto"),
    (0x220557DA, "STBL", "Tabla de textos"),
    (0x0166_038C, "NMAP", "Mapa de nombres"),
    (0x545A_C67A, "DATA", "SimData"),
    (0x0333_406C, "XML", "Tuning XML"),
    (0x7DF2_169C, "SNIP", "Tuning de snippet"),
    (0x6BF1_5BBE, "S4SB", "Registro de batch fix de Sims 4 Studio"),
    (0x6B20_C4F3, "CLIP", "Clip de animación"),
    (0x02D5_DF13, "JAZZ", "Máquina de estados de animación"),
];

/// Devuelve el nombre de un tipo conocido.
pub fn type_info(type_id: u32) -> Option<TypeInfo> {
    TYPES
        .iter()
        .find(|(id, _, _)| *id == type_id)
        .map(|&(_, tag, name)| TypeInfo { tag, name })
}

/// Busca el id de un tipo por su etiqueta (`CASP`, `geom`...). Si dos tipos comparten
/// etiqueta (p. ej. las dos `THUM`), devuelve el primero.
pub fn type_by_tag(tag: &str) -> Option<u32> {
    TYPES
        .iter()
        .find(|(_, t, _)| t.eq_ignore_ascii_case(tag))
        .map(|&(id, _, _)| id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ids_are_unique() {
        let ids: HashSet<u32> = TYPES.iter().map(|t| t.0).collect();
        assert_eq!(ids.len(), TYPES.len());
    }

    #[test]
    fn finds_casp() {
        assert_eq!(type_info(0x034A_EECB).unwrap().tag, "CASP");
        assert!(type_info(0xDEAD_BEEF).is_none());
    }
}
