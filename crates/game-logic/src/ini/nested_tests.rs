//! Tests for the nested-block reader and the `FXList`/`ObjectCreationList` tables.

use crate::ini::nested::{NestedError, parse_nested};
use crate::ini::tables::{
    fx_list::{FxListError, FxNuggetKind, parse_fx_lists},
    object_creation_list::{OclError, parse_object_creation_lists},
};
use crate::ini::value::FieldError;

#[test]
fn nested_reader_keeps_child_and_grandchild_blocks() {
    let blocks = parse_nested(
        "FXList FX_Test\n  Sound\n    Name = ExplosionSound\n  End\n  ParticleSystem\n    Name = Dust\n  End\nEnd\nFXList FX_Other\nEnd\n",
    )
    .unwrap();
    assert_eq!(blocks.len(), 2);
    assert_eq!(blocks[0].kind, "FXList");
    assert_eq!(blocks[0].name.as_deref(), Some("FX_Test"));
    assert_eq!(blocks[0].children.len(), 2);
    assert_eq!(blocks[0].children[0].kind, "Sound");
    assert_eq!(blocks[0].children[0].entries[0].values, ["ExplosionSound"]);
    assert_eq!(blocks[1].children, Vec::new());
}

#[test]
fn nested_reader_reports_unbalanced_end() {
    assert_eq!(
        parse_nested("End\n").unwrap_err(),
        NestedError::UnexpectedEnd { line: 1 }
    );
    assert_eq!(
        parse_nested("FXList FX_A\n  Sound\n  End\n").unwrap_err(),
        NestedError::UnexpectedEof { line: 1 }
    );
    assert!(matches!(
        parse_nested("FXList A B C\nEnd\n").unwrap_err(),
        NestedError::InvalidHeader { line: 1 }
    ));
}

#[test]
fn fx_list_nuggets_read_shared_fields() {
    let lists = parse_fx_lists(
        "FXList FX_Explosion\n  Sound\n    Name = ExplosionSound\n    BoneName = TURRET01\n    Count = 3\n    Delay = 0.25\n    AttachToObject = No\n    Probability = 2\n  End\n  Tracer\n    Name = TracerGreen\n    Length = 20\n  End\nEnd\n",
    )
    .unwrap();
    assert_eq!(lists.len(), 1);
    let list = &lists[0];
    assert_eq!(list.name, "FX_Explosion");
    assert_eq!(list.nuggets.len(), 2);

    let sound = &list.nuggets[0];
    assert_eq!(sound.kind, FxNuggetKind::Sound);
    assert_eq!(sound.name, "ExplosionSound");
    assert_eq!(sound.bone_name, "TURRET01");
    assert_eq!(sound.count, 3);
    assert_eq!(sound.delay, 0.25);
    assert!(!sound.attach_to_object);
    assert_eq!(sound.probability, 1.0, "probability clamps into 0..=1");

    let tracer = &list.nuggets[1];
    assert_eq!(tracer.kind, FxNuggetKind::Tracer);
    assert_eq!(tracer.count, 1, "upstream default count");
    assert!(tracer.attach_to_object, "upstream default");
    assert_eq!(
        tracer.entry("Length").map(|entry| entry.values.clone()),
        Some(vec!["20".to_owned()]),
        "untyped nugget fields stay available"
    );
}

#[test]
fn fx_list_reports_unknown_nuggets_and_bad_values() {
    assert_eq!(
        parse_fx_lists("FXList FX_Bad\n  Teleport\n  End\nEnd\n").unwrap_err(),
        FxListError::UnknownNugget {
            list: "FX_Bad".to_owned(),
            kind: "Teleport".to_owned(),
            line: 2,
        }
    );

    let error =
        parse_fx_lists("FXList FX_Bad\n  Sound\n    Count = lots\n  End\nEnd\n").unwrap_err();
    assert!(matches!(
        error,
        FxListError::Field {
            value: FieldError::Integer(_),
            ..
        }
    ));

    let nested = parse_fx_lists("FXList FX_Bad\n  Sound\n").unwrap_err();
    assert!(matches!(nested, FxListError::Nested(_)));
}

#[test]
fn object_creation_list_reads_shared_fields_and_keeps_children() {
    let lists = parse_object_creation_lists(
        "ObjectCreationList OCL_Debris\n  CreateObject\n    ObjectNames = DebrisChunk DebrisSlab\n    Count = 2\n    Offset = X:0 Y:0 Z:5\n    MinLifetime = 1000\n    MaxLifetime = 2000\n    PreserveLayer = No\n    Disposition = RANDOM\n  End\n  DeliverPayload\n    Offset = X:0 Y:0 Z:10\n    TransportPayload\n      TransportPod\n      End\n    End\n  End\nEnd\n",
    )
    .unwrap();
    let list = &lists[0];
    assert_eq!(list.name, "OCL_Debris");
    assert_eq!(list.nuggets.len(), 2);

    let create = &list.nuggets[0];
    assert_eq!(create.kind, "CreateObject");
    assert_eq!(create.object_names, ["DebrisChunk", "DebrisSlab"]);
    assert_eq!(create.count, 2);
    assert_eq!(create.offset, [0.0, 0.0, 5.0]);
    assert_eq!(create.min_lifetime_frames, 30);
    assert_eq!(create.max_lifetime_frames, 60);
    assert!(!create.preserve_layer);
    assert_eq!(
        create
            .entry("Disposition")
            .map(|entry| entry.values.clone()),
        Some(vec!["RANDOM".to_owned()])
    );

    let payload = &list.nuggets[1];
    assert_eq!(payload.kind, "DeliverPayload");
    assert_eq!(payload.offset, [0.0, 0.0, 10.0]);
    assert_eq!(payload.children.len(), 1);
    assert_eq!(payload.children[0].kind, "TransportPayload");
    assert!(payload.preserve_layer, "upstream default");
}

#[test]
fn object_creation_list_reports_bad_values() {
    let error = parse_object_creation_lists(
        "ObjectCreationList OCL_Bad\n  CreateObject\n    Offset = X:0 Y:0\n  End\nEnd\n",
    )
    .unwrap_err();
    assert!(matches!(
        error,
        OclError::Field {
            value: FieldError::Coordinate { expected: 3, .. },
            ..
        }
    ));
}
