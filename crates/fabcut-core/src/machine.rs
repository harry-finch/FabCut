//! Surface de travail. Provisoire : une seule surface fixe, en attendant les
//! machines (R-002).

use serde::Serialize;

/// Zone de travail, en millimètres, origine en bas à gauche.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Machine {
    /// Identifiant stable, en minuscules.
    pub id: &'static str,
    /// Nom affiché (non traduit).
    pub name: &'static str,
    /// Largeur de la zone (X), en mm.
    pub width: f64,
    /// Profondeur de la zone (Y), en mm.
    pub height: f64,
}

/// Surface provisoire de 12 × 12 pouces, arrondie à 305 × 305 mm
/// (hypothèse reprise de FabCut, remplacée par la machine choisie).
pub const DEFAULT_BED: Machine = Machine {
    id: "default",
    name: "Surface",
    width: 305.0,
    height: 305.0,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_bed_is_twelve_inches_square() {
        assert_eq!(DEFAULT_BED.width, 305.0);
        assert_eq!(DEFAULT_BED.height, 305.0);
        assert!((DEFAULT_BED.width - 12.0 * 25.4).abs() < 0.5);
    }
}
