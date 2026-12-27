//! How the program works with Breenix's window library, read from its source.

#[test]
fn guskit_uses_window_dispatch_and_publishes_tree() {
    let source = include_str!("../src/guskit.rs");
    assert!(source.contains("win.wait_dispatch_or("));
    assert!(source.contains("session.poll(0)"), "the session's sockets are in the window's wait, never in one that hides its events");
    assert!(source.contains("win.set_tree("));
    // The look sizes the layout and the first window, so it is chosen before either, not
    // when the window is created.
    let apply = source.find("breengel::look::apply();").expect("Gus Kit applies the look");
    for user in ["let layout = Group::layout(", "dimensions::initial_window(mode"] {
        assert!(apply < source.find(user).unwrap(), "{user} comes before the look is chosen");
    }
    for forbidden in ["poll_events", "framebuf", "fb_mmap"] {
        assert!(!source.contains(forbidden), "unexpected {forbidden}");
    }
}

#[test]
fn guskit_reloads_and_draws_with_the_display_font() {
    let source = include_str!("../src/guskit.rs");
    assert!(source.contains("Event::FontChanged"));
    assert!(source.matches("take_display_font()").count() >= 2);
    assert!(source.contains("ttf_font::draw_text"));
    assert!(source.contains("display_path()"));
}
