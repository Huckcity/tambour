use tambour_model::*;

#[test]
fn document_round_trips_json() {
    let mut doc = TambourDocument::new("test_doc", "Test Patch");
    doc.objects.push(StitchObject {
        id: "obj_1".into(),
        name: "Circle Fill".into(),
        thread_id: "t_navy".into(),
        visible: true,
        locked: false,
        group: None,
        geometry: ObjectGeometry::Fill {
            outer: BezierPath::circle(Point::new(0.0, 0.0), 25.0),
            holes: vec![BezierPath::circle(Point::new(0.0, 0.0), 8.0)],
            pattern: FillPattern::TatamiStandard,
        },
        params: StitchParams::fill_default(45.0),
    });

    let json = doc.to_json_pretty().expect("serialize");
    let decoded = TambourDocument::from_json(&json).expect("deserialize");
    assert_eq!(doc, decoded);

    let flat = match &decoded.objects[0].geometry {
        ObjectGeometry::Fill { outer, .. } => outer.flatten(0.1),
        _ => unreachable!(),
    };
    assert_eq!(flat.len(), 1);
    assert!(flat[0].len() >= 16);
    let b = decoded.objects[0].geometry.approx_bounds();
    assert!((b.width() - 50.0).abs() < 0.5);
    assert!((b.height() - 50.0).abs() < 0.5);
}

#[test]
fn satin_rail_from_centerline_has_width() {
    let rail = SatinRail::from_centerline(&[Point::new(0.0, 0.0), Point::new(20.0, 0.0)], 4.0);
    let b = rail.bounds();
    assert!((b.width() - 20.0).abs() < 0.1);
    assert!((b.height() - 4.0).abs() < 0.1);
}

#[test]
fn format_extension_round_trip() {
    for fmt in [
        MachineFormat::Dst,
        MachineFormat::Pes,
        MachineFormat::Jef,
        MachineFormat::Exp,
        MachineFormat::Vp3,
        MachineFormat::Svg,
        MachineFormat::Png,
        MachineFormat::Pdf,
        MachineFormat::Tmb,
    ] {
        assert_eq!(MachineFormat::from_extension(fmt.extension()), Some(fmt));
    }
}
