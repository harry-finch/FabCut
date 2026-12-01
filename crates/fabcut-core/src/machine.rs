//! Catalogue des découpeuses vinyle prises en charge et configuration de la
//! surface de travail active (mm, origine en bas à gauche, Y vers le haut).
//! Aucune correction silencieuse : toute machine inconnue, support incompatible
//! ou dimension hors bornes produit une erreur à code stable.

use serde::{Deserialize, Serialize};

/// Dialecte GPGL de la machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dialect {
    #[serde(rename = "gpgl-silhouette")]
    GpglSilhouette,
    #[serde(rename = "gpgl-graphtec")]
    GpglGraphtec,
}

/// Bord du plateau affiché correspondant au sens d'insertion / d'alimentation
/// du support face à la machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FeedEdge {
    /// Chargement par l'avant vers l'arrière (tapis Silhouette Cameo 3 : flèche ↑ en haut).
    Top,
    /// Alimentation depuis le rouleau arrière vers l'avant (Graphtec FC : flèche ↓ en bas).
    Bottom,
}

/// Identification USB d'un modèle de machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct UsbId {
    /// Vendor ID USB (0x0B4D pour Graphtec / Silhouette).
    pub vid: u16,
    /// Product ID USB exact lorsqu'il est fixe (Cameo 3 : 0x112F).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pid: Option<u16>,
    /// Motif recherché dans la chaîne produit USB (insensible à la casse).
    pub product_match: &'static str,
}

/// Plage entière bornée (vitesse, force, profondeur de lame).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct IntRange {
    pub min: u32,
    pub max: u32,
}

impl IntRange {
    pub const fn new(min: u32, max: u32) -> Self {
        Self { min, max }
    }

    pub const fn contains(self, v: u32) -> bool {
        v >= self.min && v <= self.max
    }
}

/// Capacités matérielles d'une découpeuse.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Capabilities {
    pub speed: IntRange,
    pub force: IntRange,
    /// Profondeur de lame réglable (Cameo 3 : 0–10 ; absente sur Graphtec).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blade_depth: Option<IntRange>,
    /// Nombre de porte-outils (Cameo 3 : 2 ; Graphtec FC : 1).
    pub tools: u8,
    /// Nombre maximal de passes autorisées.
    pub passes_max: u8,
    /// Résolution mécanique / pas GPGL en mm (0,05 mm = 20 pas/mm).
    pub step_mm: f64,
    pub dialect: Dialect,
}

/// Support physique disponible sur une machine (tapis ou rouleau).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct MediaSpec {
    pub id: &'static str,
    pub width_min: f64,
    pub width_max: f64,
    pub default_width: f64,
    pub height_min: f64,
    pub height_max: f64,
    pub default_height: f64,
    pub width_adjustable: bool,
    pub height_adjustable: bool,
}

/// Fiche complète d'une machine du catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct MachineSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub usb: UsbId,
    pub capabilities: Capabilities,
    pub feed_edge: FeedEdge,
    pub media: &'static [MediaSpec],
    pub default_media: &'static str,
}

/// Configuration demandée pour la surface active (mm).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BedConfig {
    pub machine_id: String,
    pub media_id: String,
    pub width: f64,
    pub height: f64,
}

/// Erreurs de sélection ou de dimensionnement de la machine, à code stable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineError {
    UnknownMachine,
    UnsupportedMedia,
    SizeOutOfRange,
}

impl MachineError {
    pub const fn code(self) -> &'static str {
        match self {
            MachineError::UnknownMachine => "machine.unknown",
            MachineError::UnsupportedMedia => "machine.media_unsupported",
            MachineError::SizeOutOfRange => "machine.size_out_of_range",
        }
    }
}

/// Zone de travail active validée, en millimètres, origine en bas à gauche.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Machine {
    /// Identifiant stable de la machine.
    pub id: &'static str,
    /// Nom affiché (non traduit).
    pub name: &'static str,
    /// Identifiant du support actif (`mat-12x12`, `mat-12x24`, `roll`).
    pub media: &'static str,
    /// Largeur utile de la zone (X), en mm.
    pub width: f64,
    /// Profondeur / longueur utile de la zone (Y), en mm.
    pub height: f64,
    /// Capacités de la machine active.
    pub capabilities: Capabilities,
    /// Sens d'insertion / d'alimentation du support sur le plateau affiché.
    pub feed_edge: FeedEdge,
    /// Identification USB de la machine active.
    pub usb: UsbId,
}

impl Machine {
    /// Fiche complète du catalogue correspondant à cette machine.
    pub fn spec(&self) -> &'static MachineSpec {
        find_machine(self.id).expect("machine active toujours présente dans le catalogue")
    }

    /// Support actif dans le catalogue.
    pub fn media_spec(&self) -> &'static MediaSpec {
        self.spec()
            .media
            .iter()
            .find(|m| m.id == self.media)
            .expect("support actif toujours présent dans la fiche machine")
    }

    /// Configuration sérialisable correspondant à cet état.
    pub fn config(&self) -> BedConfig {
        BedConfig {
            machine_id: self.id.to_string(),
            media_id: self.media.to_string(),
            width: self.width,
            height: self.height,
        }
    }
}

const CAMEO3_MEDIA: &[MediaSpec] = &[
    MediaSpec {
        id: "mat-12x12",
        width_min: 305.0,
        width_max: 305.0,
        default_width: 305.0,
        height_min: 305.0,
        height_max: 305.0,
        default_height: 305.0,
        width_adjustable: false,
        height_adjustable: false,
    },
    MediaSpec {
        id: "mat-12x24",
        width_min: 305.0,
        width_max: 305.0,
        default_width: 305.0,
        height_min: 610.0,
        height_max: 610.0,
        default_height: 610.0,
        width_adjustable: false,
        height_adjustable: false,
    },
    MediaSpec {
        id: "roll",
        width_min: 305.0,
        width_max: 305.0,
        default_width: 305.0,
        height_min: 100.0,
        height_max: 3000.0,
        default_height: 600.0,
        width_adjustable: false,
        height_adjustable: true,
    },
];

const FC8600_60_MEDIA: &[MediaSpec] = &[MediaSpec {
    id: "roll",
    width_min: 50.0,
    width_max: 610.0,
    default_width: 610.0,
    height_min: 100.0,
    height_max: 5000.0,
    default_height: 600.0,
    width_adjustable: true,
    height_adjustable: true,
}];

const FC9000_75_MEDIA: &[MediaSpec] = &[MediaSpec {
    id: "roll",
    width_min: 50.0,
    width_max: 762.0,
    default_width: 762.0,
    height_min: 100.0,
    height_max: 5000.0,
    default_height: 600.0,
    width_adjustable: true,
    height_adjustable: true,
}];

/// Vendor ID USB partagé par Graphtec et Silhouette.
pub const USB_VID_GRAPHTEC: u16 = 0x0B4D;
/// Product ID USB de la Silhouette Cameo 3.
pub const USB_PID_CAMEO3: u16 = 0x112F;

/// Catalogue officiel des découpeuses vinyle gérées par FabCut.
pub const MACHINES: &[MachineSpec] = &[
    MachineSpec {
        id: "silhouette-cameo-3",
        name: "Silhouette Cameo 3",
        usb: UsbId {
            vid: USB_VID_GRAPHTEC,
            pid: Some(USB_PID_CAMEO3),
            product_match: "CAMEO",
        },
        capabilities: Capabilities {
            speed: IntRange::new(1, 10),
            force: IntRange::new(1, 33),
            blade_depth: Some(IntRange::new(0, 10)),
            tools: 2,
            passes_max: 5,
            step_mm: 0.05,
            dialect: Dialect::GpglSilhouette,
        },
        feed_edge: FeedEdge::Top,
        media: CAMEO3_MEDIA,
        default_media: "mat-12x12",
    },
    MachineSpec {
        id: "graphtec-fc8600-60",
        name: "Graphtec FC8600-60",
        usb: UsbId {
            vid: USB_VID_GRAPHTEC,
            pid: None,
            product_match: "FC8600",
        },
        capabilities: Capabilities {
            speed: IntRange::new(1, 30),
            force: IntRange::new(1, 48),
            blade_depth: None,
            tools: 1,
            passes_max: 5,
            step_mm: 0.05,
            dialect: Dialect::GpglGraphtec,
        },
        feed_edge: FeedEdge::Bottom,
        media: FC8600_60_MEDIA,
        default_media: "roll",
    },
    MachineSpec {
        id: "graphtec-fc9000-75",
        name: "Graphtec FC9000-75",
        usb: UsbId {
            vid: USB_VID_GRAPHTEC,
            pid: None,
            product_match: "FC9000",
        },
        capabilities: Capabilities {
            speed: IntRange::new(1, 30),
            force: IntRange::new(1, 48),
            blade_depth: None,
            tools: 1,
            passes_max: 5,
            step_mm: 0.05,
            dialect: Dialect::GpglGraphtec,
        },
        feed_edge: FeedEdge::Bottom,
        media: FC9000_75_MEDIA,
        default_media: "roll",
    },
];

/// Recherche une machine par son identifiant stable.
pub fn find_machine(id: &str) -> Option<&'static MachineSpec> {
    MACHINES.iter().find(|m| m.id == id)
}

/// Machine par défaut au démarrage : Silhouette Cameo 3 avec tapis 12 × 12 po.
pub fn default_machine() -> Machine {
    machine_with_defaults("silhouette-cameo-3").expect("cameo 3 présente dans le catalogue")
}

/// Construit une machine active avec son support et ses dimensions par défaut.
pub fn machine_with_defaults(machine_id: &str) -> Result<Machine, MachineError> {
    let spec = find_machine(machine_id).ok_or(MachineError::UnknownMachine)?;
    let media = spec
        .media
        .iter()
        .find(|m| m.id == spec.default_media)
        .ok_or(MachineError::UnsupportedMedia)?;
    Ok(Machine {
        id: spec.id,
        name: spec.name,
        media: media.id,
        width: media.default_width,
        height: media.default_height,
        capabilities: spec.capabilities,
        feed_edge: spec.feed_edge,
        usb: spec.usb,
    })
}

/// Valide une configuration de plateau sans jamais corriger silencieusement.
pub fn resolve_bed(config: &BedConfig) -> Result<Machine, MachineError> {
    let spec = find_machine(&config.machine_id).ok_or(MachineError::UnknownMachine)?;
    let media = spec
        .media
        .iter()
        .find(|m| m.id == config.media_id)
        .ok_or(MachineError::UnsupportedMedia)?;

    if !config.width.is_finite() || !config.height.is_finite() {
        return Err(MachineError::SizeOutOfRange);
    }

    const EPS: f64 = 1e-6;
    if config.width < media.width_min - EPS || config.width > media.width_max + EPS {
        return Err(MachineError::SizeOutOfRange);
    }
    if config.height < media.height_min - EPS || config.height > media.height_max + EPS {
        return Err(MachineError::SizeOutOfRange);
    }

    Ok(Machine {
        id: spec.id,
        name: spec.name,
        media: media.id,
        width: config.width,
        height: config.height,
        capabilities: spec.capabilities,
        feed_edge: spec.feed_edge,
        usb: spec.usb,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_machine_is_cameo3_12x12() {
        let m = default_machine();
        assert_eq!(m.id, "silhouette-cameo-3");
        assert_eq!(m.media, "mat-12x12");
        assert_eq!(m.width, 305.0);
        assert_eq!(m.height, 305.0);
        assert_eq!(m.usb.vid, 0x0B4D);
        assert_eq!(m.usb.pid, Some(0x112F));
    }

    #[test]
    fn catalog_has_three_expected_machines() {
        let ids: Vec<&str> = MACHINES.iter().map(|m| m.id).collect();
        assert_eq!(
            ids,
            vec![
                "silhouette-cameo-3",
                "graphtec-fc8600-60",
                "graphtec-fc9000-75",
            ]
        );
    }
}
