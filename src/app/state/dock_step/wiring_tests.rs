//! Read in the source: how the holder takes the front, what sees a press
//! first, and every way the keyboard leaves a bar.

const MODULE: &str = include_str!("mod.rs");
const HOLDER: &str = include_str!("holder.rs");
const KEYS: &str = include_str!("keys.rs");

/// The function that begins with `name` in `source`.
fn body<'a>(source: &'a str, name: &str) -> &'a str {
    let from = &source[source.find(name).unwrap_or_else(|| panic!("{name}"))..];
    &from[..from.find("\n    }\n").expect("its end")]
}

fn in_order(body: &str, calls: &[&str]) {
    let mut from = 0;
    for call in calls {
        let at = body[from..].find(call).unwrap_or_else(|| panic!("{call} after {from} in {body}"));
        from += at + call.len();
    }
}

#[test]
fn a_step_reads_the_front_first_and_takes_it_before_anything_open_closes() {
    in_order(body(MODULE, "fn on_dock_step("), &["self.bars_are_busy()", "self.close_ring();", "self.front_at_step();", "self.step_to_shelf(return_to)", "self.step_to_bar("]);
    in_order(
        body(MODULE, "fn step_to_bar("),
        &["self.hold_keyboard_for(bar, return_to)", "return;", "self.dock_step.stop = Some(", "self.close_start(StartClose::HandOver);", "self.close_flyout(false);", "self.show_popped(index);"],
    );
    in_order(body(MODULE, "fn step_to_shelf("), &["self.open_shelf_card_by_keyboard(return_to);", "self.end_key_stop(true);"]);
    assert!(body(MODULE, "fn device_to_step_on(").contains("exclusive_fullscreen_front()"));
    in_order(body(HOLDER, "fn hold_keyboard_for("), &["show_activated();", "take_keyboard_focus();", "is_foreground()", "self.let_keyboard_go(true);", "false"]);
}

#[test]
fn the_front_goes_back_before_the_holder_hides_and_only_when_no_other_window_took_it() {
    in_order(body(HOLDER, "fn let_keyboard_go("), &["give_back && (", "holder.handle.is_foreground()", "give_front_exactly(return_to);", "holder.window.hide();"]);
    in_order(body(HOLDER, "fn front_at_step("), &["Foreground::Window(bits) => foreign_window(bits)", "self.front_at_press()", "Foreground::Nothing => None"]);
    let exactly = &HOLDER[HOLDER.find("fn give_front_exactly(").expect("the function")..];
    in_order(&exactly[..exactly.find("\n}\n").expect("its end")], &["!window_hidden(", "return_focus(window);"]);
    let card = include_str!("../shelf/card.rs");
    for name in ["fn open_shelf_card(", "fn close_shelf_card("] {
        assert!(body(card, name).contains("if by_step { give_front_exactly(return_to) } else { self.give_front_back(return_to); }"), "{name}");
    }
    in_order(body(MODULE, "fn end_key_stop("), &["self.dock_step.acting", "return;", "self.dock_step.stop = None;", "self.let_keyboard_go(give_back);", "self.release_pop_holds();"]);
    assert!(HOLDER.contains("set_session_end_action(SessionEndWork::ReturnKeyboard.rank()"));
}

#[test]
fn a_key_clicks_while_the_holder_is_in_front_and_a_tray_icon_hears_it_once_the_app_is() {
    in_order(
        body(KEYS, "fn press_focused("),
        &["self.bars_are_busy()", "key_focused_tray_icon()", "self.end_key_stop(true);", "self.deliver_tray(", "acting, self.dock_step.front_asked) = (true, false);", "MouseEvent::Pressed", "MouseEvent::Released", "MouseEvent::Exited", "acting = false;", "after_press(button, self.dock_step.front_asked, self.front_now())", "AfterPress::GiveBack => self.end_key_stop(true)", "AfterPress::HandOver => self.end_key_stop(false)"],
    );
}

#[test]
fn whatever_brings_another_window_forward_says_so() {
    let asks = "self.note_front_asked();";
    in_order(body(include_str!("../window_clicks.rs"), "fn activate_window("), &[asks, "bring_forward(window)"]);
    in_order(body(include_str!("../launches.rs"), "fn send_to_launcher("), &[asks, "launcher.request(request)"]);
    in_order(body(include_str!("../hive_switch.rs"), "fn on_hive_click("), &[asks, "self.put_windows_back();", "self.bring_hive_forward_from("]);
    in_order(body(include_str!("../actions.rs"), "fn open_panel("), &["SystemPanel::Desktop", asks]);
}

#[test]
fn nothing_steps_or_opens_while_a_mouse_button_holds_an_item() {
    let busy = body(MODULE, "fn bars_are_busy(");
    in_order(busy, &["mouse_button_held()", "self.tray_dragging()", "instance.bar.is_dragging()", "instance.bar.is_pressed()"]);
}

#[test]
fn whatever_takes_the_bar_away_or_presses_it_gives_the_keyboard_back() {
    let ends = "self.end_key_stop(true);";
    for (source, name) in [
        (include_str!("../pointer_input.rs"), "fn on_bar_mouse_input("),
        (include_str!("../topology.rs"), "fn begin_topology_settle("),
        (include_str!("../shell_restart.rs"), "fn renew_after_shell_restart("),
        (include_str!("../render_recovery.rs"), "fn note_render_failure("),
        (include_str!("../screen_tool/before_grab.rs"), "fn hide_transients_now("),
        (include_str!("../screen_tool/recording/deferred_exit.rs"), "fn stop_recordings_for_exit("),
    ] {
        assert!(body(source, name).contains(ends), "{name}");
    }
    let events = include_str!("../tick_work.rs");
    in_order(events, &["SystemEvent::FlyoutDeactivated =>", "self.on_key_holder_activation();", "SystemEvent::SessionLocked", ends]);
    assert!(include_str!("../event_handler.rs").contains("CloseAction::LeaveBar => self.end_key_stop(true)"));
    assert!(include_str!("../flyout_input.rs").contains("Surface::KeyHolder => self.on_key_holder_activation()"));
    in_order(body(include_str!("../pop_out/follow.rs"), "fn follow_fullscreen_with("), &["self.note_covered_bars(covered);", "self.end_lost_key_stop();"]);
    assert!(body(include_str!("../pop_out/holds.rs"), "fn pop_held(").contains("self.key_stop_on(handle)"));
    assert!(body(include_str!("../flyout_actions.rs"), "fn return_window(").contains("self.key_stop_front()"));
}

#[test]
fn a_mode_change_ends_in_the_look_at_the_bars_that_drops_a_lost_stop() {
    let follow = body(include_str!("../pop_out/follow.rs"), "fn follow_pop_outs(");
    assert!(follow.contains("self.follow_fullscreen("), "{follow}");
}
