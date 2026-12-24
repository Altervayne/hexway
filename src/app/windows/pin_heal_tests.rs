//! The healing of stored pins and tiles on sample stores: what is rewritten,
//! what is kept byte for byte, what is never touched, and that it agrees with
//! what pinning a window pins.

// -- Crate Imports --
use super::app_lookup::{AppLookup, pin_holds};
use super::model_tests::entry_of;
use super::pin_heal::{PinHeal, carried_entries, plan_pin_heal};
use super::pin_target::pin_target_of;
use crate::config::{
    AppIconTarget, RingTarget, SettingsStore, SystemIdSource, TileTarget, TrustFile, app_icon_for, resolve_start_layout,
    store_from_text, untrusted_pin, untrusted_ring_pick, untrusted_tile,
};
use crate::platform::{InstalledApp, expand_environment_variables};

const ROOT: &str = r"C:\Users\a\AppData\Local\Discord";
const VERSIONED: &str = r"C:\Users\a\AppData\Local\Discord\app-1.0.9266\Discord.exe";
const STUB: &str = r"C:\Users\a\AppData\Local\Discord\Discord.exe";
const DISCORD: &str = r"{F1B32785}\Discord Inc\Discord.lnk";
const TOOL: &str = r"C:\Tools\tool.exe";
const TOOL_APP: &str = r"{A77F5D77}\Tool\Tool.lnk";

fn app(display: &str, parsing: &str, target: &str) -> InstalledApp {
    InstalledApp {
        display_name: display.to_owned(),
        parsing_name: parsing.to_owned(),
        app_user_model_id: None,
        link_target: Some(target.to_owned()),
    }
}

fn listed() -> AppLookup {
    AppLookup::new(&[app("Discord", DISCORD, STUB), app("Tool", TOOL_APP, TOOL)])
}

fn plan(store: &SettingsStore, lookup: &AppLookup) -> PinHeal {
    let layout = resolve_start_layout(store.start(), &[]);
    plan_pin_heal(store, &layout, (lookup, true), (&mut SystemIdSource::new(), &[]))
}

fn healed(store: &SettingsStore, heal: &PinHeal) -> SettingsStore {
    store.with_operations(&heal.operations).expect("applies").0
}

/// The lines of the record under `header`, its target keys left out.
fn kept_lines(store: &SettingsStore, header: &str) -> Vec<String> {
    let lines = store.line_texts();
    let at = lines.iter().position(|line| line == header).expect("the record");
    lines[at + 1..]
        .iter()
        .take_while(|line| !line.starts_with('['))
        .filter(|line| !line.starts_with("target"))
        .cloned()
        .collect()
}

fn page_with(tiles: &str) -> String {
    format!("[page.p]\norder = 1\n\n{tiles}")
}

#[test]
fn a_squirrel_pin_and_tile_become_the_listed_app_and_keep_every_other_key() {
    let text = format!(
        "[pin.z]\norder = 1\ntarget = path:C:\\Z\\z.exe\n\n\
         [pin.d]\norder = 2\ntarget = path:{VERSIONED}\nlabel = Mine\nicon = letters:dc\norigin = import\nextra = kept\n\n{}",
        page_with(&format!(
            "[tile.t]\nparent = page.p\norder = 1\ncol = 1\nrow = 1\nsize = medium\ntarget = path:{VERSIONED}\nlabel = Chat\nflavour = kept\n"
        ))
    );
    let store = store_from_text(&text);
    let heal = plan(&store, &listed());
    assert_eq!((heal.records, heal.launchers), (2, 0));
    let after = healed(&store, &heal);
    let pin = after.pins().iter().find(|pin| pin.id == "d").expect("the pin");
    assert_eq!(pin.target, TileTarget::App(DISCORD.to_owned()));
    assert_eq!(pin.target_path.as_deref(), Some(STUB), "the stub, which outlives updates");
    let ids: Vec<&str> = after.pins().iter().map(|pin| pin.id.as_str()).collect();
    assert_eq!(ids, ["z", "d"], "the order stays");
    for header in ["[pin.d]", "[tile.t]", "[pin.z]", "[page.p]"] {
        assert_eq!(kept_lines(&after, header), kept_lines(&store, header), "{header}");
    }
    let layout = resolve_start_layout(after.start(), &[]);
    let tile = layout.tiles().next().expect("the tile");
    assert_eq!(tile.target, Some(TileTarget::App(DISCORD.to_owned())));
    assert_eq!(tile.target_path.as_deref(), Some(STUB));
    assert_eq!(tile.record.as_deref(), Some("tile.t"), "the same record");
}

#[test]
fn a_program_an_app_s_own_shortcut_runs_becomes_that_app_with_its_program() {
    let store = store_from_text(&format!("[pin.t]\norder = 1\ntarget = path:{TOOL}\n"));
    let after = healed(&store, &plan(&store, &listed()));
    assert_eq!(after.pins()[0].target, TileTarget::App(TOOL_APP.to_owned()));
    assert_eq!(after.pins()[0].target_path.as_deref(), Some(TOOL));
}

#[test]
fn a_variable_stays_as_written_while_slashes_and_case_still_match() {
    let written = r"%LOCALAPPDATA%\Discord\app-1.0.9\Discord.exe";
    let shortcut = expand_environment_variables(r"%LOCALAPPDATA%\DISCORD\Discord.exe").replace('\\', "/");
    let lookup = AppLookup::new(&[app("Discord", DISCORD, &shortcut)]);
    let store = store_from_text(&format!("[pin.d]\norder = 1\ntarget = path:{written}\n"));
    let after = healed(&store, &plan(&store, &lookup));
    assert_eq!(after.pins()[0].target, TileTarget::App(DISCORD.to_owned()));
    assert_eq!(after.pins()[0].target_path.as_deref(), Some(r"%LOCALAPPDATA%\Discord\Discord.exe"));
}

#[test]
fn what_no_listed_app_runs_and_every_other_target_is_never_touched() {
    let untouched = [
        r"C:\Elsewhere\other.exe",
        r"C:\Users\a\AppData\Local\Discord\app-beta\Discord.exe",
        r"C:\Users\a\AppData\Local\Discord\app-1.0.9\sub\Discord.exe",
        r"C:\Users\a\AppData\Local\Slack\app-4.1.0\slack.exe",
    ];
    for program in untouched {
        let store = store_from_text(&format!("[pin.p]\norder = 1\ntarget = path:{program}\n"));
        assert_eq!(plan(&store, &listed()), PinHeal::default(), "{program}");
    }
    let shared = AppLookup::new(&[app("Discord", DISCORD, STUB), app("Discord", r"{B}\Discord.lnk", STUB)]);
    let store = store_from_text(&format!("[pin.p]\norder = 1\ntarget = path:{VERSIONED}\n"));
    assert_eq!(plan(&store, &shared), PinHeal::default(), "two shortcuts share the stub");
    assert_eq!(plan(&store, &AppLookup::new(&[])), PinHeal::default(), "the stub is not listed");
    let layout = resolve_start_layout(store.start(), &[]);
    let incomplete = plan_pin_heal(&store, &layout, (&listed(), false), (&mut SystemIdSource::new(), &[]));
    assert_eq!(incomplete, PinHeal::default(), "the list is not complete");
    let others = store_from_text(&page_with(
        "[tile.u]\nparent = page.p\norder = 1\ntarget = url:https://example.com\n\n\
         [tile.l]\nparent = page.p\norder = 2\ntarget = config:launcher.x\n\n\
         [tile.a]\nparent = page.p\norder = 3\ntarget = app:Calc!App\n",
    ));
    assert_eq!(plan(&others, &listed()), PinHeal::default());
}

#[test]
fn an_app_already_opened_keeps_the_path_record_and_of_two_the_first_only() {
    let pinned = store_from_text(&format!(
        "[pin.p]\norder = 1\ntarget = path:{VERSIONED}\n[pin.a]\norder = 2\ntarget = app:{}\n",
        DISCORD.to_lowercase()
    ));
    assert_eq!(plan(&pinned, &listed()), PinHeal::default(), "a pin of the app is there");
    let two = store_from_text(&format!(
        "[pin.b]\norder = 2\ntarget = path:{ROOT}\\app-1.0.8\\Discord.exe\n[pin.a]\norder = 1\ntarget = path:{VERSIONED}\n\
         {}",
        page_with(&format!("[tile.t]\nparent = page.p\norder = 1\ntarget = path:{STUB}\n"))
    ));
    let heal = plan(&two, &listed());
    assert_eq!(heal.records, 2, "the first pin, and the tile: each class on its own");
    let after = healed(&two, &heal);
    let target_of = |id: &str| after.pins().iter().find(|pin| pin.id == id).map(|pin| pin.target.clone());
    assert_eq!(target_of("a"), Some(TileTarget::App(DISCORD.to_owned())), "first in effective order");
    assert!(matches!(target_of("b"), Some(TileTarget::Path(_))), "the second stays");
}

#[test]
fn the_icon_chosen_for_the_program_is_copied_to_the_app_and_the_old_one_stays() {
    let store = store_from_text(&format!(
        "[pin.d]\norder = 1\ntarget = path:{VERSIONED}\n\n[app_icon.i]\ntarget = path:{VERSIONED}\nicon = glyph:bolt\n\n{}",
        page_with(&format!("[tile.t]\nparent = page.p\norder = 1\ntarget = path:{VERSIONED}\n"))
    ));
    let after = healed(&store, &plan(&store, &listed()));
    let icons = after.start().app_icons();
    let copy = app_icon_for(icons, &AppIconTarget::App(DISCORD.to_owned())).expect("copied");
    assert_ne!(copy.record, "app_icon.i");
    let old = app_icon_for(icons, &AppIconTarget::Path(VERSIONED.to_owned())).expect("kept");
    assert_eq!((old.record.as_str(), &old.icon), ("app_icon.i", &copy.icon));
    assert_eq!(icons.len(), 2, "one copy, though a pin and a tile both moved");
}

#[test]
fn a_second_pass_plans_nothing() {
    let store = store_from_text(&format!(
        "[pin.d]\norder = 1\ntarget = path:{VERSIONED}\n[pin.t]\norder = 2\ntarget = path:{TOOL}\n\n\
         [app_icon.i]\ntarget = path:{TOOL}\nicon = glyph:bolt\n\n{}",
        page_with(&format!("[tile.t]\nparent = page.p\norder = 1\ntarget = path:{VERSIONED}\n"))
    ));
    let once = healed(&store, &plan(&store, &listed()));
    assert_eq!(plan(&once, &listed()), PinHeal::default());
}

#[test]
fn trust_is_carried_as_it_stood_and_never_granted() {
    let store = store_from_text(&format!(
        "[pin.y]\norder = 1\ntarget = path:{VERSIONED}\n[pin.n]\norder = 2\ntarget = path:{TOOL}\n\n{}",
        page_with(&format!(
            "[tile.y]\nparent = page.p\norder = 1\ntarget = path:{VERSIONED}\n\n\
             [tile.n]\nparent = page.p\norder = 2\ntarget = path:{TOOL}\n"
        ))
    ));
    let never = |_: &str, _: &str| false;
    let mut before = TrustFile::default();
    let (pin, print) = untrusted_pin(store.pins(), "y", &TileTarget::Path(VERSIONED.to_owned()), &never).expect("asks");
    before.trust(&pin, &print);
    let (tile, print) = untrusted_tile(store.start(), "tile.y", &TileTarget::Path(VERSIONED.to_owned()), &never).expect("asks");
    before.trust(&tile, &print);
    let heal = plan(&store, &listed());
    assert_eq!(heal.trust.len(), 4, "every rewritten record's entry, before and after");
    let after = healed(&store, &heal);
    let mut trust = before.clone();
    for (record, fingerprint) in carried_entries(&heal.trust, &|record, print| before.trusts(record, print)) {
        trust.trust(&record, &fingerprint);
    }
    let trusted = |record: &str, print: &str| trust.trusts(record, print);
    let stub = TileTarget::Path(STUB.to_owned());
    let tool = TileTarget::Path(TOOL.to_owned());
    assert!(untrusted_pin(after.pins(), "y", &stub, &trusted).is_none(), "trusted, its fallback still runs");
    assert!(untrusted_tile(after.start(), "tile.y", &stub, &trusted).is_none());
    assert!(untrusted_pin(after.pins(), "n", &tool, &trusted).is_some(), "it asked: it still asks");
    assert!(untrusted_tile(after.start(), "tile.n", &tool, &trusted).is_some());
    assert!(untrusted_pin(after.pins(), "y", &stub, &|record, print| before.trusts(record, print)).is_some(), "keyed on the record as it is");
}

#[test]
fn a_healed_squirrel_pin_reads_as_a_new_one_and_holds_the_next_version_s_window() {
    let store = store_from_text(&format!("[pin.d]\norder = 1\ntarget = path:{VERSIONED}\n"));
    let after = healed(&store, &plan(&store, &listed()));
    let lookup = listed();
    let made = pin_target_of(&entry_of(1, VERSIONED), &lookup).expect("pinnable");
    assert_eq!((&after.pins()[0].target, after.pins()[0].target_path.as_ref()), (&made.target, made.target_path.as_ref()));
    let next = entry_of(2, &format!("{ROOT}\\app-1.0.9300\\Discord.exe"));
    assert!(pin_holds(&after.pins()[0], &next, &lookup), "the next version's window");
}

#[test]
fn a_healed_pin_is_what_pinning_its_program_pins() {
    let lookup = listed();
    for program in [VERSIONED, STUB, TOOL, r"C:\Elsewhere\other.exe"] {
        let store = store_from_text(&format!("[pin.p]\norder = 1\ntarget = path:{program}\n"));
        let after = healed(&store, &plan(&store, &lookup));
        let made = pin_target_of(&entry_of(3, program), &lookup).expect("pinnable");
        let pin = &after.pins()[0];
        assert_eq!((&pin.target, pin.target_path.as_ref()), (&made.target, made.target_path.as_ref()), "{program}");
    }
}

#[test]
fn a_ring_item_of_either_ring_heals_as_a_pin_does_with_the_trust_it_had() {
    let store = store_from_text(&format!(
        "[ring_item.y]\nslot = 1\ntarget = path:{VERSIONED}\nlabel = Chat\n[ring_item.m]\nslot = 3\nname = More\n\
         [ring_inner.m.n]\nslot = 2\ntarget = path:{TOOL}\n"
    ));
    let written = TileTarget::Path(VERSIONED.to_owned());
    let mut before = TrustFile::default();
    let (record, print) = untrusted_ring_pick(store.ring(), "ring_item.y", &written, &|_, _| false).expect("asks");
    before.trust(&record, &print);
    let heal = plan(&store, &listed());
    assert_eq!((heal.records, heal.trust.len()), (2, 2));
    let after = healed(&store, &heal);
    let picks: Vec<_> = after.ring().picks().collect();
    let app = |name: &str| Some(RingTarget::Tile(TileTarget::App(name.to_owned())));
    assert_eq!((&picks[0].1.target, picks[0].1.target_path.as_deref()), (&app(DISCORD), Some(STUB)));
    assert_eq!((&picks[1].1.target, picks[1].1.target_path.as_deref()), (&app(TOOL_APP), Some(TOOL)));
    assert_eq!(picks[0].1.label.as_deref(), Some("Chat"));
    assert_eq!(after.ring().items().iter().map(|item| item.slot).collect::<Vec<_>>(), [1, 3]);
    let mut trust = before.clone();
    for (record, print) in carried_entries(&heal.trust, &|record, print| before.trusts(record, print)) {
        trust.trust(&record, &print);
    }
    let asks = |section: &str, program: &str| {
        let running = TileTarget::Path(program.to_owned());
        untrusted_ring_pick(after.ring(), section, &running, &|record, print| trust.trusts(record, print)).is_some()
    };
    assert!(!asks("ring_item.y", STUB), "trusted, its fallback still runs");
    assert!(asks("ring_inner.m.n", TOOL), "it asked: it still asks");
}

#[test]
fn the_same_program_heals_in_each_ring_and_once_in_one() {
    let store = store_from_text(&format!(
        "[ring_item.a]\nslot = 1\ntarget = path:{TOOL}\n[ring_item.b]\nslot = 2\ntarget = path:{TOOL}\n\
         [ring_item.m]\nslot = 3\nname = More\n[ring_inner.m.a]\nslot = 1\ntarget = path:{TOOL}\n\
         [ring_item.n]\nslot = 4\nname = Others\n[ring_inner.n.a]\nslot = 1\ntarget = path:{TOOL}\n"
    ));
    let after = healed(&store, &plan(&store, &listed()));
    let app = RingTarget::Tile(TileTarget::App(TOOL_APP.to_owned()));
    let picks = after.ring().picks();
    let apps: Vec<String> = picks.filter(|(_, pick)| pick.target.as_ref() == Some(&app)).map(|(record, _)| record).collect();
    assert_eq!(apps, ["ring_item.a", "ring_inner.m.a", "ring_inner.n.a"]);
}
