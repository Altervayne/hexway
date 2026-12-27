//! The update's card and its window among the desk's own paths, read from the
//! source: what draws, moves, hides and clicks a floating window reaches it.

fn holds(source: &str, wanted: &str) {
    assert!(source.contains(wanted), "{wanted}");
}

#[test]
fn the_card_goes_where_every_notice_goes() {
    let rebind = include_str!("../screens/surface_rebind.rs");
    for call in ["self.rebind_update_card(device)", "self.show_update_window(shown);", "self.redraw_update_card();"] {
        holds(rebind, call);
    }
    let notices = include_str!("../screens/new_screen_notice.rs");
    holds(notices, "self.on_update_mouse(window, event)");
    holds(notices, "self.redraw_update_window(window)");
}

#[test]
fn the_card_follows_the_clock_the_language_and_its_own_timer() {
    holds(include_str!("../takeover/setup_marks.rs"), "self.update_ticked(&marks);");
    holds(include_str!("../language.rs"), "self.follow_update();");
    holds(include_str!("../tick_work.rs"), "SurfaceTick::Update => self.on_update_timer()");
}

#[test]
fn setup_s_answer_is_the_setting_before_anything_may_ask() {
    let starts = include_str!("../metrics.rs");
    let place = |call: &str| starts.find(call).expect("called");
    assert!(place("self.take_updates_answer();") < place("self.begin_update_work();"));
}

#[test]
fn the_card_never_takes_the_keyboard() {
    let window = include_str!("card_window.rs");
    holds(window, "create_chip_window(");
    for taken in ["request_foreground", "bring_forward", "create_settings_window"] {
        assert!(!window.contains(taken), "{taken}");
    }
}

#[test]
fn the_notes_window_closes_through_the_state() {
    let close = include_str!("../settings_windows/colour_history.rs");
    holds(close, "self.act_on_update(UpdateAct::CloseDetails);");
}

#[test]
fn what_the_state_asks_for_reaches_the_worker_and_never_past_what_just_began() {
    let desk = include_str!("mod.rs");
    holds(desk, "=> self.ask_update_worker(command),");
    holds(desk, "self.note_update_act(act);");
    for name in ["act_on_update", "act_on_update_card", "on_update_timer"] {
        let body = desk.split_once(&format!("fn {name}(")).expect("defined").1;
        let (marks, asks) = (body.find("self.mark_busy_for_setup();"), body.find("self.update.state"));
        assert!(marks.expect("marks") < asks.expect("asks"), "{name}");
    }
}
