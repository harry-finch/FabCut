//! Encodeur GPGL déterministe pour découpeuses Silhouette Cameo 3 et
//! Graphtec Cutting Pro (FC8600 / FC9000), et générateur du motif de test
//! 10 × 10 mm.
//!
//! Chaque dialecte est isolé dans sa propre fonction d'en-tête afin de
//! faciliter un ajustement chirurgical après les essais matériels (R-004).

use crate::cut::{CutParams, OffsetMode};
use crate::drawing::{Kind, Piece};
use crate::geom::{Affine, Seg, P};
use crate::machine::{Dialect, Machine};
use crate::toolpath::{generate, Toolpath, ToolpathError};
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

/// Marge numérique pour les bornes plateau `[0, width] × [0, height]` (mm).
const BED_EPS: f64 = 1e-6;

/// Nombre maximal de points par commande `D` pour ne pas saturer le tampon firmware.
const MAX_DRAW_POINTS_PER_CMD: usize = 50;

/// Correspondance entre le repère plateau (mm, origine bas-gauche, Y vers le haut)
/// et les deux axes entiers `(a, b)` du flux GPGL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AxisMapping {
    pub swap_axes: bool,
    pub invert_x: bool,
    pub invert_y: bool,
}

impl AxisMapping {
    /// Correspondance par défaut pour un dialecte GPGL (rotation pure 90°, det = +1, sans miroir).
    ///
    /// - `GpglSilhouette` (Silhouette Cameo 3) : tapis chargé par le bord haut,
    ///   axe 1 = avance tapis (`height - y`), axe 2 = chariot (`x`)
    ///   => `swap_axes: true, invert_x: false, invert_y: true`.
    /// - `GpglGraphtec` (Graphtec FC8600 / FC9000) : rouleau à l'arrière, sortie
    ///   face à l'opérateur par le bord bas (`y = 0` à l'avant), origine matérielle
    ///   avant-droite, axe 1 = avance rouleau (`y`), axe 2 = chariot (`width - x`)
    ///   => `swap_axes: true, invert_x: true, invert_y: false`.
    pub const fn default_for(dialect: Dialect) -> AxisMapping {
        match dialect {
            Dialect::GpglSilhouette => AxisMapping {
                swap_axes: true,
                invert_x: false,
                invert_y: true,
            },
            Dialect::GpglGraphtec => AxisMapping {
                swap_axes: true,
                invert_x: true,
                invert_y: false,
            },
        }
    }

    fn bounds_mm(self, machine: &Machine) -> (f64, f64) {
        if self.swap_axes {
            (machine.height, machine.width)
        } else {
            (machine.width, machine.height)
        }
    }

    fn map_point_mm(self, x: f64, y: f64, machine: &Machine) -> Result<(f64, f64), ToolpathError> {
        if !x.is_finite()
            || !y.is_finite()
            || x < -BED_EPS
            || x > machine.width + BED_EPS
            || y < -BED_EPS
            || y > machine.height + BED_EPS
        {
            return Err(ToolpathError::OutsideBed);
        }
        let cx = x.clamp(0.0, machine.width);
        let cy = y.clamp(0.0, machine.height);
        let mx = if self.invert_x {
            machine.width - cx
        } else {
            cx
        };
        let my = if self.invert_y {
            machine.height - cy
        } else {
            cy
        };
        Ok(if self.swap_axes { (my, mx) } else { (mx, my) })
    }
}

/// Flux GPGL encodé prêt à exporter ou envoyer, accompagné d'un aperçu lisible.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GpglOutput {
    pub bytes: Vec<u8>,
    pub preview_lines: Vec<String>,
    pub command_count: usize,
    pub byte_count: usize,
    pub dialect: Dialect,
    pub axis_mapping: AxisMapping,
}

struct GpglWriter {
    bytes: Vec<u8>,
    preview_lines: Vec<String>,
}

impl GpglWriter {
    fn new() -> Self {
        Self {
            bytes: Vec::new(),
            preview_lines: Vec::new(),
        }
    }

    fn push_raw(&mut self, raw: &[u8], preview: &str) {
        self.bytes.extend_from_slice(raw);
        self.preview_lines.push(preview.to_string());
    }

    fn push_cmd(&mut self, cmd: &str) {
        self.bytes.extend_from_slice(cmd.as_bytes());
        self.bytes.push(0x03);
        let mut line = String::with_capacity(cmd.len() + 5);
        line.push_str(cmd);
        line.push_str("<ETX>");
        self.preview_lines.push(line);
    }
}

/// Encode un `Toolpath` validé en flux GPGL pour `machine` et `params`.
pub fn encode(
    toolpath: &Toolpath,
    machine: &Machine,
    params: &CutParams,
    mapping: Option<AxisMapping>,
) -> Result<GpglOutput, ToolpathError> {
    params.validate(machine)?;
    if toolpath.paths.is_empty() {
        return Err(ToolpathError::Empty);
    }

    let dialect = machine.capabilities.dialect;
    let axis_mapping = mapping.unwrap_or_else(|| AxisMapping::default_for(dialect));
    let step_mm = machine.capabilities.step_mm;
    let quant = |mm: f64| -> i64 { (mm / step_mm).round() as i64 };

    let (max_a_mm, max_b_mm) = axis_mapping.bounds_mm(machine);
    let (max_a, max_b) = (quant(max_a_mm), quant(max_b_mm));

    let mut w = GpglWriter::new();
    // Constante provisoire Silhouette (`FC18` = mode lame pivotante actif, `FC0` = stylo),
    // à confirmer lors des essais matériels (R-004).
    let offset_cmd = if params.offset_mode == OffsetMode::Hardware && params.blade_offset_mm > 0.0 {
        18
    } else {
        0
    };

    match dialect {
        Dialect::GpglSilhouette => {
            write_silhouette_header(&mut w, max_a, max_b, params, offset_cmd);
        }
        Dialect::GpglGraphtec => {
            write_graphtec_header(&mut w, params, offset_cmd);
        }
    }

    let mut last_step: Option<(i64, i64)> = None;

    for path in &toolpath.paths {
        if path.pts.len() < 4 || path.pts.len() % 2 != 0 {
            continue;
        }
        let mut steps: Vec<(i64, i64)> = Vec::with_capacity(path.pts.len() / 2);
        for pair in path.pts.chunks_exact(2) {
            let (a_mm, b_mm) = axis_mapping.map_point_mm(pair[0], pair[1], machine)?;
            let step = (quant(a_mm), quant(b_mm));
            if step.0 < 0 || step.0 > max_a || step.1 < 0 || step.1 > max_b {
                return Err(ToolpathError::OutsideBed);
            }
            if steps.last().copied() != Some(step) {
                steps.push(step);
            }
        }
        if steps.len() < 2 {
            continue;
        }

        let start = steps[0];
        if last_step != Some(start) {
            w.push_cmd(&format!("M{},{}", start.0, start.1));
        }

        for chunk in steps[1..].chunks(MAX_DRAW_POINTS_PER_CMD) {
            let mut cmd = String::with_capacity(1 + chunk.len() * 12);
            cmd.push('D');
            for (idx, &(a, b)) in chunk.iter().enumerate() {
                if idx > 0 {
                    cmd.push(',');
                }
                let _ = write!(cmd, "{a},{b}");
            }
            w.push_cmd(&cmd);
        }

        last_step = steps.last().copied();
    }

    // Retour origine en fin de travail.
    w.push_cmd("H");

    let command_count = w.preview_lines.len();
    let byte_count = w.bytes.len();
    Ok(GpglOutput {
        bytes: w.bytes,
        preview_lines: w.preview_lines,
        command_count,
        byte_count,
        dialect,
        axis_mapping,
    })
}

/// En-tête GPGL spécifique à la Silhouette Cameo 3.
///
/// Hypothèse à confirmer sur matériel (R-004) : commande AutoBlade `TF{d}`
/// émise uniquement lorsque `blade_depth` est `Some(d)` avec `d > 0`.
fn write_silhouette_header(
    w: &mut GpglWriter,
    max_a: i64,
    max_b: i64,
    params: &CutParams,
    offset_cmd: u32,
) {
    w.push_raw(b"\x1b\x04", "<ESC><EOT>");
    w.push_cmd("FN0");
    w.push_cmd("\\0,0");
    w.push_cmd(&format!("Z{max_a},{max_b}"));
    w.push_cmd(&format!("J{}", params.tool));
    w.push_cmd(&format!("!{}", params.speed));
    w.push_cmd(&format!("FX{}", params.force));
    w.push_cmd(&format!("FC{offset_cmd}"));
    if let Some(depth) = params.blade_depth {
        if depth > 0 {
            w.push_cmd(&format!("TF{depth}"));
        }
    }
}

/// En-tête GPGL spécifique aux Graphtec FC8600 / FC9000.
///
/// Hypothèse à confirmer sur matériel (R-004) : combinaison de `!{speed}` et
/// des commandes de condition `TC1` (vitesse), `TC3` (force), `TC5` (qualité/tangentiel).
fn write_graphtec_header(w: &mut GpglWriter, params: &CutParams, offset_cmd: u32) {
    w.push_cmd("H");
    w.push_cmd(&format!("J{}", params.tool));
    w.push_cmd(&format!("!{}", params.speed));
    w.push_cmd(&format!("TC1,{}", params.speed * 10));
    w.push_cmd(&format!("TC3,{}", params.force));
    w.push_cmd("TC5,0");
    if params.offset_mode == OffsetMode::Hardware {
        w.push_cmd(&format!("FC{offset_cmd}"));
    }
}

/// Génère le parcours du motif de test standard : carré 10 × 10 mm à `(10, 10)..(20, 20)`
/// contenant le triangle inscrit `(12, 12)-(18, 12)-(15, 18)` (coupé avant le carré).
pub fn test_cut_toolpath(machine: &Machine, params: &CutParams) -> Result<Toolpath, ToolpathError> {
    let square = Piece {
        kind: Kind::Rect,
        segs: vec![
            Seg::Line {
                a: P::new(10.0, 10.0),
                b: P::new(20.0, 10.0),
            },
            Seg::Line {
                a: P::new(20.0, 10.0),
                b: P::new(20.0, 20.0),
            },
            Seg::Line {
                a: P::new(20.0, 20.0),
                b: P::new(10.0, 20.0),
            },
            Seg::Line {
                a: P::new(10.0, 20.0),
                b: P::new(10.0, 10.0),
            },
        ],
        closed: true,
        construction: false,
    };

    let triangle = Piece {
        kind: Kind::Polyline,
        segs: vec![
            Seg::Line {
                a: P::new(12.0, 12.0),
                b: P::new(18.0, 12.0),
            },
            Seg::Line {
                a: P::new(18.0, 12.0),
                b: P::new(15.0, 18.0),
            },
            Seg::Line {
                a: P::new(15.0, 18.0),
                b: P::new(12.0, 12.0),
            },
        ],
        closed: true,
        construction: false,
    };

    let pieces = [square, triangle];
    generate(&[(&pieces, Affine::IDENTITY)], machine, params)
}

/// Génère le parcours et le flux GPGL du motif de test 10 × 10 mm.
pub fn encode_test_cut(
    machine: &Machine,
    params: &CutParams,
    mapping: Option<AxisMapping>,
) -> Result<(Toolpath, GpglOutput), ToolpathError> {
    let tp = test_cut_toolpath(machine, params)?;
    let gpgl = encode(&tp, machine, params, mapping)?;
    Ok((tp, gpgl))
}
