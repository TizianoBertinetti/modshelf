use std::fmt;

/// Identificador de un recurso: tipo, grupo e instancia (la "clave TGI").
///
/// Dos recursos con la misma clave en `Mods` chocan: el juego usa uno solo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ResourceKey {
    pub type_id: u32,
    pub group: u32,
    pub instance: u64,
}

impl ResourceKey {
    pub const fn new(type_id: u32, group: u32, instance: u64) -> Self {
        Self { type_id, group, instance }
    }
}

impl fmt::Display for ResourceKey {
    /// Formato habitual en las herramientas de Sims 4: `TTTTTTTT:GGGGGGGG:IIIIIIIIIIIIIIII`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:08X}:{:08X}:{:016X}", self.type_id, self.group, self.instance)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_uses_padded_hex() {
        let key = ResourceKey::new(0x034A_EECB, 0x8000_0000, 0x1234);
        assert_eq!(key.to_string(), "034AEECB:80000000:0000000000001234");
    }
}
