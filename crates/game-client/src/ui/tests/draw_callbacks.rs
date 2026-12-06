use super::*;

#[test]
fn registered_draw_callbacks_emit_replaceable_retained_sprite_data() {
    let panel = window("Panel", WindowType::User, "", "", "DynamicPanel");
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();
    ui.load_layout(&layout(vec![panel]), &mut recorder);

    ui.register_draw_callback(
        "dynamicpanel",
        vec![DrawData {
            image: "MissingImage".to_owned(),
            color: ColorRgba::new(25, 50, 75, 255),
            border_color: ColorRgba::new(0, 0, 0, 0),
        }],
    );
    let batches = ui
        .build_sprite_batches(&MappedImageCollection::default())
        .expect("dynamic draw callback batch");
    assert_eq!(
        batches
            .iter()
            .map(|batch| batch.batch.quad_count())
            .sum::<usize>(),
        1
    );

    ui.register_draw_callback("DynamicPanel", Vec::new());
    let batches = ui
        .build_sprite_batches(&MappedImageCollection::default())
        .expect("replaced empty draw callback");
    assert!(batches.is_empty());
    assert!(ui.remove_draw_callback("DYNAMICPANEL"));
    assert!(!ui.remove_draw_callback("DynamicPanel"));
}
