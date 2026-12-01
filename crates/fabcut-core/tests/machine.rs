//! Tests du catalogue de machines et de la validation des surfaces (R-002).

use fabcut_core::geom::Affine;
use fabcut_core::import::parse;
use fabcut_core::place::{place, PlaceWarning};
use fabcut_core::{
    default_machine, machine_with_defaults, resolve_bed, BedConfig, Dialect, FeedEdge,
    MachineError, MACHINES,
};

#[test]
fn cameo3_supports_12x12_12x24_and_roll() {
    let m12 = resolve_bed(&BedConfig {
        machine_id: "silhouette-cameo-3".into(),
        media_id: "mat-12x12".into(),
        width: 305.0,
        height: 305.0,
    })
    .unwrap();
    assert_eq!((m12.width, m12.height), (305.0, 305.0));
    assert_eq!(m12.capabilities.dialect, Dialect::GpglSilhouette);
    assert_eq!(m12.feed_edge, FeedEdge::Top);
    assert_eq!(m12.capabilities.tools, 2);

    let m24 = resolve_bed(&BedConfig {
        machine_id: "silhouette-cameo-3".into(),
        media_id: "mat-12x24".into(),
        width: 305.0,
        height: 610.0,
    })
    .unwrap();
    assert_eq!((m24.width, m24.height), (305.0, 610.0));

    let roll = resolve_bed(&BedConfig {
        machine_id: "silhouette-cameo-3".into(),
        media_id: "roll".into(),
        width: 305.0,
        height: 2500.0,
    })
    .unwrap();
    assert_eq!((roll.width, roll.height), (305.0, 2500.0));
}

#[test]
fn graphtec_fc8600_and_fc9000_bounds_are_enforced() {
    let fc86 = resolve_bed(&BedConfig {
        machine_id: "graphtec-fc8600-60".into(),
        media_id: "roll".into(),
        width: 610.0,
        height: 1200.0,
    })
    .unwrap();
    assert_eq!((fc86.width, fc86.height), (610.0, 1200.0));
    assert_eq!(fc86.capabilities.dialect, Dialect::GpglGraphtec);
    assert_eq!(fc86.feed_edge, FeedEdge::Bottom);
    assert_eq!(fc86.capabilities.blade_depth, None);

    // 700 mm dépasse la largeur utile max de la FC8600-60 (610 mm).
    let err = resolve_bed(&BedConfig {
        machine_id: "graphtec-fc8600-60".into(),
        media_id: "roll".into(),
        width: 700.0,
        height: 600.0,
    })
    .unwrap_err();
    assert_eq!(err, MachineError::SizeOutOfRange);
    assert_eq!(err.code(), "machine.size_out_of_range");

    // 700 mm est accepté sur la FC9000-75 (jusqu'à 762 mm).
    let fc90 = resolve_bed(&BedConfig {
        machine_id: "graphtec-fc9000-75".into(),
        media_id: "roll".into(),
        width: 700.0,
        height: 600.0,
    })
    .unwrap();
    assert_eq!((fc90.width, fc90.height), (700.0, 600.0));

    // Au-delà de 762 mm : refusé.
    assert_eq!(
        resolve_bed(&BedConfig {
            machine_id: "graphtec-fc9000-75".into(),
            media_id: "roll".into(),
            width: 763.0,
            height: 600.0,
        })
        .unwrap_err(),
        MachineError::SizeOutOfRange
    );
}

#[test]
fn invalid_machine_media_or_dimensions_are_refused_with_stable_codes() {
    let unknown = resolve_bed(&BedConfig {
        machine_id: "inconnue".into(),
        media_id: "roll".into(),
        width: 300.0,
        height: 300.0,
    })
    .unwrap_err();
    assert_eq!(unknown.code(), "machine.unknown");

    let bad_media = resolve_bed(&BedConfig {
        machine_id: "graphtec-fc8600-60".into(),
        media_id: "mat-12x12".into(),
        width: 305.0,
        height: 305.0,
    })
    .unwrap_err();
    assert_eq!(bad_media.code(), "machine.media_unsupported");

    for bad in [0.0, -10.0, f64::NAN, f64::INFINITY] {
        let e = resolve_bed(&BedConfig {
            machine_id: "graphtec-fc8600-60".into(),
            media_id: "roll".into(),
            width: bad,
            height: 600.0,
        })
        .unwrap_err();
        assert_eq!(e, MachineError::SizeOutOfRange);
    }

    // Sur un tapis fixe 12×12", changer la dimension est refusé (aucune correction silencieuse).
    let fixed_err = resolve_bed(&BedConfig {
        machine_id: "silhouette-cameo-3".into(),
        media_id: "mat-12x12".into(),
        width: 305.0,
        height: 400.0,
    })
    .unwrap_err();
    assert_eq!(fixed_err, MachineError::SizeOutOfRange);
}

#[test]
fn drawing_400x200_overflows_cameo3_but_fits_graphtec() {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="400mm" height="200mm" viewBox="0 0 400 200"><rect x="0" y="0" width="400" height="200"/></svg>"#;
    let (_, parsed, _, _) = parse(svg, None).unwrap();
    // Placer le coin bas-gauche à l'origine (0, 0) : dans SVG Y est inversé en [-200, 0], donc +200 en Y.
    let m = Affine::translate(0.0, 200.0);

    let cameo = default_machine();
    let p_cameo = place(&parsed.pieces, m, &cameo);
    assert!(
        p_cameo
            .warnings
            .iter()
            .any(|w| matches!(w, PlaceWarning::Overflow { x, .. } if (*x - 95.0).abs() < 1e-6)),
        "débord attendu sur Cameo 3 : {:?}",
        p_cameo.warnings
    );

    for id in ["graphtec-fc8600-60", "graphtec-fc9000-75"] {
        let bed = machine_with_defaults(id).unwrap();
        let p = place(&parsed.pieces, m, &bed);
        assert!(
            p.warnings.is_empty(),
            "aucun débord attendu sur {id} : {:?}",
            p.warnings
        );
    }
}

#[test]
fn every_catalog_default_resolves_cleanly() {
    for spec in MACHINES {
        let m = machine_with_defaults(spec.id).unwrap();
        let resolved = resolve_bed(&m.config()).unwrap();
        assert_eq!(m, resolved);
    }
}
