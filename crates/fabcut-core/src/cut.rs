//! Paramètres de coupe validés contre les capacités de la machine active et
//! préréglages matières recommandés (valeurs de départ modifiables).
//! Aucune correction silencieuse : toute valeur hors domaine ou non finie
//! renvoie une erreur à code stable.

use crate::machine::Machine;
use serde::{Deserialize, Serialize};

/// Borne minimale de sur-coupe aux fermetures (mm).
pub const OVERCUT_MIN_MM: f64 = 0.0;
/// Borne maximale de sur-coupe aux fermetures (mm).
pub const OVERCUT_MAX_MM: f64 = 2.0;
/// Borne minimale de déport de lame (mm).
pub const BLADE_OFFSET_MIN_MM: f64 = 0.0;
/// Borne maximale de déport de lame (mm).
pub const BLADE_OFFSET_MAX_MM: f64 = 1.0;

/// Mode de compensation du déport de lame (*drag-knife*).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OffsetMode {
    /// Compensation matérielle déléguée au firmware de la découpeuse (`FC`).
    Hardware,
    /// Compensation géométrique calculée dans le parcours d'outil.
    Software,
    /// Aucune compensation appliquée.
    None,
}

/// Paramètres de coupe globaux pour un travail.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CutParams {
    /// Vitesse de coupe (échelle machine).
    pub speed: u32,
    /// Force / pression de lame (échelle machine).
    pub force: u32,
    /// Nombre de passes par contour (1..=passes_max).
    pub passes: u8,
    /// Sur-coupe aux fermetures de contours fermés (mm, 0.0..=2.0).
    pub overcut_mm: f64,
    /// Déport de lame (*blade offset*, mm, 0.0..=1.0).
    pub blade_offset_mm: f64,
    /// Mode d'application du déport de lame.
    pub offset_mode: OffsetMode,
    /// Profondeur de lame réglable (Cameo 3 uniquement : `Some(0..=10)`, `None` sur Graphtec).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blade_depth: Option<u32>,
    /// Numéro du porte-outil (1..=machine.capabilities.tools).
    pub tool: u8,
}

/// Erreurs de validation des paramètres de coupe, à code stable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CutError {
    SpeedOutOfRange,
    ForceOutOfRange,
    PassesOutOfRange,
    BladeDepthOutOfRange,
    OffsetOutOfRange,
    OvercutOutOfRange,
    ToolUnsupported,
}

impl CutError {
    pub const fn code(self) -> &'static str {
        match self {
            CutError::SpeedOutOfRange => "cut.speed_out_of_range",
            CutError::ForceOutOfRange => "cut.force_out_of_range",
            CutError::PassesOutOfRange => "cut.passes_out_of_range",
            CutError::BladeDepthOutOfRange => "cut.blade_depth_out_of_range",
            CutError::OffsetOutOfRange => "cut.offset_out_of_range",
            CutError::OvercutOutOfRange => "cut.overcut_out_of_range",
            CutError::ToolUnsupported => "cut.tool_unsupported",
        }
    }
}

impl CutParams {
    /// Valide strictement les paramètres contre les capacités de `machine`.
    /// Ne corrige ni ne borne jamais silencieusement une valeur.
    pub fn validate(&self, machine: &Machine) -> Result<(), CutError> {
        let caps = &machine.capabilities;
        if !caps.speed.contains(self.speed) {
            return Err(CutError::SpeedOutOfRange);
        }
        if !caps.force.contains(self.force) {
            return Err(CutError::ForceOutOfRange);
        }
        if self.passes < 1 || self.passes > caps.passes_max {
            return Err(CutError::PassesOutOfRange);
        }
        if self.tool < 1 || self.tool > caps.tools {
            return Err(CutError::ToolUnsupported);
        }
        match (caps.blade_depth, self.blade_depth) {
            (Some(range), Some(depth)) if range.contains(depth) => {}
            (None, None) => {}
            _ => return Err(CutError::BladeDepthOutOfRange),
        }
        if !self.overcut_mm.is_finite()
            || self.overcut_mm < OVERCUT_MIN_MM
            || self.overcut_mm > OVERCUT_MAX_MM
        {
            return Err(CutError::OvercutOutOfRange);
        }
        if !self.blade_offset_mm.is_finite()
            || self.blade_offset_mm < BLADE_OFFSET_MIN_MM
            || self.blade_offset_mm > BLADE_OFFSET_MAX_MM
        {
            return Err(CutError::OffsetOutOfRange);
        }
        Ok(())
    }
}

/// Préréglage matière intégré pour une machine du catalogue.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MaterialPreset {
    pub id: &'static str,
    pub machine_id: &'static str,
    pub params: CutParams,
}

/// Catalogue des préréglages matières par machine (valeurs de départ réalistes).
fn all_presets() -> Vec<MaterialPreset> {
    vec![
        // Silhouette Cameo 3 (vitesse 1–10, force 1–33, lame 0–10, 2 chariots)
        MaterialPreset {
            id: "vinyl-standard",
            machine_id: "silhouette-cameo-3",
            params: CutParams {
                speed: 5,
                force: 10,
                passes: 1,
                overcut_mm: 0.1,
                blade_offset_mm: 0.25,
                offset_mode: OffsetMode::Hardware,
                blade_depth: Some(1),
                tool: 1,
            },
        },
        MaterialPreset {
            id: "htv-flex",
            machine_id: "silhouette-cameo-3",
            params: CutParams {
                speed: 5,
                force: 8,
                passes: 1,
                overcut_mm: 0.1,
                blade_offset_mm: 0.25,
                offset_mode: OffsetMode::Hardware,
                blade_depth: Some(2),
                tool: 1,
            },
        },
        MaterialPreset {
            id: "cardstock-light",
            machine_id: "silhouette-cameo-3",
            params: CutParams {
                speed: 4,
                force: 20,
                passes: 2,
                overcut_mm: 0.2,
                blade_offset_mm: 0.25,
                offset_mode: OffsetMode::Hardware,
                blade_depth: Some(3),
                tool: 1,
            },
        },
        MaterialPreset {
            id: "stencil-mask",
            machine_id: "silhouette-cameo-3",
            params: CutParams {
                speed: 4,
                force: 14,
                passes: 1,
                overcut_mm: 0.2,
                blade_offset_mm: 0.25,
                offset_mode: OffsetMode::Hardware,
                blade_depth: Some(2),
                tool: 1,
            },
        },
        // Graphtec FC8600-60 (vitesse 1–30, force 1–48, profondeur manuelle sur porte-lame, 1 outil)
        MaterialPreset {
            id: "vinyl-standard",
            machine_id: "graphtec-fc8600-60",
            params: CutParams {
                speed: 15,
                force: 14,
                passes: 1,
                overcut_mm: 0.1,
                blade_offset_mm: 0.25,
                offset_mode: OffsetMode::Hardware,
                blade_depth: None,
                tool: 1,
            },
        },
        MaterialPreset {
            id: "htv-flex",
            machine_id: "graphtec-fc8600-60",
            params: CutParams {
                speed: 12,
                force: 12,
                passes: 1,
                overcut_mm: 0.1,
                blade_offset_mm: 0.25,
                offset_mode: OffsetMode::Hardware,
                blade_depth: None,
                tool: 1,
            },
        },
        MaterialPreset {
            id: "cardstock-light",
            machine_id: "graphtec-fc8600-60",
            params: CutParams {
                speed: 8,
                force: 28,
                passes: 2,
                overcut_mm: 0.2,
                blade_offset_mm: 0.25,
                offset_mode: OffsetMode::Hardware,
                blade_depth: None,
                tool: 1,
            },
        },
        MaterialPreset {
            id: "stencil-mask",
            machine_id: "graphtec-fc8600-60",
            params: CutParams {
                speed: 10,
                force: 18,
                passes: 1,
                overcut_mm: 0.2,
                blade_offset_mm: 0.25,
                offset_mode: OffsetMode::Hardware,
                blade_depth: None,
                tool: 1,
            },
        },
        // Graphtec FC9000-75 (vitesse 1–30, force 1–48, profondeur manuelle sur porte-lame, 1 outil)
        MaterialPreset {
            id: "vinyl-standard",
            machine_id: "graphtec-fc9000-75",
            params: CutParams {
                speed: 18,
                force: 14,
                passes: 1,
                overcut_mm: 0.1,
                blade_offset_mm: 0.25,
                offset_mode: OffsetMode::Hardware,
                blade_depth: None,
                tool: 1,
            },
        },
        MaterialPreset {
            id: "htv-flex",
            machine_id: "graphtec-fc9000-75",
            params: CutParams {
                speed: 14,
                force: 12,
                passes: 1,
                overcut_mm: 0.1,
                blade_offset_mm: 0.25,
                offset_mode: OffsetMode::Hardware,
                blade_depth: None,
                tool: 1,
            },
        },
        MaterialPreset {
            id: "cardstock-light",
            machine_id: "graphtec-fc9000-75",
            params: CutParams {
                speed: 10,
                force: 28,
                passes: 2,
                overcut_mm: 0.2,
                blade_offset_mm: 0.25,
                offset_mode: OffsetMode::Hardware,
                blade_depth: None,
                tool: 1,
            },
        },
        MaterialPreset {
            id: "stencil-mask",
            machine_id: "graphtec-fc9000-75",
            params: CutParams {
                speed: 12,
                force: 18,
                passes: 1,
                overcut_mm: 0.2,
                blade_offset_mm: 0.25,
                offset_mode: OffsetMode::Hardware,
                blade_depth: None,
                tool: 1,
            },
        },
    ]
}

/// Préréglages matières disponibles pour la machine `machine_id`.
pub fn presets_for(machine_id: &str) -> Vec<MaterialPreset> {
    all_presets()
        .into_iter()
        .filter(|p| p.machine_id == machine_id)
        .collect()
}

/// Paramètres de coupe par défaut pour `machine` (préréglage `vinyl-standard`
/// s'il existe pour cette machine, sinon valeurs sûres dans ses bornes).
pub fn default_params(machine: &Machine) -> CutParams {
    if let Some(first) = presets_for(machine.id).into_iter().next() {
        return first.params;
    }
    let caps = &machine.capabilities;
    CutParams {
        speed: caps.speed.min,
        force: caps.force.min,
        passes: 1,
        overcut_mm: 0.0,
        blade_offset_mm: 0.0,
        offset_mode: OffsetMode::None,
        blade_depth: caps.blade_depth.map(|r| r.min),
        tool: 1,
    }
}
