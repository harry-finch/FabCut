//! Générateur de parcours d'outil 2D déterministe pour découpeuses vinyle.
//!
//! Unités et tolérances (distinctes par rôle) :
//! - Coordonnées en millimètres, repère plateau (origine en bas à gauche, Y vers le haut).
//! - `crate::import::JOINED` (1e-4 mm) : tolérance topologique de chaînage des extrémités.
//! - `TOOLPATH_TOL` (0,05 mm) : tolérance d'aplatissement des arcs/cercles en cordes,
//!   cohérente avec le pas GPGL (0,05 mm) et distincte de `CURVE_TOL` (0,01 mm).
//! - `BED_EPS` (1e-6 mm) : tolérance numérique sur les limites `[0, width] × [0, height]`.
//! - `TRAVEL_EPS` (1e-4 mm) : seuil de distance au-delà duquel un déplacement lame levée est émis.

use crate::cut::{CutError, CutParams, OffsetMode};
use crate::drawing::Piece;
use crate::geom::{arc_steps, polar, Affine, BBox, Seg, P};
use crate::import::{JOINED, TINY};
use crate::machine::{Dialect, Machine};
use serde::Serialize;
use std::collections::BTreeMap;

/// Tolérance d'aplatissement des arcs et cercles dans le parcours d'outil (mm).
/// Cohérente avec la résolution GPGL (0,05 mm = 20 pas/mm), distincte de `CURVE_TOL` (0,01 mm).
pub const TOOLPATH_TOL: f64 = 0.05;

/// Marge numérique pour vérifier l'appartenance au plateau `[0, width] × [0, height]` (mm).
const BED_EPS: f64 = 1e-6;

/// Distance minimale (mm) au-delà de laquelle un déplacement lame levée est compté.
const TRAVEL_EPS: f64 = 1e-4;

/// Distance minimale (mm) entre deux sommets consécutifs distincts d'une polyligne.
const COINCIDENT_EPS: f64 = 1e-9;

/// Erreurs de génération du parcours d'outil, à code stable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolpathError {
    /// Aucune géométrie coupable posée sur le plateau.
    Empty,
    /// Au moins un point du parcours sort de `[0, width] × [0, height]`.
    OutsideBed,
    /// Paramètres de coupe invalides pour la machine active.
    InvalidCut(CutError),
}

impl ToolpathError {
    pub const fn code(self) -> &'static str {
        match self {
            ToolpathError::Empty => "toolpath.empty",
            ToolpathError::OutsideBed => "toolpath.outside_bed",
            ToolpathError::InvalidCut(e) => e.code(),
        }
    }
}

impl From<CutError> for ToolpathError {
    fn from(e: CutError) -> Self {
        ToolpathError::InvalidCut(e)
    }
}

/// Avertissements non bloquants détectés lors de la génération.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "code")]
pub enum ToolpathWarning {
    #[serde(rename = "toolpath.open_contours")]
    OpenContours { count: usize },
    #[serde(rename = "toolpath.tiny_segments")]
    TinySegments { count: usize },
    #[serde(rename = "toolpath.skipped_construction")]
    SkippedConstruction { count: usize },
}

/// Un trajet continu lame baissée (une passe d'un contour).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CutPath {
    pub closed: bool,
    /// Profondeur d'inclusion (0 = extérieur, 1 = dans un contour, etc.).
    pub depth: usize,
    /// Numéro de passe (1..=params.passes).
    pub pass: u8,
    /// Points aplatis `[x0, y0, x1, y1, …]` en mm (repère plateau).
    pub pts: Vec<f64>,
}

/// Un déplacement lame levée entre deux points du plateau (mm).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct TravelMove {
    pub from: [f64; 2],
    pub to: [f64; 2],
}

/// Bilan chiffré du parcours généré.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ToolpathStats {
    pub contours: usize,
    pub passes: u8,
    pub lifts: usize,
    pub cut_length_mm: f64,
    pub travel_length_mm: f64,
    pub estimated_seconds: f64,
}

/// Parcours d'outil complet, ordonné et validé dans les bornes du plateau.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Toolpath {
    pub paths: Vec<CutPath>,
    pub travels: Vec<TravelMove>,
    pub stats: ToolpathStats,
    pub warnings: Vec<ToolpathWarning>,
}

/// Contour intermédiaire aplati avant tri et émission des passes.
struct Contour {
    idx: usize,
    closed: bool,
    /// Pour un contour fermé : sommets uniques (sans répéter le premier à la fin).
    /// Pour un contour ouvert : suite ordonnée des points du début à la fin.
    verts: Vec<P>,
    bbox: BBox,
    area: f64,
    depth: usize,
}

/// Génère un parcours d'outil déterministe pour l'ensemble des dessins posés.
pub fn generate(
    items: &[(&[Piece], Affine)],
    machine: &Machine,
    params: &CutParams,
) -> Result<Toolpath, ToolpathError> {
    params.validate(machine)?;

    let mut skipped_construction = 0usize;
    let mut tiny_segments = 0usize;
    let mut raw_contours: Vec<(Vec<Seg>, bool)> = Vec::new();

    for &(pieces, affine) in items {
        let mut cuttable = Vec::new();
        for piece in pieces {
            if piece.construction {
                skipped_construction += 1;
            } else {
                cuttable.push(piece.clone());
            }
        }
        if cuttable.is_empty() {
            continue;
        }
        let transformed = crate::place::transform(&cuttable, affine);
        for piece in &transformed {
            for seg in &piece.segs {
                if seg.length() < TINY {
                    tiny_segments += 1;
                }
            }
        }
        raw_contours.extend(chain_pieces(&transformed));
    }

    if raw_contours.is_empty() {
        return Err(ToolpathError::Empty);
    }

    // Vérification exacte des bornes plateau sur les segments transformés (y compris les arcs).
    let mut exact_bbox = BBox::EMPTY;
    for (segs, _) in &raw_contours {
        for seg in segs {
            seg.extend(&mut exact_bbox);
        }
    }
    if exact_bbox.is_empty() {
        return Err(ToolpathError::Empty);
    }
    if !bbox_in_bed(exact_bbox, machine) {
        return Err(ToolpathError::OutsideBed);
    }

    // Aplatissement à `TOOLPATH_TOL` (0,05 mm) et construction des contours.
    let mut contours: Vec<Contour> = Vec::with_capacity(raw_contours.len());
    for (segs, closed) in raw_contours {
        let verts = flatten_contour(&segs, closed);
        if verts.len() < 2 {
            continue;
        }
        let mut bbox = BBox::EMPTY;
        for &p in &verts {
            if !point_in_bed(p, machine) {
                return Err(ToolpathError::OutsideBed);
            }
            bbox.add(p);
        }
        let area = if closed && verts.len() >= 3 {
            signed_area(&verts).abs()
        } else {
            0.0
        };
        contours.push(Contour {
            idx: contours.len(),
            closed,
            verts,
            bbox,
            area,
            depth: 0,
        });
    }

    if contours.is_empty() {
        return Err(ToolpathError::Empty);
    }

    let open_contours = contours.iter().filter(|c| !c.closed).count();

    // Calcul de la profondeur d'inclusion : nombre de contours fermés contenant strictement `i`.
    let n = contours.len();
    for i in 0..n {
        let mut depth = 0usize;
        for j in 0..n {
            if i == j || !contours[j].closed || contours[j].verts.len() < 3 {
                continue;
            }
            if contour_inside(&contours[i], &contours[j]) {
                depth += 1;
            }
        }
        contours[i].depth = depth;
    }

    // Tri par profondeur décroissante, puis plus proche voisin déterministe depuis (0, 0).
    let max_depth = contours.iter().map(|c| c.depth).max().unwrap_or(0);
    let mut used = vec![false; n];
    let mut cursor = P::new(0.0, 0.0);
    let mut paths: Vec<CutPath> = Vec::with_capacity(n * params.passes as usize);
    let mut travels: Vec<TravelMove> = Vec::new();
    let mut cut_length_mm = 0.0;
    let mut travel_length_mm = 0.0;
    let mut lifts = 0usize;

    for target_depth in (0..=max_depth).rev() {
        loop {
            let mut best: Option<(f64, usize, usize, bool)> = None;
            for (i, c) in contours.iter().enumerate() {
                if used[i] || c.depth != target_depth {
                    continue;
                }
                let (dist, start_idx, reverse) = best_entry(c, cursor);
                let better = match best {
                    None => true,
                    Some((bd, bi, _, _)) => dist
                        .total_cmp(&bd)
                        .then(c.idx.cmp(&contours[bi].idx))
                        .is_lt(),
                };
                if better {
                    best = Some((dist, i, start_idx, reverse));
                }
            }

            let Some((_, chosen_i, start_idx, reverse)) = best else {
                break;
            };
            used[chosen_i] = true;

            let c = &contours[chosen_i];
            let oriented = orient_contour(&c.verts, c.closed, start_idx, reverse);
            let mut pass_poly = build_pass_polyline(&oriented, c.closed, params.overcut_mm);

            if params.offset_mode == OffsetMode::Software && params.blade_offset_mm > 0.0 {
                pass_poly = apply_drag_knife_offset(&pass_poly, params.blade_offset_mm);
            }

            // Re-vérification stricte des bornes plateau après sur-coupe / compensation logicielle.
            for &p in &pass_poly {
                if !point_in_bed(p, machine) {
                    return Err(ToolpathError::OutsideBed);
                }
            }
            if pass_poly.len() < 2 {
                continue;
            }

            let pass_len = polyline_length(&pass_poly);
            let flat_pts: Vec<f64> = pass_poly.iter().flat_map(|p| [p.x, p.y]).collect();
            let start_pt = pass_poly[0];
            let end_pt = *pass_poly.last().unwrap();

            for pass in 1..=params.passes {
                if !paths.is_empty() && cursor.dist(start_pt) > TRAVEL_EPS {
                    // Levée entre le trajet précédent et le nouveau départ.
                    lifts += 1;
                }
                if cursor.dist(start_pt) > TRAVEL_EPS {
                    travels.push(TravelMove {
                        from: [cursor.x, cursor.y],
                        to: [start_pt.x, start_pt.y],
                    });
                    travel_length_mm += cursor.dist(start_pt);
                }
                cut_length_mm += pass_len;
                cursor = end_pt;
                paths.push(CutPath {
                    closed: c.closed,
                    depth: c.depth,
                    pass,
                    pts: flat_pts.clone(),
                });
            }
        }
    }

    if paths.is_empty() {
        return Err(ToolpathError::Empty);
    }

    // Levée finale à la fin du dernier trajet + retour origine.
    lifts += 1;
    let origin = P::new(0.0, 0.0);
    if cursor.dist(origin) > TRAVEL_EPS {
        travels.push(TravelMove {
            from: [cursor.x, cursor.y],
            to: [origin.x, origin.y],
        });
        travel_length_mm += cursor.dist(origin);
    }

    let estimated_seconds =
        estimate_duration_seconds(cut_length_mm, travel_length_mm, lifts, machine, params);

    let mut warnings = Vec::new();
    if open_contours > 0 {
        warnings.push(ToolpathWarning::OpenContours {
            count: open_contours,
        });
    }
    if tiny_segments > 0 {
        warnings.push(ToolpathWarning::TinySegments {
            count: tiny_segments,
        });
    }
    if skipped_construction > 0 {
        warnings.push(ToolpathWarning::SkippedConstruction {
            count: skipped_construction,
        });
    }

    Ok(Toolpath {
        paths,
        travels,
        stats: ToolpathStats {
            contours: contours.len(),
            passes: params.passes,
            lifts,
            cut_length_mm,
            travel_length_mm,
            estimated_seconds,
        },
        warnings,
    })
}

/// Chaîne les pièces connectées (extrémités à ≤ `JOINED`) en contours continus.
/// Les pièces déjà fermées sont conservées telles quelles ; les pièces ouvertes
/// sont reliées de manière strictement déterministe (ex. 4 `LINE` DXF -> 1 carré fermé).
fn chain_pieces(pieces: &[Piece]) -> Vec<(Vec<Seg>, bool)> {
    let mut contours: Vec<(Vec<Seg>, bool)> = Vec::new();
    let mut open_pieces: Vec<&Piece> = Vec::new();

    for piece in pieces {
        if piece.segs.is_empty() {
            continue;
        }
        let start = piece.segs[0].start();
        let end = piece.segs[piece.segs.len() - 1].end();
        if piece.closed || start.dist(end) <= JOINED {
            contours.push((piece.segs.clone(), true));
        } else {
            open_pieces.push(piece);
        }
    }

    if open_pieces.is_empty() {
        return contours;
    }

    // Table de nœuds déterministe (grille BTreeMap au pas `JOINED`).
    let mut reps: Vec<P> = Vec::new();
    let mut cells: BTreeMap<(i64, i64), Vec<usize>> = BTreeMap::new();
    let mut node_of = |p: P| -> usize {
        let kx = (p.x / JOINED).floor() as i64;
        let ky = (p.y / JOINED).floor() as i64;
        for dx in -1..=1 {
            for dy in -1..=1 {
                if let Some(list) = cells.get(&(kx + dx, ky + dy)) {
                    if let Some(&idx) = list.iter().find(|&&n| reps[n].dist(p) <= JOINED) {
                        return idx;
                    }
                }
            }
        }
        let idx = reps.len();
        reps.push(p);
        cells.entry((kx, ky)).or_default().push(idx);
        idx
    };

    let ends: Vec<(usize, usize)> = open_pieces
        .iter()
        .map(|p| {
            (
                node_of(p.segs[0].start()),
                node_of(p.segs[p.segs.len() - 1].end()),
            )
        })
        .collect();

    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); reps.len()];
    for (i, &(a, b)) in ends.iter().enumerate() {
        adj[a].push(i);
        adj[b].push(i);
    }

    let mut used = vec![false; open_pieces.len()];
    let walk = |start_node: usize, first_piece: usize, used: &mut [bool]| -> (Vec<Seg>, bool) {
        let mut segs = Vec::new();
        let mut cur_node = start_node;
        let mut piece_idx = first_piece;
        loop {
            used[piece_idx] = true;
            let (a, b) = ends[piece_idx];
            let next_node = if a == cur_node {
                segs.extend(open_pieces[piece_idx].segs.iter().copied());
                b
            } else {
                segs.extend(open_pieces[piece_idx].segs.iter().rev().map(Seg::reversed));
                a
            };
            cur_node = next_node;
            if cur_node == start_node {
                return (segs, true);
            }
            if adj[cur_node].len() != 2 {
                return (segs, false);
            }
            match adj[cur_node].iter().find(|&&j| !used[j]) {
                Some(&j) => piece_idx = j,
                None => return (segs, false),
            }
        }
    };

    // 1. Chaînes ouvertes partant des nœuds de degré != 2 (extrémités libres ou jonctions).
    for (n, around) in adj.iter().enumerate() {
        if around.len() == 2 {
            continue;
        }
        for &i in around {
            if !used[i] {
                contours.push(walk(n, i, &mut used));
            }
        }
    }

    // 2. Boucles fermées restantes (tous les nœuds de degré 2).
    for i in 0..open_pieces.len() {
        if !used[i] {
            contours.push(walk(ends[i].0, i, &mut used));
        }
    }

    contours
}

fn push_distinct(pts: &mut Vec<P>, p: P) {
    if pts.last().is_none_or(|&prev| prev.dist(p) > COINCIDENT_EPS) {
        pts.push(p);
    }
}

/// Aplatit un contour de segments exacts à `TOOLPATH_TOL` près.
/// Pour un contour fermé, retourne les sommets uniques (sans répéter le premier à la fin).
/// Un écart de chaînage inférieur ou égal à `JOINED` entre deux segments consécutifs
/// est fusionné pour éviter les micro-segments parasites avant la compensation drag-knife.
fn flatten_contour(segs: &[Seg], closed: bool) -> Vec<P> {
    let mut pts: Vec<P> = Vec::new();
    for seg in segs {
        let mut seg_pts = Vec::new();
        seg.points(TOOLPATH_TOL, &mut seg_pts);
        for (idx, p) in seg_pts.into_iter().enumerate() {
            if idx == 0 {
                if let Some(&prev) = pts.last() {
                    if prev.dist(p) <= JOINED {
                        continue;
                    }
                }
            }
            push_distinct(&mut pts, p);
        }
    }
    if closed && pts.len() > 1 && pts[0].dist(*pts.last().unwrap()) <= JOINED {
        pts.pop();
    }
    pts
}

fn point_in_bed(p: P, machine: &Machine) -> bool {
    p.x.is_finite()
        && p.y.is_finite()
        && p.x >= -BED_EPS
        && p.x <= machine.width + BED_EPS
        && p.y >= -BED_EPS
        && p.y <= machine.height + BED_EPS
}

fn bbox_in_bed(b: BBox, machine: &Machine) -> bool {
    b.x0.is_finite()
        && b.y0.is_finite()
        && b.x1.is_finite()
        && b.y1.is_finite()
        && b.x0 >= -BED_EPS
        && b.y0 >= -BED_EPS
        && b.x1 <= machine.width + BED_EPS
        && b.y1 <= machine.height + BED_EPS
}

fn signed_area(poly: &[P]) -> f64 {
    let n = poly.len();
    if n < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        sum += a.x * b.y - b.x * a.y;
    }
    0.5 * sum
}

/// Teste si le contour `inner` est contenu dans le contour fermé `outer`.
fn contour_inside(inner: &Contour, outer: &Contour) -> bool {
    if inner.bbox.x0 < outer.bbox.x0 - BED_EPS
        || inner.bbox.x1 > outer.bbox.x1 + BED_EPS
        || inner.bbox.y0 < outer.bbox.y0 - BED_EPS
        || inner.bbox.y1 > outer.bbox.y1 + BED_EPS
    {
        return false;
    }
    if inner.closed && inner.area >= outer.area - 1e-9 {
        return false;
    }
    // Choisit un point test qui ne tombe pas exactement sur un bord de `outer` :
    // d'abord parmi les sommets, sinon parmi les milieux de toutes les arêtes.
    let test_pt = inner
        .verts
        .iter()
        .copied()
        .find(|&p| !point_on_polygon_edge(p, &outer.verts))
        .or_else(|| {
            let edge_count = if inner.closed {
                inner.verts.len()
            } else {
                inner.verts.len().saturating_sub(1)
            };
            (0..edge_count).find_map(|i| {
                let a = inner.verts[i];
                let b = inner.verts[(i + 1) % inner.verts.len()];
                let mid = a.lerp(b, 0.5);
                (!point_on_polygon_edge(mid, &outer.verts)).then_some(mid)
            })
        });
    match test_pt {
        Some(p) => point_in_polygon(p, &outer.verts),
        None => false,
    }
}

fn point_on_polygon_edge(p: P, poly: &[P]) -> bool {
    let n = poly.len();
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let (closest, _) = Seg::Line { a, b }.closest(p);
        if closest.dist(p) <= 1e-9 {
            return true;
        }
    }
    false
}

/// Lancer de rayon horizontal (intervalle semi-ouvert en Y) sur un polygone fermé.
fn point_in_polygon(p: P, poly: &[P]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let a = poly[i];
        let b = poly[j];
        if (a.y > p.y) != (b.y > p.y) {
            let x_int = a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y);
            if p.x < x_int {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

/// Point d'entrée optimal sur `contour` depuis `cursor` : `(distance, start_idx, reverse)`.
fn best_entry(contour: &Contour, cursor: P) -> (f64, usize, bool) {
    if contour.closed {
        let mut best_idx = 0usize;
        let mut best_dist = cursor.dist(contour.verts[0]);
        for (idx, &v) in contour.verts.iter().enumerate().skip(1) {
            let d = cursor.dist(v);
            if d < best_dist {
                best_dist = d;
                best_idx = idx;
            }
        }
        (best_dist, best_idx, false)
    } else {
        let d_start = cursor.dist(contour.verts[0]);
        let d_end = cursor.dist(*contour.verts.last().unwrap());
        if d_end < d_start {
            (d_end, contour.verts.len() - 1, true)
        } else {
            (d_start, 0, false)
        }
    }
}

/// Réoriente les sommets selon le point d'entrée choisi.
fn orient_contour(verts: &[P], closed: bool, start_idx: usize, reverse: bool) -> Vec<P> {
    if closed {
        let mut out = Vec::with_capacity(verts.len());
        out.extend_from_slice(&verts[start_idx..]);
        out.extend_from_slice(&verts[..start_idx]);
        out
    } else if reverse {
        verts.iter().rev().copied().collect()
    } else {
        verts.to_vec()
    }
}

/// Construit la polyligne explicite d'une passe (fermeture + sur-coupe `overcut_mm`
/// en prolongement du début sur les contours fermés).
fn build_pass_polyline(oriented: &[P], closed: bool, overcut_mm: f64) -> Vec<P> {
    if !closed || oriented.len() < 2 {
        return oriented.to_vec();
    }
    let n = oriented.len();
    let mut pts = Vec::with_capacity(n + 2);
    pts.extend_from_slice(oriented);
    pts.push(oriented[0]);

    if overcut_mm > COINCIDENT_EPS {
        let perimeter: f64 = (0..n)
            .map(|i| oriented[i].dist(oriented[(i + 1) % n]))
            .sum();
        if perimeter > COINCIDENT_EPS {
            let mut rem = overcut_mm;
            let mut edge = 0usize;
            while rem > COINCIDENT_EPS {
                let a = oriented[edge];
                let b = oriented[(edge + 1) % n];
                let seg_len = a.dist(b);
                if seg_len <= COINCIDENT_EPS {
                    edge = (edge + 1) % n;
                    continue;
                }
                if rem <= seg_len + COINCIDENT_EPS {
                    let t = (rem / seg_len).clamp(0.0, 1.0);
                    let target = a.lerp(b, t);
                    if pts.last().unwrap().dist(target) > COINCIDENT_EPS {
                        pts.push(target);
                    }
                    break;
                }
                pts.push(b);
                rem -= seg_len;
                edge = (edge + 1) % n;
            }
        }
    }
    pts
}

/// Compensation logicielle de déport de lame (*drag-knife*).
///
/// Pour une lame pivotante de déport `offset` (mm), la pointe suit le porte-lame
/// à distance `offset` derrière la direction de déplacement. Chaque segment `a -> b`
/// de direction unitaire `u` est donc prolongé jusqu'à `b + offset * u`, et chaque
/// changement d'angle en `b` reçoit un arc de pivot de rayon `offset` centré en `b`
/// (aplati à `TOOLPATH_TOL` près) pour réaligner la lame sur le segment suivant.
fn apply_drag_knife_offset(poly: &[P], offset: f64) -> Vec<P> {
    // Filtrer les micro-segments dégénérés avant calcul des tangentes.
    let mut clean: Vec<P> = Vec::with_capacity(poly.len());
    for &p in poly {
        push_distinct(&mut clean, p);
    }
    if clean.len() < 2 {
        return clean;
    }

    let seg_count = clean.len() - 1;
    let dirs: Vec<P> = (0..seg_count)
        .map(|k| {
            let v = clean[k + 1] - clean[k];
            let l = v.len();
            P::new(v.x / l, v.y / l)
        })
        .collect();

    let mut out: Vec<P> = Vec::with_capacity(clean.len() * 2);
    out.push(clean[0] + dirs[0] * offset);
    out.push(clean[1] + dirs[0] * offset);

    for k in 1..seg_count {
        let corner = clean[k];
        let u = dirs[k - 1];
        let v = dirs[k];
        let cross = u.x * v.y - u.y * v.x;
        let dot = u.x * v.x + u.y * v.y;
        let d_angle = cross.atan2(dot);

        if d_angle.abs() > 1e-3 {
            let a0 = u.angle();
            let steps = arc_steps(offset, d_angle, TOOLPATH_TOL).max(1);
            for s in 1..=steps {
                let pt = polar(corner, offset, a0 + d_angle * (s as f64 / steps as f64));
                push_distinct(&mut out, pt);
            }
        } else {
            let pt = corner + v * offset;
            push_distinct(&mut out, pt);
        }

        let end = clean[k + 1] + v * offset;
        push_distinct(&mut out, end);
    }

    out
}

fn polyline_length(pts: &[P]) -> f64 {
    pts.windows(2).map(|w| w[0].dist(w[1])).sum()
}

fn estimate_duration_seconds(
    cut_length_mm: f64,
    travel_length_mm: f64,
    lifts: usize,
    machine: &Machine,
    params: &CutParams,
) -> f64 {
    let (cut_mm_s, travel_mm_s) = match machine.capabilities.dialect {
        Dialect::GpglSilhouette => ((params.speed as f64) * 10.0, 150.0),
        Dialect::GpglGraphtec => ((params.speed as f64) * 10.0, 400.0),
    };
    const LIFT_SECONDS: f64 = 0.25;
    cut_length_mm / cut_mm_s + travel_length_mm / travel_mm_s + (lifts as f64) * LIFT_SECONDS
}
