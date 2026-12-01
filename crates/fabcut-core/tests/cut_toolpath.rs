//! Tests des paramètres de coupe, des invariants géométriques du parcours
//! d'outil et de l'encodage GPGL (R-003).

use fabcut_core::cut::{default_params, presets_for, CutError, CutParams, OffsetMode};
use fabcut_core::drawing::{Kind, Piece};
use fabcut_core::geom::{Affine, Seg, P};
use fabcut_core::gpgl::{encode, encode_test_cut, test_cut_toolpath, AxisMapping};
use fabcut_core::machine::{default_machine, machine_with_defaults, Dialect, Machine, MACHINES};
use fabcut_core::toolpath::{generate, ToolpathError, ToolpathWarning, TOOLPATH_TOL};
use std::f64::consts::TAU;

fn closed_square(x0: f64, y0: f64, size: f64) -> Piece {
    let x1 = x0 + size;
    let y1 = y0 + size;
    Piece {
        kind: Kind::Rect,
        segs: vec![
            Seg::Line {
                a: P::new(x0, y0),
                b: P::new(x1, y0),
            },
            Seg::Line {
                a: P::new(x1, y0),
                b: P::new(x1, y1),
            },
            Seg::Line {
                a: P::new(x1, y1),
                b: P::new(x0, y1),
            },
            Seg::Line {
                a: P::new(x0, y1),
                b: P::new(x0, y0),
            },
        ],
        closed: true,
        construction: false,
    }
}

/// Un carré représenté comme 4 entités `LINE` indépendantes (cas typique d'un DXF),
/// dans un ordre et des orientations mélangés.
fn dxf_four_lines_square(x0: f64, y0: f64, size: f64) -> Vec<Piece> {
    let x1 = x0 + size;
    let y1 = y0 + size;
    let line = |a: P, b: P| Piece {
        kind: Kind::Line,
        segs: vec![Seg::Line { a, b }],
        closed: false,
        construction: false,
    };
    vec![
        line(P::new(x1, y1), P::new(x0, y1)), // haut (inversé)
        line(P::new(x0, y0), P::new(x1, y0)), // bas
        line(P::new(x0, y0), P::new(x0, y1)), // gauche (inversé)
        line(P::new(x1, y0), P::new(x1, y1)), // droite
    ]
}

fn parse_gpgl_move_draw_coords(preview_lines: &[String]) -> Vec<(i64, i64)> {
    let mut coords = Vec::new();
    for line in preview_lines {
        let body = line.strip_suffix("<ETX>").unwrap_or(line);
        if let Some(rest) = body.strip_prefix('M').or_else(|| body.strip_prefix('D')) {
            let nums: Vec<i64> = rest
                .split(',')
                .map(|s| s.parse::<i64>().expect("entier GPGL valide"))
                .collect();
            assert_eq!(
                nums.len() % 2,
                0,
                "paires de coordonnées attendues : {line}"
            );
            for pair in nums.chunks_exact(2) {
                coords.push((pair[0], pair[1]));
            }
        }
    }
    coords
}

#[test]
fn all_cut_error_codes_and_machine_bounds() {
    assert_eq!(CutError::SpeedOutOfRange.code(), "cut.speed_out_of_range");
    assert_eq!(CutError::ForceOutOfRange.code(), "cut.force_out_of_range");
    assert_eq!(CutError::PassesOutOfRange.code(), "cut.passes_out_of_range");
    assert_eq!(
        CutError::BladeDepthOutOfRange.code(),
        "cut.blade_depth_out_of_range"
    );
    assert_eq!(CutError::OffsetOutOfRange.code(), "cut.offset_out_of_range");
    assert_eq!(
        CutError::OvercutOutOfRange.code(),
        "cut.overcut_out_of_range"
    );
    assert_eq!(CutError::ToolUnsupported.code(), "cut.tool_unsupported");

    // Sérialisation JSON attendue de OffsetMode.
    assert_eq!(
        serde_json::to_string(&OffsetMode::Hardware).unwrap(),
        "\"hardware\""
    );
    assert_eq!(
        serde_json::to_string(&OffsetMode::Software).unwrap(),
        "\"software\""
    );
    assert_eq!(
        serde_json::to_string(&OffsetMode::None).unwrap(),
        "\"none\""
    );

    let cameo = default_machine();
    let fc86 = machine_with_defaults("graphtec-fc8600-60").unwrap();
    let fc90 = machine_with_defaults("graphtec-fc9000-75").unwrap();

    // Vitesse 11 : refusée Cameo 3 (1..=10), acceptée FC8600-60 (1..=30).
    let mut p_cameo = default_params(&cameo);
    p_cameo.speed = 11;
    assert_eq!(p_cameo.validate(&cameo), Err(CutError::SpeedOutOfRange));
    p_cameo.speed = 0;
    assert_eq!(p_cameo.validate(&cameo), Err(CutError::SpeedOutOfRange));

    let mut p_fc86 = default_params(&fc86);
    p_fc86.speed = 11;
    assert!(p_fc86.validate(&fc86).is_ok());
    p_fc86.speed = 31;
    assert_eq!(p_fc86.validate(&fc86), Err(CutError::SpeedOutOfRange));

    // Force 40 : refusée Cameo 3 (1..=33), acceptée FC9000-75 (1..=48).
    let mut p_cameo = default_params(&cameo);
    p_cameo.force = 40;
    assert_eq!(p_cameo.validate(&cameo), Err(CutError::ForceOutOfRange));
    p_cameo.force = 0;
    assert_eq!(p_cameo.validate(&cameo), Err(CutError::ForceOutOfRange));

    let mut p_fc90 = default_params(&fc90);
    p_fc90.force = 40;
    assert!(p_fc90.validate(&fc90).is_ok());
    p_fc90.force = 49;
    assert_eq!(p_fc90.validate(&fc90), Err(CutError::ForceOutOfRange));

    // Passes : 0 et 6 refusées sur les 3 machines.
    for m in [&cameo, &fc86, &fc90] {
        for bad_passes in [0u8, 6u8] {
            let mut p = default_params(m);
            p.passes = bad_passes;
            assert_eq!(p.validate(m), Err(CutError::PassesOutOfRange));
        }
    }

    // Profondeur de lame : requise dans 0..=10 sur Cameo 3, interdite (doit être None) sur Graphtec.
    let mut p_cameo = default_params(&cameo);
    p_cameo.blade_depth = Some(0);
    assert!(p_cameo.validate(&cameo).is_ok());
    p_cameo.blade_depth = Some(10);
    assert!(p_cameo.validate(&cameo).is_ok());
    p_cameo.blade_depth = None;
    assert_eq!(
        p_cameo.validate(&cameo),
        Err(CutError::BladeDepthOutOfRange)
    );
    p_cameo.blade_depth = Some(11);
    assert_eq!(
        p_cameo.validate(&cameo),
        Err(CutError::BladeDepthOutOfRange)
    );

    for m in [&fc86, &fc90] {
        let mut p = default_params(m);
        p.blade_depth = Some(1);
        assert_eq!(p.validate(m), Err(CutError::BladeDepthOutOfRange));
        p.blade_depth = Some(0);
        assert_eq!(p.validate(m), Err(CutError::BladeDepthOutOfRange));
    }

    // Outil : chariot 2 accepté sur Cameo 3, refusé sur Graphtec ; 0 et 3 refusés partout.
    let mut p_cameo = default_params(&cameo);
    p_cameo.tool = 2;
    assert!(p_cameo.validate(&cameo).is_ok());
    p_cameo.tool = 3;
    assert_eq!(p_cameo.validate(&cameo), Err(CutError::ToolUnsupported));
    p_cameo.tool = 0;
    assert_eq!(p_cameo.validate(&cameo), Err(CutError::ToolUnsupported));

    for m in [&fc86, &fc90] {
        let mut p = default_params(m);
        p.tool = 2;
        assert_eq!(p.validate(m), Err(CutError::ToolUnsupported));
    }

    // Flottants non finis et hors bornes pour overcut et blade_offset.
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.01, 2.01] {
        let mut p = default_params(&cameo);
        p.overcut_mm = bad;
        assert_eq!(p.validate(&cameo), Err(CutError::OvercutOutOfRange));
    }
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.01, 1.01] {
        let mut p = default_params(&cameo);
        p.blade_offset_mm = bad;
        assert_eq!(p.validate(&cameo), Err(CutError::OffsetOutOfRange));
    }
}

#[test]
fn all_material_presets_are_valid_for_every_machine() {
    let expected_ids = [
        "vinyl-standard",
        "htv-flex",
        "cardstock-light",
        "stencil-mask",
    ];
    for spec in MACHINES {
        let m = machine_with_defaults(spec.id).unwrap();
        let presets = presets_for(spec.id);
        let ids: Vec<&str> = presets.iter().map(|p| p.id).collect();
        assert_eq!(ids, expected_ids, "préréglages attendus pour {}", spec.id);
        for preset in &presets {
            assert_eq!(preset.machine_id, spec.id);
            assert!(
                preset.params.validate(&m).is_ok(),
                "préréglage {} invalide pour {}",
                preset.id,
                spec.id
            );
        }
        assert!(default_params(&m).validate(&m).is_ok());
    }
}

#[test]
fn annulus_cuts_inner_contour_before_outer_including_dxf_separate_lines() {
    let cameo = default_machine();
    let mut params = default_params(&cameo);
    params.overcut_mm = 0.0;

    // 1. Contours déjà fermés : carré 40 mm extérieur posé EN PREMIER, carré 10 mm intérieur EN SECOND.
    let pieces = [
        closed_square(10.0, 10.0, 40.0),
        closed_square(25.0, 25.0, 10.0),
    ];
    let tp = generate(&[(&pieces, Affine::IDENTITY)], &cameo, &params).unwrap();
    assert_eq!(tp.stats.contours, 2);
    assert_eq!(tp.paths.len(), 2);
    assert!(tp.paths[0].closed && tp.paths[1].closed);
    assert_eq!(
        tp.paths[0].depth, 1,
        "le carré intérieur doit avoir depth=1"
    );
    assert_eq!(
        tp.paths[1].depth, 0,
        "le carré extérieur doit avoir depth=0"
    );

    // 2. Même anneau construit uniquement avec 8 entités LINE séparées (comme un DXF).
    let mut dxf_pieces = dxf_four_lines_square(10.0, 10.0, 40.0);
    dxf_pieces.extend(dxf_four_lines_square(25.0, 25.0, 10.0));
    let tp_dxf = generate(&[(&dxf_pieces, Affine::IDENTITY)], &cameo, &params).unwrap();
    assert_eq!(tp_dxf.stats.contours, 2);
    assert_eq!(tp_dxf.paths.len(), 2);
    assert!(tp_dxf.paths[0].closed && tp_dxf.paths[1].closed);
    assert_eq!(tp_dxf.paths[0].depth, 1);
    assert_eq!(tp_dxf.paths[1].depth, 0);
    assert!(
        tp_dxf.warnings.is_empty(),
        "aucun avertissement attendu sur un anneau DXF fermé : {:?}",
        tp_dxf.warnings
    );
    // Vérifie que les points du premier trajet appartiennent bien au carré intérieur [25, 35].
    for pair in tp_dxf.paths[0].pts.chunks_exact(2) {
        assert!(
            (25.0 - 1e-6..=35.0 + 1e-6).contains(&pair[0])
                && (25.0 - 1e-6..=35.0 + 1e-6).contains(&pair[1]),
            "le premier contour coupé doit être le carré intérieur : {pair:?}"
        );
    }

    // 3. Trois niveaux d'imbrication : 60 mm > 30 mm > 10 mm -> coupé dans l'ordre depth 2, 1, 0.
    let nested = [
        closed_square(10.0, 10.0, 60.0),
        closed_square(25.0, 25.0, 30.0),
        closed_square(35.0, 35.0, 10.0),
    ];
    let tp_nested = generate(&[(&nested, Affine::IDENTITY)], &cameo, &params).unwrap();
    let depths: Vec<usize> = tp_nested.paths.iter().map(|p| p.depth).collect();
    assert_eq!(depths, vec![2, 1, 0]);
}

#[test]
fn square_10mm_cut_length_invariants() {
    let cameo = default_machine();
    let sq = [closed_square(20.0, 20.0, 10.0)];

    // 1 passe, overcut = 0 : 40,0 mm ± 0,05 mm.
    let mut p1 = default_params(&cameo);
    p1.passes = 1;
    p1.overcut_mm = 0.0;
    let tp1 = generate(&[(&sq, Affine::IDENTITY)], &cameo, &p1).unwrap();
    assert!(
        (tp1.stats.cut_length_mm - 40.0).abs() <= 0.05,
        "1 passe attendu 40.0 mm, obtenu {}",
        tp1.stats.cut_length_mm
    );
    assert_eq!(tp1.stats.lifts, 1);

    // 2 passes, overcut = 0 : 80,0 mm ± 0,05 mm, pas de levée entre les deux passes.
    let mut p2 = p1.clone();
    p2.passes = 2;
    let tp2 = generate(&[(&sq, Affine::IDENTITY)], &cameo, &p2).unwrap();
    assert!(
        (tp2.stats.cut_length_mm - 80.0).abs() <= 0.05,
        "2 passes attendu 80.0 mm, obtenu {}",
        tp2.stats.cut_length_mm
    );
    assert_eq!(tp2.paths.len(), 2);
    assert_eq!((tp2.paths[0].pass, tp2.paths[1].pass), (1, 2));
    assert_eq!(tp2.stats.lifts, 1);

    // 1 passe, overcut = 0,5 mm : 40,5 mm ± 0,05 mm.
    let mut p3 = p1.clone();
    p3.overcut_mm = 0.5;
    let tp3 = generate(&[(&sq, Affine::IDENTITY)], &cameo, &p3).unwrap();
    assert!(
        (tp3.stats.cut_length_mm - 40.5).abs() <= 0.05,
        "1 passe + overcut 0.5 attendu 40.5 mm, obtenu {}",
        tp3.stats.cut_length_mm
    );
}

#[test]
fn bounds_invariant_and_outside_bed_rejection() {
    let cameo = default_machine();
    let params = default_params(&cameo);

    // Dépassement à droite sur Cameo 3 (305 mm).
    let overflow_x = [closed_square(296.0, 10.0, 10.0)];
    let err = generate(&[(&overflow_x, Affine::IDENTITY)], &cameo, &params).unwrap_err();
    assert_eq!(err, ToolpathError::OutsideBed);
    assert_eq!(err.code(), "toolpath.outside_bed");

    // Coordonnée négative.
    let negative_y = [closed_square(10.0, -0.5, 10.0)];
    assert_eq!(
        generate(&[(&negative_y, Affine::IDENTITY)], &cameo, &params).unwrap_err(),
        ToolpathError::OutsideBed
    );

    // Arc dont le sommet dépasse le plateau même si les extrémités sont dedans.
    let bulging_arc = [Piece {
        kind: Kind::Arc,
        segs: vec![Seg::Arc {
            c: P::new(100.0, 300.0),
            r: 10.0,
            a0: 0.0,
            sweep: std::f64::consts::PI,
        }],
        closed: false,
        construction: false,
    }];
    assert_eq!(
        generate(&[(&bulging_arc, Affine::IDENTITY)], &cameo, &params).unwrap_err(),
        ToolpathError::OutsideBed
    );

    // Déport logiciel poussant un carré collé au bord x=0 en dehors du plateau -> OutsideBed.
    let flush_edge = [closed_square(0.0, 10.0, 10.0)];
    let mut soft = default_params(&cameo);
    soft.offset_mode = OffsetMode::Software;
    soft.blade_offset_mm = 0.25;
    assert_eq!(
        generate(&[(&flush_edge, Affine::IDENTITY)], &cameo, &soft).unwrap_err(),
        ToolpathError::OutsideBed
    );
}

#[test]
fn empty_and_warnings_open_tiny_and_construction() {
    let cameo = default_machine();
    let params = default_params(&cameo);

    // Aucun dessin.
    let err = generate(&[], &cameo, &params).unwrap_err();
    assert_eq!(err, ToolpathError::Empty);
    assert_eq!(err.code(), "toolpath.empty");

    // Uniquement des traits de construction.
    let mut mark = closed_square(10.0, 10.0, 20.0);
    mark.construction = true;
    assert_eq!(
        generate(&[(&[mark.clone()], Affine::IDENTITY)], &cameo, &params).unwrap_err(),
        ToolpathError::Empty
    );

    // Dessin mixte : 1 carré coupé, 1 trait de construction, 1 segment ouvert minuscule (0,05 mm).
    let tiny_open = Piece {
        kind: Kind::Line,
        segs: vec![Seg::Line {
            a: P::new(50.0, 50.0),
            b: P::new(50.05, 50.0),
        }],
        closed: false,
        construction: false,
    };
    let pieces = [closed_square(10.0, 10.0, 20.0), mark, tiny_open];
    let tp = generate(&[(&pieces, Affine::IDENTITY)], &cameo, &params).unwrap();
    assert_eq!(tp.stats.contours, 2);
    assert!(tp
        .warnings
        .contains(&ToolpathWarning::OpenContours { count: 1 }));
    assert!(tp
        .warnings
        .contains(&ToolpathWarning::TinySegments { count: 1 }));
    assert!(tp
        .warnings
        .contains(&ToolpathWarning::SkippedConstruction { count: 1 }));
}

#[test]
fn software_drag_knife_offset_produces_valid_compensated_path() {
    let cameo = default_machine();
    let mut params = default_params(&cameo);
    params.overcut_mm = 0.0;
    params.offset_mode = OffsetMode::Software;
    params.blade_offset_mm = 0.25;

    let sq = [closed_square(20.0, 20.0, 10.0)];
    let tp = generate(&[(&sq, Affine::IDENTITY)], &cameo, &params).unwrap();
    assert_eq!(tp.paths.len(), 1);
    assert!(
        tp.stats.cut_length_mm > 40.0,
        "les pivots drag-knife doivent allonger le trajet : {}",
        tp.stats.cut_length_mm
    );

    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for pair in tp.paths[0].pts.chunks_exact(2) {
        min_x = min_x.min(pair[0]);
        max_x = max_x.max(pair[0]);
        min_y = min_y.min(pair[1]);
        max_y = max_y.max(pair[1]);
    }
    // Le déport de 0,25 mm dépasse les bords nominaux [20, 30] de 0,25 mm sans les franchir davantage.
    assert!((min_x - 19.75).abs() < 1e-6);
    assert!((max_x - 30.25).abs() < 1e-6);
    assert!((min_y - 19.75).abs() < 1e-6);
    assert!((max_y - 30.25).abs() < 1e-6);
}

#[test]
fn strict_determinism_same_gpgl_bytes() {
    let circle = Piece {
        kind: Kind::Circle,
        segs: vec![Seg::Arc {
            c: P::new(80.0, 80.0),
            r: 15.0,
            a0: 0.0,
            sweep: TAU,
        }],
        closed: true,
        construction: false,
    };
    let pieces = [
        closed_square(10.0, 10.0, 40.0),
        closed_square(20.0, 20.0, 10.0),
        circle,
    ];

    for id in [
        "silhouette-cameo-3",
        "graphtec-fc8600-60",
        "graphtec-fc9000-75",
    ] {
        let m = machine_with_defaults(id).unwrap();
        let params = default_params(&m);
        let tp_a = generate(&[(&pieces, Affine::IDENTITY)], &m, &params).unwrap();
        let tp_b = generate(&[(&pieces, Affine::IDENTITY)], &m, &params).unwrap();
        assert_eq!(tp_a, tp_b);

        let gpgl_a = encode(&tp_a, &m, &params, None).unwrap();
        let gpgl_b = encode(&tp_b, &m, &params, None).unwrap();
        assert_eq!(gpgl_a, gpgl_b);
        assert_eq!(gpgl_a.bytes, gpgl_b.bytes);
    }
}

#[test]
fn gpgl_silhouette_dialect_header_quantization_and_chunking() {
    let cameo = default_machine();
    let params = CutParams {
        speed: 5,
        force: 12,
        passes: 1,
        overcut_mm: 0.0,
        blade_offset_mm: 0.25,
        offset_mode: OffsetMode::Hardware,
        blade_depth: Some(3),
        tool: 2,
    };
    // Segment simple (10, 20) -> (30, 20) pour vérifier exactement la quantification 20 pas/mm.
    let seg = [Piece {
        kind: Kind::Line,
        segs: vec![Seg::Line {
            a: P::new(10.0, 20.0),
            b: P::new(30.0, 20.0),
        }],
        closed: false,
        construction: false,
    }];
    let tp = generate(&[(&seg, Affine::IDENTITY)], &cameo, &params).unwrap();
    let out = encode(&tp, &cameo, &params, None).unwrap();

    assert_eq!(out.dialect, Dialect::GpglSilhouette);
    assert_eq!(
        out.axis_mapping,
        AxisMapping::default_for(Dialect::GpglSilhouette)
    );
    assert_eq!(out.byte_count, out.bytes.len());
    assert_eq!(out.command_count, out.preview_lines.len());
    assert!(out.bytes.starts_with(b"\x1b\x04FN0\x03"));
    assert!(out.bytes.ends_with(b"H\x03"));

    // Cameo 3 : swap_axes=true, invert_y=true sur 305×305 mm -> max=(6100, 6100).
    // (10, 20) -> a = (305 - 20) * 20 = 5700, b = 10 * 20 = 200.
    // (30, 20) -> a = 5700, b = 600.
    assert_eq!(
        out.preview_lines,
        vec![
            "<ESC><EOT>",
            "FN0<ETX>",
            "\\0,0<ETX>",
            "Z6100,6100<ETX>",
            "J2<ETX>",
            "!5<ETX>",
            "FX12<ETX>",
            "FC18<ETX>",
            "TF3<ETX>",
            "M5700,200<ETX>",
            "D5700,600<ETX>",
            "H<ETX>",
        ]
    );

    // Profondeur 0 et mode None : pas de TF, FC0 émis.
    let params_no_tf = CutParams {
        blade_depth: Some(0),
        offset_mode: OffsetMode::None,
        ..params
    };
    let out_no_tf = encode(&tp, &cameo, &params_no_tf, None).unwrap();
    assert!(out_no_tf.preview_lines.iter().any(|l| l == "FC0<ETX>"));
    assert!(!out_no_tf.preview_lines.iter().any(|l| l.starts_with("TF")));

    // Grand cercle (rayon 100 mm, tolérance TOOLPATH_TOL = 0,05 mm -> > 50 cordes) :
    // vérifie le découpage des commandes D en blocs de 50 points max.
    assert_eq!(TOOLPATH_TOL, 0.05);
    let big_circle = [Piece {
        kind: Kind::Circle,
        segs: vec![Seg::Arc {
            c: P::new(150.0, 150.0),
            r: 100.0,
            a0: 0.0,
            sweep: TAU,
        }],
        closed: true,
        construction: false,
    }];
    let tp_circle = generate(&[(&big_circle, Affine::IDENTITY)], &cameo, &params_no_tf).unwrap();
    let out_circle = encode(&tp_circle, &cameo, &params_no_tf, None).unwrap();
    let draw_cmds: Vec<&String> = out_circle
        .preview_lines
        .iter()
        .filter(|l| l.starts_with('D'))
        .collect();
    assert!(
        draw_cmds.len() >= 2,
        "un grand cercle doit être découpé en plusieurs commandes D, trouvé {}",
        draw_cmds.len()
    );
    for cmd in draw_cmds {
        let body = cmd
            .strip_prefix('D')
            .unwrap()
            .strip_suffix("<ETX>")
            .unwrap();
        let pairs = body.split(',').count() / 2;
        assert!(pairs <= 50, "commande D trop longue : {pairs} points");
    }
}

#[test]
fn gpgl_graphtec_dialect_header_and_quantization() {
    let fc86 = machine_with_defaults("graphtec-fc8600-60").unwrap();
    let params = CutParams {
        speed: 15,
        force: 22,
        passes: 1,
        overcut_mm: 0.0,
        blade_offset_mm: 0.25,
        offset_mode: OffsetMode::Hardware,
        blade_depth: None,
        tool: 1,
    };
    let seg = [Piece {
        kind: Kind::Line,
        segs: vec![Seg::Line {
            a: P::new(10.0, 20.0),
            b: P::new(35.0, 45.0),
        }],
        closed: false,
        construction: false,
    }];
    let tp = generate(&[(&seg, Affine::IDENTITY)], &fc86, &params).unwrap();
    let out = encode(&tp, &fc86, &params, None).unwrap();

    assert_eq!(out.dialect, Dialect::GpglGraphtec);
    assert_eq!(
        out.axis_mapping,
        AxisMapping::default_for(Dialect::GpglGraphtec)
    );
    assert!(out.bytes.ends_with(b"H\x03"));
    // Graphtec FC8600-60 : swap_axes=true, invert_x=true, invert_y=false (610×600 mm).
    // (10, 20) -> a = 20 * 20 = 400, b = (610 - 10) * 20 = 12000.
    // (35, 45) -> a = 45 * 20 = 900, b = (610 - 35) * 20 = 11500.
    assert_eq!(
        out.preview_lines,
        vec![
            "H<ETX>",
            "J1<ETX>",
            "!15<ETX>",
            "TC1,150<ETX>",
            "TC3,22<ETX>",
            "TC5,0<ETX>",
            "FC18<ETX>",
            "M400,12000<ETX>",
            "D900,11500<ETX>",
            "H<ETX>",
        ]
    );

    // En mode Software, FC n'est pas émis sur Graphtec.
    let mut soft = params.clone();
    soft.offset_mode = OffsetMode::Software;
    let out_soft = encode(&tp, &fc86, &soft, None).unwrap();
    assert!(!out_soft.preview_lines.iter().any(|l| l.starts_with("FC")));
}

fn assert_all_gpgl_coords_within_bed(
    preview_lines: &[String],
    machine: &Machine,
    map: AxisMapping,
) {
    let step = machine.capabilities.step_mm;
    let (max_a_mm, max_b_mm) = if map.swap_axes {
        (machine.height, machine.width)
    } else {
        (machine.width, machine.height)
    };
    let max_a = (max_a_mm / step).round() as i64;
    let max_b = (max_b_mm / step).round() as i64;
    let coords = parse_gpgl_move_draw_coords(preview_lines);
    assert!(
        !coords.is_empty(),
        "des coordonnées M/D doivent être émises"
    );
    for (a, b) in coords {
        assert!(
            (0..=max_a).contains(&a) && (0..=max_b).contains(&b),
            "coordonnée GPGL ({a}, {b}) hors bornes [0..={max_a}]×[0..={max_b}] sur {}",
            machine.id
        );
    }
}

#[test]
fn test_cut_10x10_cuts_inscribed_triangle_before_outer_square() {
    for spec in MACHINES {
        let m = machine_with_defaults(spec.id).unwrap();
        let mut params = default_params(&m);
        params.overcut_mm = 0.0;

        let tp_only = test_cut_toolpath(&m, &params).unwrap();
        let (tp, gpgl) = encode_test_cut(&m, &params, None).unwrap();
        assert_eq!(tp_only, tp);

        assert_eq!(tp.stats.contours, 2);
        assert_eq!(tp.paths.len(), 2);
        assert!(tp.paths[0].closed && tp.paths[1].closed);
        assert_eq!(
            tp.paths[0].depth, 1,
            "triangle inscrit doit être coupé en premier sur {}",
            spec.id
        );
        assert_eq!(
            tp.paths[1].depth, 0,
            "carré extérieur 10×10 doit être coupé en second sur {}",
            spec.id
        );

        // Longueur exacte attendue : triangle (6 + 2*sqrt(45) ≈ 19.4164 mm) + carré (40.0 mm).
        let expected_len = 40.0 + 6.0 + 2.0 * 3.0_f64.hypot(6.0);
        assert!(
            (tp.stats.cut_length_mm - expected_len).abs() <= 0.05,
            "longueur motif test attendue {expected_len:.4}, obtenue {:.4}",
            tp.stats.cut_length_mm
        );

        assert!(gpgl.byte_count > 0);
        assert_all_gpgl_coords_within_bed(&gpgl.preview_lines, &m, gpgl.axis_mapping);
    }
}

#[test]
fn concave_u_shape_does_not_contain_square_in_its_notch() {
    use fabcut_core::drawing::{Kind, Piece};
    use fabcut_core::geom::{Affine, Seg, P};
    use fabcut_core::toolpath::generate;
    use fabcut_core::{cut::default_params, default_machine};

    // U concave dans [10..60] × [10..60] avec encoche ouverte [25..45] × [30..60].
    let u_pts = [
        P::new(10.0, 10.0),
        P::new(60.0, 10.0),
        P::new(60.0, 60.0),
        P::new(45.0, 60.0),
        P::new(45.0, 30.0),
        P::new(25.0, 30.0),
        P::new(25.0, 60.0),
        P::new(10.0, 60.0),
    ];
    let u_segs: Vec<Seg> = (0..u_pts.len())
        .map(|i| Seg::Line {
            a: u_pts[i],
            b: u_pts[(i + 1) % u_pts.len()],
        })
        .collect();
    let u_piece = Piece {
        kind: Kind::Polyline,
        segs: u_segs,
        closed: true,
        construction: false,
    };

    // Petit carré placé DANS l'encoche du U (dans la bbox du U mais à l'extérieur).
    let notch_pts = [
        P::new(30.0, 40.0),
        P::new(40.0, 40.0),
        P::new(40.0, 50.0),
        P::new(30.0, 50.0),
    ];
    let notch_segs: Vec<Seg> = (0..4)
        .map(|i| Seg::Line {
            a: notch_pts[i],
            b: notch_pts[(i + 1) % 4],
        })
        .collect();
    let notch_piece = Piece {
        kind: Kind::Rect,
        segs: notch_segs,
        closed: true,
        construction: false,
    };

    let machine = default_machine();
    let params = default_params(&machine);
    let pieces = [u_piece, notch_piece];
    let tp = generate(&[(&pieces, Affine::IDENTITY)], &machine, &params).unwrap();
    assert_eq!(tp.paths.len(), 2);
    assert!(
        tp.paths.iter().all(|p| p.depth == 0),
        "le carré dans l'encoche ne doit pas être considéré inclus : {:?}",
        tp.paths.iter().map(|p| p.depth).collect::<Vec<_>>()
    );
}

#[test]
fn overcut_larger_than_perimeter_and_chunked_draw_continuity() {
    use fabcut_core::drawing::{Kind, Piece};
    use fabcut_core::geom::{Affine, Seg, P};
    use fabcut_core::gpgl::encode;
    use fabcut_core::toolpath::generate;
    use fabcut_core::{cut::default_params, default_machine};

    let machine = default_machine();
    let mut params = default_params(&machine);
    params.overcut_mm = 2.0; // > périmètre de 0,8 mm du petit carré 0,2 × 0,2 mm

    let sq_pts = [
        P::new(20.0, 20.0),
        P::new(20.2, 20.0),
        P::new(20.2, 20.2),
        P::new(20.0, 20.2),
    ];
    let sq = Piece {
        kind: Kind::Rect,
        segs: (0..4)
            .map(|i| Seg::Line {
                a: sq_pts[i],
                b: sq_pts[(i + 1) % 4],
            })
            .collect(),
        closed: true,
        construction: false,
    };
    let tp = generate(&[(&[sq], Affine::IDENTITY)], &machine, &params).unwrap();
    assert!((tp.stats.cut_length_mm - 2.8).abs() < 0.05);

    // Un grand cercle génère > 50 points aplatis -> plusieurs commandes `D` consécutives sans `M` intercalé.
    let circle = Piece {
        kind: Kind::Circle,
        segs: vec![Seg::Arc {
            c: P::new(100.0, 100.0),
            r: 60.0,
            a0: 0.0,
            sweep: std::f64::consts::TAU,
        }],
        closed: true,
        construction: false,
    };
    params.overcut_mm = 0.0;
    let ctp = generate(&[(&[circle], Affine::IDENTITY)], &machine, &params).unwrap();
    let out = encode(&ctp, &machine, &params, None).unwrap();
    let draw_indices: Vec<usize> = out
        .preview_lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.starts_with('D'))
        .map(|(i, _)| i)
        .collect();
    assert!(
        draw_indices.len() >= 2,
        "plusieurs blocs D attendus pour un grand cercle"
    );
    for pair in draw_indices.windows(2) {
        assert_eq!(
            pair[1],
            pair[0] + 1,
            "aucune commande M ne doit séparer les blocs D d'un même trajet"
        );
    }
}
