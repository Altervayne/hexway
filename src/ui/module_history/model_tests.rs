//! The history window's model: the filters and their counts, the search
//! folded over names, paths and values, the four sorts, and the day groups,
//! including a list seen after midnight.

// -- Crate Imports --
use super::model::{DayGroup, Fact, HistoryFilter, HistoryKind, HistoryModel, HistorySort, day_group};
use super::sample_tests::{TODAY, colour, days_ago, sample, shot};

fn keys(model: &HistoryModel, shown: &[usize]) -> Vec<u64> {
    shown.iter().map(|place| model.item(*place).expect("an item").row.key).collect()
}

fn sample_model() -> HistoryModel {
    HistoryModel::new(sample(), TODAY)
}

#[test]
fn each_filter_lets_its_own_kind_through_and_the_rail_counts_them_all() {
    let model = sample_model();
    assert_eq!(model.counts(), [19, 8, 3, 2, 4, 0, 2], "all, screenshots, recordings, text, colours, favourites, measures");
    let kinds = |filter| {
        let shown = model.shown(filter, "", HistorySort::Newest);
        shown.iter().map(|place| model.item(*place).expect("an item").kind).collect::<Vec<_>>()
    };
    assert!(kinds(HistoryFilter::Screenshots).iter().all(|kind| *kind == HistoryKind::Screenshot));
    assert!(kinds(HistoryFilter::Colours).iter().all(|kind| *kind == HistoryKind::Colour));
    assert_eq!(kinds(HistoryFilter::All).len(), 19);
    for (place, filter) in HistoryFilter::RAIL.iter().enumerate() {
        assert_eq!(filter.place(), place, "{filter:?}");
    }
}

#[test]
fn a_star_is_listed_under_colours_and_favourites_counted_apart_and_never_in_all() {
    let mut items = sample();
    for (key, value, rgb) in [(104, "#F28C28", (242, 140, 40)), (110, "#3CC4D8", (60, 196, 216))] {
        let mut star = colour(key, value, rgb, TODAY, true);
        star.kind = HistoryKind::Favourite;
        items.push(star);
    }
    let model = HistoryModel::new(items, TODAY);
    assert_eq!(model.counts(), [19, 8, 3, 2, 4, 2, 2], "Colours counts the colours picked, Favourites the stars, All neither star");
    assert_eq!(keys(&model, &model.shown(HistoryFilter::Favourites, "", HistorySort::Newest)), [104, 110], "stars only");
    assert_eq!(model.shown(HistoryFilter::Colours, "", HistorySort::Newest).len(), 6, "the colours view lists both groups");
    assert_eq!(model.shown(HistoryFilter::All, "", HistorySort::Newest).len(), 19);
}

#[test]
fn the_counts_ignore_what_is_searched_and_a_search_narrows_only_the_list() {
    let model = sample_model();
    assert_eq!(model.counts()[0], 19);
    let shown = model.shown(HistoryFilter::All, "invoice", HistorySort::Newest);
    assert_eq!(keys(&model, &shown), [17]);
    assert_eq!(model.counts()[0], 19, "the rail still counts every entry");
}

#[test]
fn a_search_folds_case_and_accents_looks_in_names_paths_and_values_and_wants_every_word() {
    let mut items = sample();
    let accented = format!("C:\\Docs\\Caf{} menu.png", '\u{e9}');
    items.push(shot(40, &accented, days_ago(5), 10));
    let model = HistoryModel::new(items, TODAY);
    let found = |query: &str| keys(&model, &model.shown(HistoryFilter::All, query, HistorySort::Newest));
    assert_eq!(found("cafe"), [40], "an accent does not matter");
    assert_eq!(found("CAF\u{c9}"), [40], "nor a capital");
    assert_eq!(found("march invoice"), [17], "every word, in any order");
    assert_eq!(found("nas"), [20], "the path counts");
    assert_eq!(found("f28c28"), [4], "a colour's value");
    assert_eq!(found("x 68"), [6], "a measure's value");
    assert!(found("zzz").is_empty());
    assert_eq!(found("   ").len(), 20, "spaces alone search for nothing");
    let colours = model.shown(HistoryFilter::Colours, "1e90", HistorySort::Newest);
    assert_eq!(keys(&model, &colours), [18], "a filter and a search together");
}

#[test]
fn the_sorts_order_by_time_either_way_by_folded_name_and_by_size_with_what_has_none_last() {
    let model = sample_model();
    let newest = keys(&model, &model.shown(HistoryFilter::All, "", HistorySort::Newest));
    let mut oldest = keys(&model, &model.shown(HistoryFilter::All, "", HistorySort::Oldest));
    oldest.reverse();
    assert_eq!(newest, oldest, "oldest is newest turned round");
    let days: Vec<_> = newest.iter().map(|key| model.item(newest_place(&model, *key)).expect("an item").day).collect();
    assert!(days.windows(2).all(|pair| pair[0] >= pair[1]), "newest first: {days:?}");

    let by_name = model.shown(HistoryFilter::Screenshots, "", HistorySort::Name);
    let names: Vec<String> = by_name.iter().map(|place| model.item(*place).expect("an item").name.to_lowercase()).collect();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted);

    let by_size = model.shown(HistoryFilter::All, "", HistorySort::Size);
    let sizes: Vec<Option<u64>> = by_size.iter().map(|place| model.item(*place).expect("an item").bytes).collect();
    let with_size = sizes.iter().take_while(|size| size.is_some()).count();
    assert_eq!(with_size, 11, "screenshots and recordings have a size");
    assert!(sizes[..with_size].windows(2).all(|pair| pair[0] >= pair[1]), "largest first: {sizes:?}");
    assert!(sizes[with_size..].iter().all(Option::is_none), "the rest come last");
    assert_eq!(HistorySort::Size.next(), HistorySort::Newest, "a click on the link goes round");
}

fn newest_place(model: &HistoryModel, key: u64) -> usize {
    (0..model.counts()[0]).find(|place| model.item(*place).is_some_and(|item| item.row.key == key)).expect("a place")
}

#[test]
fn a_day_is_today_yesterday_this_week_or_earlier_and_a_clock_set_back_reads_as_today() {
    let group = |days: i64| day_group(Some(days_ago(days)), TODAY);
    assert_eq!(group(0), DayGroup::Today);
    assert_eq!(group(1), DayGroup::Yesterday);
    assert_eq!([group(2), group(6)], [DayGroup::ThisWeek; 2]);
    assert_eq!([group(7), group(30)], [DayGroup::Earlier; 2]);
    assert_eq!(day_group(Some(days_ago(-1)), TODAY), DayGroup::Today, "a day after today");
    assert_eq!(day_group(None, TODAY), DayGroup::Earlier, "no local date");
}

#[test]
fn the_groups_follow_the_date_handed_in_so_midnight_moves_every_entry_one_group_on() {
    let tomorrow = TODAY.add_days(1).expect("a date");
    assert_eq!(day_group(Some(TODAY), tomorrow), DayGroup::Yesterday, "this evening's entry after midnight");
    assert_eq!(day_group(Some(days_ago(6)), tomorrow), DayGroup::Earlier, "the oldest of the week falls out of it");
    let model = HistoryModel::new(sample(), tomorrow);
    let shown = model.shown(HistoryFilter::All, "", HistorySort::Newest);
    let groups: Vec<Option<DayGroup>> = model.sections(&shown, HistorySort::Newest).iter().map(|section| section.group).collect();
    assert_eq!(groups[0], Some(DayGroup::Yesterday), "nothing is today yet");
}

#[test]
fn a_list_by_time_has_a_section_per_group_with_the_dates_of_today_and_yesterday() {
    let model = sample_model();
    let shown = model.shown(HistoryFilter::All, "", HistorySort::Newest);
    let sections = model.sections(&shown, HistorySort::Newest);
    let groups: Vec<_> = sections.iter().map(|section| section.group).collect();
    assert_eq!(groups, [Some(DayGroup::Today), Some(DayGroup::Yesterday), Some(DayGroup::ThisWeek), Some(DayGroup::Earlier)]);
    assert_eq!(sections.iter().map(|section| section.items.len()).collect::<Vec<_>>(), [6, 4, 5, 4]);
    assert_eq!((sections[0].date, sections[1].date), (Some(TODAY), Some(days_ago(1))));
    assert_eq!((sections[2].date, sections[3].date), (None, None));

    let oldest = model.shown(HistoryFilter::All, "", HistorySort::Oldest);
    let turned: Vec<_> = model.sections(&oldest, HistorySort::Oldest).iter().map(|section| section.group).collect();
    assert_eq!(turned, [Some(DayGroup::Earlier), Some(DayGroup::ThisWeek), Some(DayGroup::Yesterday), Some(DayGroup::Today)]);

    let by_name = model.shown(HistoryFilter::All, "", HistorySort::Name);
    let flat = model.sections(&by_name, HistorySort::Name);
    assert_eq!((flat.len(), flat[0].group, flat[0].items.len()), (1, None, 19), "a sort by name has no day groups");
    assert!(model.sections(&[], HistorySort::Newest).is_empty());
}

#[test]
fn a_still_is_edited_only_once_its_sheet_says_when() {
    let mut edited = shot(1, r"C:\a.png", TODAY, 1);
    assert!(!edited.edited(), "an untouched capture has no pen mark");
    edited.facts.push(Fact::Edited { day: Some(TODAY), at: Some((10, 44)) });
    assert!(edited.edited());
}

#[test]
fn a_search_that_finds_a_star_by_its_value_keeps_it_in_the_favourites_filter() {
    let mut star = colour(1, "#AABBCC", (170, 187, 204), TODAY, true);
    star.kind = HistoryKind::Favourite;
    let model = HistoryModel::new(vec![star], TODAY);
    assert_eq!(model.shown(HistoryFilter::Favourites, "aabb", HistorySort::Newest), [0]);
    assert!(model.shown(HistoryFilter::Measures, "aabb", HistorySort::Newest).is_empty());
}
