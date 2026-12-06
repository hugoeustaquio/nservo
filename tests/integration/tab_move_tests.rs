use nservo::core::{
    BrowserAction, CommandError, CompletionSources, TabModel, TabMoveTarget,
    complete_command_input, parse_command, resolve_drop_index,
};

fn urls(model: &TabModel) -> Vec<&str> {
    model.tabs().iter().map(|t| t.url.as_str()).collect()
}

fn sample_model() -> TabModel {
    let mut model = TabModel::new();
    model.add_tab("a", "A");
    model.add_tab("b", "B");
    model.add_tab("c", "C");
    model.add_tab("d", "D");
    model
}

#[test]
fn tabmove_commands_parse_all_forms_and_prefixes() {
    // Move left by 1.
    for cmd in [
        ":tabmove -",
        ":tabmove -1",
        ":-tabmove",
        ": -tabmove",
        ":- tabmove",
        ":-tabm",
        ":tabm -",
    ] {
        assert_eq!(
            parse_command(cmd),
            Ok(BrowserAction::MoveTab(TabMoveTarget::Relative(-1))),
            "failed for {cmd}"
        );
    }

    // Move right by 1.
    for cmd in [
        ":tabmove +",
        ":tabmove +1",
        ":+tabmove",
        ": +tabmove",
        ":+ tabmove",
        ":+tabm",
        ":tabm +",
    ] {
        assert_eq!(
            parse_command(cmd),
            Ok(BrowserAction::MoveTab(TabMoveTarget::Relative(1))),
            "failed for {cmd}"
        );
    }

    // Move by N left or right.
    assert_eq!(
        parse_command(":tabmove -3"),
        Ok(BrowserAction::MoveTab(TabMoveTarget::Relative(-3)))
    );
    assert_eq!(
        parse_command(":tabmove +4"),
        Ok(BrowserAction::MoveTab(TabMoveTarget::Relative(4)))
    );
    assert_eq!(
        parse_command(":-2tabmove"),
        Ok(BrowserAction::MoveTab(TabMoveTarget::Relative(-2)))
    );
    assert_eq!(
        parse_command(":+3 tabm"),
        Ok(BrowserAction::MoveTab(TabMoveTarget::Relative(3)))
    );

    // Move to beginning / after N-th tab.
    assert_eq!(
        parse_command(":tabmove 0"),
        Ok(BrowserAction::MoveTab(TabMoveTarget::After(0)))
    );
    assert_eq!(
        parse_command(":0tabmove"),
        Ok(BrowserAction::MoveTab(TabMoveTarget::After(0)))
    );
    assert_eq!(
        parse_command(":tabmove 1"),
        Ok(BrowserAction::MoveTab(TabMoveTarget::After(1)))
    );
    assert_eq!(
        parse_command(":2tabmove"),
        Ok(BrowserAction::MoveTab(TabMoveTarget::After(2)))
    );

    // Move to end (no args or $).
    for cmd in [":tabmove", ":tabm", ":tabmove $", ":$tabmove", ":$ tabm"] {
        assert_eq!(
            parse_command(cmd),
            Ok(BrowserAction::MoveTab(TabMoveTarget::End)),
            "failed for {cmd}"
        );
    }
}

#[test]
fn tabmove_rejects_invalid_arguments_without_affecting_other_unknown_commands() {
    for bad in [
        ":tabmove abc",
        ":tabmove --1",
        ":tabmove ++1",
        ":tabmove +-1",
        ":tabmove -+1",
        ":tabmove - 1",
        ":tabmove 1 2",
        ":+tabmove 1",
        ":-tabmove -",
        ":0tabmove $",
    ] {
        assert!(
            matches!(parse_command(bad), Err(CommandError::InvalidArgument(_))),
            "expected InvalidArgument for {bad}"
        );
    }

    assert_eq!(
        parse_command(":-unknown"),
        Err(CommandError::UnknownCommand("-unknown".to_string()))
    );
}

#[test]
fn tabmove_relative_and_endpoints_reorder_active_tab() {
    let mut model = sample_model();
    // Active is index 3 ("d"). Move left by 1 -> index 2.
    assert!(model.move_active_tab(TabMoveTarget::Relative(-1)));
    assert_eq!(urls(&model), vec!["a", "b", "d", "c"]);
    assert_eq!(model.active_index(), 2);

    // Move left by 10 -> clamps to 0.
    assert!(model.move_active_tab(TabMoveTarget::Relative(-10)));
    assert_eq!(urls(&model), vec!["d", "a", "b", "c"]);
    assert_eq!(model.active_index(), 0);

    // Moving further left is a no-op.
    assert!(!model.move_active_tab(TabMoveTarget::Relative(-1)));

    // Move right by 2 -> index 2.
    assert!(model.move_active_tab(TabMoveTarget::Relative(2)));
    assert_eq!(urls(&model), vec!["a", "b", "d", "c"]);
    assert_eq!(model.active_index(), 2);

    // Move to very beginning (`:tabmove 0`).
    assert!(model.move_active_tab(TabMoveTarget::After(0)));
    assert_eq!(urls(&model), vec!["d", "a", "b", "c"]);
    assert_eq!(model.active_index(), 0);

    // Move to very end (`:tabmove` / `:tabmove $`).
    assert!(model.move_active_tab(TabMoveTarget::End));
    assert_eq!(urls(&model), vec!["a", "b", "c", "d"]);
    assert_eq!(model.active_index(), 3);
    assert!(!model.move_active_tab(TabMoveTarget::End));
}

#[test]
fn tabmove_after_n_places_current_tab_after_nth_tab() {
    // From first slot (0), `:tabmove 1` places "a" in the second slot (index 1).
    let mut m1 = sample_model();
    m1.select_index(0);
    assert!(m1.move_active_tab(TabMoveTarget::After(1)));
    assert_eq!(urls(&m1), vec!["b", "a", "c", "d"]);
    assert_eq!(m1.active_index(), 1);

    // From fourth slot (3), `:tabmove 1` places "d" in the second slot (index 1).
    let mut m2 = sample_model();
    assert!(m2.move_active_tab(TabMoveTarget::After(1)));
    assert_eq!(urls(&m2), vec!["a", "d", "b", "c"]);
    assert_eq!(m2.active_index(), 1);

    // From second slot (1), `:tabmove 1` is already in the second slot (no-op).
    let mut m3 = sample_model();
    m3.select_index(1);
    assert!(!m3.move_active_tab(TabMoveTarget::After(1)));
    assert_eq!(urls(&m3), vec!["a", "b", "c", "d"]);
    assert_eq!(m3.active_index(), 1);

    // Beyond length clamps to last slot.
    assert!(m3.move_active_tab(TabMoveTarget::After(99)));
    assert_eq!(urls(&m3), vec!["a", "c", "d", "b"]);
    assert_eq!(m3.active_index(), 3);
}

#[test]
fn move_tab_preserves_active_tab_identity_for_mouse_reordering() {
    let mut model = sample_model();
    let active_id = model.select_index(1).unwrap(); // "b"

    // Drag inactive tab 0 ("a") after active tab -> index 2; active "b" shifts to 0.
    assert!(model.move_tab(0, 2));
    assert_eq!(urls(&model), vec!["b", "c", "a", "d"]);
    assert_eq!(model.active_index(), 0);
    assert_eq!(model.active_tab().map(|t| t.id), Some(active_id));

    // Drag inactive tab 3 ("d") before active tab -> index 0; active "b" shifts to 1.
    assert!(model.move_tab(3, 0));
    assert_eq!(urls(&model), vec!["d", "b", "c", "a"]);
    assert_eq!(model.active_index(), 1);
    assert_eq!(model.active_tab().map(|t| t.id), Some(active_id));

    // Drag inactive tab 3 ("a") to index 2 (stays after active); active stays 1.
    assert!(model.move_tab(3, 2));
    assert_eq!(urls(&model), vec!["d", "b", "a", "c"]);
    assert_eq!(model.active_index(), 1);
    assert_eq!(model.active_tab().map(|t| t.id), Some(active_id));

    // Out-of-bounds and same-slot moves are no-ops.
    assert!(!model.move_tab(9, 0));
    assert!(!model.move_tab(2, 2));
}

#[test]
fn resolve_drop_index_maps_insertion_gaps_and_skips_noops() {
    // 4 tabs: gaps are 0..=4.
    assert_eq!(resolve_drop_index(0, 0, 4), None);
    assert_eq!(resolve_drop_index(0, 1, 4), None);
    assert_eq!(resolve_drop_index(0, 2, 4), Some(1));
    assert_eq!(resolve_drop_index(0, 4, 4), Some(3));

    assert_eq!(resolve_drop_index(2, 0, 4), Some(0));
    assert_eq!(resolve_drop_index(2, 1, 4), Some(1));
    assert_eq!(resolve_drop_index(2, 2, 4), None);
    assert_eq!(resolve_drop_index(2, 3, 4), None);
    assert_eq!(resolve_drop_index(2, 4, 4), Some(3));

    assert_eq!(resolve_drop_index(0, 1, 1), None);
    assert_eq!(resolve_drop_index(5, 0, 4), None);
}

#[test]
fn completion_includes_tabmove_command() {
    let matches = complete_command_input("tabm", &CompletionSources::default());
    assert!(!matches.is_empty());
    assert_eq!(matches[0].primary, "tabmove");
    assert_eq!(matches[0].insert_text, "tabmove");
}
