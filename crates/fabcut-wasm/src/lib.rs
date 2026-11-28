//! Moteur FabCut pour l'interface : appelé depuis un Web Worker. Les
//! données passent en JSON. Les dessins posés sont gardés ici, chacun sous
//! un identifiant de géométrie que l'interface choisit : un nettoyage range
//! une nouvelle géométrie sous un nouvel identifiant, et l'ancienne reste
//! pour annuler.

use fabcut_core::clean::Options;
use fabcut_core::cut::{presets_for, CutParams};
use fabcut_core::drawing::Parsed;
use fabcut_core::geom::Affine;
use fabcut_core::gpgl::{encode, encode_test_cut, AxisMapping};
use fabcut_core::import::{analyze, parse, Format};
use fabcut_core::toolpath::generate;
use fabcut_core::{default_machine, resolve_bed, BedConfig, Machine, Source, Unit, MACHINES};
use serde::Deserialize;
use std::cell::RefCell;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

/// Une géométrie gardée, avec ce qu'il faut pour en refaire le rapport.
struct Stored {
    parsed: Parsed,
    format: Format,
    unit: Unit,
    detected: Unit,
    source: Source,
}

#[derive(Deserialize)]
struct PlacedItem {
    geo: u32,
    matrix: [f64; 6],
}

thread_local! {
    static GEOMETRIES: RefCell<HashMap<u32, Stored>> = RefCell::new(HashMap::new());
    static ACTIVE_MACHINE: RefCell<Machine> = RefCell::new(default_machine());
}

fn error(code: &str) -> String {
    serde_json::json!({ "error": code }).to_string()
}

fn active_machine() -> Machine {
    ACTIVE_MACHINE.with(|m| m.borrow().clone())
}

/// Réglages de nettoyage en JSON ; vide : pas de nettoyage.
fn options(json: &str) -> Option<Options> {
    (!json.is_empty())
        .then(|| serde_json::from_str(json).ok())
        .flatten()
}

fn parse_mapping(json: &str) -> Result<Option<AxisMapping>, &'static str> {
    if json.trim().is_empty() {
        return Ok(None);
    }
    serde_json::from_str::<AxisMapping>(json)
        .map(Some)
        .map_err(|_| "gpgl.invalid_mapping")
}

fn snaps(parsed: &Parsed) -> Vec<f64> {
    fabcut_core::place::snap_points(&parsed.pieces)
        .into_iter()
        .flat_map(|p| [p.x, p.y])
        .collect()
}

/// Version du moteur.
#[wasm_bindgen]
pub fn engine_version() -> String {
    fabcut_core::VERSION.to_string()
}

/// Catalogue complet des machines prises en charge, en JSON.
#[wasm_bindgen]
pub fn machines() -> String {
    serde_json::to_string(MACHINES).expect("catalogue machines sérialisable")
}

/// Machine active (surface et capacités), en JSON.
#[wasm_bindgen]
pub fn machine() -> String {
    serde_json::to_string(&active_machine()).expect("machine sérialisable")
}

/// Sélectionne et valide la machine et le support actifs (`BedConfig` JSON).
/// Rend la machine active en JSON, ou `{"error": "<code stable>"}`.
#[wasm_bindgen]
pub fn set_machine(config_json: &str) -> String {
    let Ok(cfg) = serde_json::from_str::<BedConfig>(config_json) else {
        return error("machine.invalid_config");
    };
    match resolve_bed(&cfg) {
        Ok(m) => {
            let out = serde_json::to_string(&m).expect("machine sérialisable");
            ACTIVE_MACHINE.with(|slot| *slot.borrow_mut() = m);
            out
        }
        Err(e) => error(e.code()),
    }
}

/// Préréglages matières pour la machine active, en JSON.
#[wasm_bindgen]
pub fn cut_presets() -> String {
    let bed = active_machine();
    serde_json::to_string(&presets_for(bed.id)).expect("préréglages sérialisables")
}

/// Génère le parcours d'outil et le flux GPGL pour les dessins posés.
/// `items_json`: `[{"geo": 1, "matrix": [a,b,c,d,e,f]}, ...]`.
/// `params_json`: `CutParams` JSON. `mapping_json`: `AxisMapping` JSON ou vide.
#[wasm_bindgen]
pub fn generate_toolpath(items_json: &str, params_json: &str, mapping_json: &str) -> String {
    let Ok(items) = serde_json::from_str::<Vec<PlacedItem>>(items_json) else {
        return error("toolpath.invalid_items");
    };
    let Ok(params) = serde_json::from_str::<CutParams>(params_json) else {
        return error("cut.invalid_params");
    };
    let mapping = match parse_mapping(mapping_json) {
        Ok(m) => m,
        Err(code) => return error(code),
    };
    let bed = active_machine();

    GEOMETRIES.with(|g| {
        let g = g.borrow();
        let mut refs = Vec::with_capacity(items.len());
        for item in &items {
            let Some(stored) = g.get(&item.geo) else {
                return error("place.unknown");
            };
            refs.push((stored.parsed.pieces.as_slice(), Affine(item.matrix)));
        }
        let tp = match generate(&refs, &bed, &params) {
            Ok(tp) => tp,
            Err(e) => return error(e.code()),
        };
        let gpgl = match encode(&tp, &bed, &params, mapping) {
            Ok(out) => out,
            Err(e) => return error(e.code()),
        };
        serde_json::json!({ "toolpath": tp, "gpgl": gpgl }).to_string()
    })
}

/// Génère le parcours et le flux GPGL du motif de test 10 × 10 mm.
#[wasm_bindgen]
pub fn generate_test_cut(params_json: &str, mapping_json: &str) -> String {
    let Ok(params) = serde_json::from_str::<CutParams>(params_json) else {
        return error("cut.invalid_params");
    };
    let mapping = match parse_mapping(mapping_json) {
        Ok(m) => m,
        Err(code) => return error(code),
    };
    let bed = active_machine();
    match encode_test_cut(&bed, &params, mapping) {
        Ok((tp, gpgl)) => serde_json::json!({ "toolpath": tp, "gpgl": gpgl }).to_string(),
        Err(e) => error(e.code()),
    }
}

/// L'état d'un dessin SVG ou DXF pour le dialogue d'import, en JSON. `unit`
/// vide : l'unité du fichier. `clean` : réglages de « Nettoyer à l'import »,
/// ou vide. Un refus donne `{"error": "<code stable>"}`.
#[wasm_bindgen]
pub fn inspect(text: &str, unit: &str, clean: &str) -> String {
    let unit = Unit::parse(unit);
    let bed = active_machine();
    match fabcut_core::import::import_with(text, unit, options(clean).as_ref(), &bed) {
        Ok(report) => serde_json::to_string(&report).expect("rapport sérialisable"),
        Err(e) => error(e.code()),
    }
}

/// Garde la géométrie d'origine d'un dessin importé sous `geo` (nettoyée
/// avec `clean` s'il n'est pas vide). Rend ses points d'accrochage
/// `{"snaps": [x, y, …]}` (mm), ou `{"error": "<code stable>"}`.
#[wasm_bindgen]
pub fn load(geo: u32, text: &str, unit: &str, clean: &str) -> String {
    let unit = Unit::parse(unit);
    match parse(text, unit) {
        Ok((format, mut parsed, detected, source)) => {
            if let Some(o) = options(clean) {
                parsed.pieces = fabcut_core::clean::clean(&parsed.pieces, &o, 1.0).0;
            }
            let out = serde_json::json!({ "snaps": snaps(&parsed) }).to_string();
            let stored = Stored {
                parsed,
                format,
                unit: unit.unwrap_or(detected),
                detected,
                source,
            };
            GEOMETRIES.with(|g| g.borrow_mut().insert(geo, stored));
            out
        }
        Err(e) => error(e.code()),
    }
}

/// La géométrie `geo` transformée par la matrice `[a, b, c, d, e, f]` : sa
/// boîte, ses dimensions et ses avertissements, en JSON.
#[wasm_bindgen]
pub fn place(geo: u32, m: &[f64]) -> String {
    let bed = active_machine();
    GEOMETRIES.with(|g| {
        let g = g.borrow();
        let (Some(s), [a, b, c, d, e, f]) = (g.get(&geo), m) else {
            return error("place.unknown");
        };
        let p = fabcut_core::place::place(&s.parsed.pieces, Affine([*a, *b, *c, *d, *e, *f]), &bed);
        serde_json::to_string(&p).expect("placement sérialisable")
    })
}

/// Ce que ferait le nettoyage de `geo` avec `opts` (JSON), à l'échelle `k`
/// (mm du plateau par mm d'origine) : comptes, bilan, défauts.
#[wasm_bindgen]
pub fn clean_preview(geo: u32, opts: &str, k: f64) -> String {
    let Some(o) = options(opts) else {
        return error("clean.options");
    };
    GEOMETRIES.with(|g| match g.borrow().get(&geo) {
        Some(s) => serde_json::to_string(&fabcut_core::clean::preview(&s.parsed.pieces, &o, k))
            .expect("aperçu sérialisable"),
        None => error("clean.unknown"),
    })
}

/// Nettoie `geo` et range le résultat sous `new_geo`, sans toucher à `geo`.
/// Rend `{"report", "snaps", "counts"}` du dessin nettoyé, en JSON.
#[wasm_bindgen]
pub fn clean_apply(geo: u32, opts: &str, k: f64, new_geo: u32) -> String {
    let Some(o) = options(opts) else {
        return error("clean.options");
    };
    let bed = active_machine();
    GEOMETRIES.with(|g| {
        let mut g = g.borrow_mut();
        let Some(s) = g.get(&geo) else {
            return error("clean.unknown");
        };
        let (pieces, counts, _) = fabcut_core::clean::clean(&s.parsed.pieces, &o, k);
        let parsed = Parsed {
            pieces,
            ignored: s.parsed.ignored.clone(),
        };
        let report = analyze(s.format, parsed.clone(), s.unit, s.detected, s.source, &bed);
        let out =
            serde_json::json!({ "report": report, "snaps": snaps(&parsed), "counts": counts })
                .to_string();
        let stored = Stored {
            parsed,
            format: s.format,
            unit: s.unit,
            detected: s.detected,
            source: s.source,
        };
        g.insert(new_geo, stored);
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CIRCLE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 10 10"><circle cx="5" cy="5" r="5"/></svg>"#;
    const OPEN_SQUARE: &str = "0\nSECTION\n2\nENTITIES\n0\nLINE\n10\n0\n20\n0\n11\n10\n21\n0\n0\nLINE\n10\n10\n20\n0\n11\n10\n21\n10\n0\nLINE\n10\n10\n20\n10\n11\n0\n21\n10\n0\nLINE\n10\n0\n20\n10\n11\n0\n21\n0.005\n0\nENDSEC\n0\nEOF\n";

    #[test]
    fn inspect_reports_or_refuses() {
        let ok: serde_json::Value = serde_json::from_str(&inspect(CIRCLE, "", "")).unwrap();
        assert_eq!(ok["unit"], "mm");
        assert_eq!(ok["counts"]["circle"], 1);
        assert!(ok.get("cleaned").is_none());
        let err: serde_json::Value = serde_json::from_str(&inspect("", "", "")).unwrap();
        assert_eq!(err["error"], "import.empty");
    }

    #[test]
    fn inspect_can_clean_at_import() {
        let opts = serde_json::to_string(&Options::default()).unwrap();
        let r: serde_json::Value = serde_json::from_str(&inspect(OPEN_SQUARE, "", &opts)).unwrap();
        assert_eq!(r["cleaned"]["joins"], 1);
        assert_eq!(r["closed"], 1);
        assert_eq!(r["open"], 0);
    }

    #[test]
    fn load_place_clean_keep_versions() {
        let snaps: serde_json::Value = serde_json::from_str(&load(7, CIRCLE, "", "")).unwrap();
        assert!(snaps["snaps"].as_array().unwrap().len() >= 2);
        let p: serde_json::Value =
            serde_json::from_str(&place(7, &[2.0, 0.0, 0.0, 2.0, 0.0, 0.0])).unwrap();
        assert!((p["width"].as_f64().unwrap() - 20.0).abs() < 1e-9);
        let err: serde_json::Value =
            serde_json::from_str(&place(8, &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0])).unwrap();
        assert_eq!(err["error"], "place.unknown");

        load(10, OPEN_SQUARE, "", "");
        let opts = serde_json::to_string(&Options::default()).unwrap();
        let pv: serde_json::Value = serde_json::from_str(&clean_preview(10, &opts, 1.0)).unwrap();
        assert_eq!(pv["counts"]["joins"], 1);
        let done: serde_json::Value =
            serde_json::from_str(&clean_apply(10, &opts, 1.0, 11)).unwrap();
        assert_eq!(done["report"]["closed"], 1);
        let old: serde_json::Value = serde_json::from_str(&clean_preview(10, &opts, 1.0)).unwrap();
        assert_eq!(old["counts"]["joins"], 1);
        let new: serde_json::Value = serde_json::from_str(&clean_preview(11, &opts, 1.0)).unwrap();
        assert_eq!(new["counts"]["joins"], 0);
    }

    #[test]
    fn machine_catalog_and_switching_work() {
        let list: serde_json::Value = serde_json::from_str(&machines()).unwrap();
        assert_eq!(list.as_array().unwrap().len(), 3);

        let cur: serde_json::Value = serde_json::from_str(&machine()).unwrap();
        assert_eq!(cur["id"], "silhouette-cameo-3");
        assert_eq!(cur["width"], 305.0);

        let switched: serde_json::Value = serde_json::from_str(&set_machine(
            r#"{"machine_id":"graphtec-fc8600-60","media_id":"roll","width":610,"height":800}"#,
        ))
        .unwrap();
        assert_eq!(switched["id"], "graphtec-fc8600-60");
        assert_eq!(switched["width"], 610.0);
        assert_eq!(switched["height"], 800.0);

        let bad: serde_json::Value = serde_json::from_str(&set_machine(
            r#"{"machine_id":"graphtec-fc8600-60","media_id":"roll","width":700,"height":800}"#,
        ))
        .unwrap();
        assert_eq!(bad["error"], "machine.size_out_of_range");
        let still: serde_json::Value = serde_json::from_str(&machine()).unwrap();
        assert_eq!(still["id"], "graphtec-fc8600-60");

        set_machine(
            r#"{"machine_id":"silhouette-cameo-3","media_id":"mat-12x12","width":305,"height":305}"#,
        );
    }

    #[test]
    fn presets_toolpath_and_test_cut_work_over_wasm_api() {
        set_machine(
            r#"{"machine_id":"silhouette-cameo-3","media_id":"mat-12x12","width":305,"height":305}"#,
        );
        let presets: serde_json::Value = serde_json::from_str(&cut_presets()).unwrap();
        assert_eq!(presets.as_array().unwrap().len(), 4);
        let params_json = serde_json::to_string(&presets[0]["params"]).unwrap();

        load(42, CIRCLE, "", "");
        // SVG Y est inversé en [-10, 0] -> translater en (20, 30) pour être dans le plateau.
        let items = r#"[{"geo":42,"matrix":[1,0,0,1,20,30]}]"#;
        let out: serde_json::Value =
            serde_json::from_str(&generate_toolpath(items, &params_json, "")).unwrap();
        assert!(out["toolpath"]["stats"]["cut_length_mm"].as_f64().unwrap() > 30.0);
        assert!(out["gpgl"]["byte_count"].as_u64().unwrap() > 20);

        let test_out: serde_json::Value =
            serde_json::from_str(&generate_test_cut(&params_json, "")).unwrap();
        assert_eq!(test_out["toolpath"]["paths"].as_array().unwrap().len(), 2);
        assert!(test_out["gpgl"]["byte_count"].as_u64().unwrap() > 20);
    }
}
