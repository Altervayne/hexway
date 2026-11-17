//! The order buttons were dragged into, shared by the bars that list every
//! screen's windows. Those bars hold one order: a drag on one is written to
//! all of them, and a bar of that kind with no order of its own takes the
//! order of one that has. Bars of another scope keep an order of their own.
//! When shared bars hold different orders (a scope switched at runtime), the
//! main bar's wins, else the first bar's that has one, in bar order.

/// One bar as the order sees it.
#[derive(Clone, Copy)]
pub(in crate::app) struct OrderBar<H> {
    pub(in crate::app) handle: H,
    /// The bar lists every screen's windows.
    pub(in crate::app) shared: bool,
    pub(in crate::app) main: bool,
}

/// The order `bar` shows: the shared one when it is a shared bar, else its own.
pub(in crate::app) fn order_of<'a, H: Copy + PartialEq>(
    bar: H,
    bars: &[OrderBar<H>],
    orders: &'a [(H, Vec<u64>)],
) -> &'a [u64] {
    let own = |handle: H| {
        orders
            .iter()
            .find(|(held, _)| *held == handle)
            .map(|(_, order)| order.as_slice())
    };
    if !bars.iter().any(|other| other.handle == bar && other.shared) {
        return own(bar).unwrap_or(&[]);
    }
    let shared = || bars.iter().filter(|other| other.shared);
    shared()
        .filter(|other| other.main)
        .chain(shared().filter(|other| !other.main))
        .find_map(|other| own(other.handle))
        .unwrap_or(&[])
}

/// Keep `order` as `bar`'s: written to every shared bar when `bar` is one.
pub(in crate::app) fn store_order<H: Copy + PartialEq>(
    bar: H,
    order: Vec<u64>,
    bars: &[OrderBar<H>],
    orders: &mut Vec<(H, Vec<u64>)>,
) {
    let sharing = bars.iter().any(|other| other.handle == bar && other.shared);
    let targets: Vec<H> = if sharing {
        bars.iter()
            .filter(|other| other.shared)
            .map(|other| other.handle)
            .collect()
    } else {
        vec![bar]
    };
    orders.retain(|(held, _)| !targets.contains(held));
    orders.extend(targets.into_iter().map(|handle| (handle, order.clone())));
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{OrderBar, order_of, store_order};

    fn bar(handle: u32, shared: bool, main: bool) -> OrderBar<u32> {
        OrderBar { handle, shared, main }
    }

    #[test]
    fn a_drag_on_a_shared_bar_gives_every_shared_bar_the_order_and_spares_the_others() {
        let bars = [bar(1, true, true), bar(2, true, false), bar(3, false, false)];
        let mut orders = vec![(3, vec![9, 8])];
        store_order(2, vec![5, 4], &bars, &mut orders);
        assert_eq!(order_of(1, &bars, &orders), [5, 4]);
        assert_eq!(order_of(2, &bars, &orders), [5, 4]);
        assert_eq!(order_of(3, &bars, &orders), [9, 8]);
    }

    #[test]
    fn a_drag_on_an_own_bar_touches_no_other() {
        let bars = [bar(1, true, true), bar(2, true, false), bar(3, false, false)];
        let mut orders = vec![(1, vec![1]), (2, vec![1])];
        store_order(3, vec![7, 6], &bars, &mut orders);
        assert_eq!(order_of(3, &bars, &orders), [7, 6]);
        assert_eq!(order_of(1, &bars, &orders), [1]);
        assert_eq!(order_of(2, &bars, &orders), [1]);
    }

    #[test]
    fn a_new_shared_bar_takes_the_order_of_one_that_has_it() {
        let mut bars = vec![bar(1, true, true)];
        let mut orders = Vec::new();
        store_order(1, vec![3, 2, 1], &bars, &mut orders);
        bars.push(bar(2, true, false));
        assert_eq!(order_of(2, &bars, &orders), [3, 2, 1]);
        store_order(2, vec![1, 2, 3], &bars, &mut orders);
        assert_eq!(order_of(1, &bars, &orders), [1, 2, 3]);
    }

    #[test]
    fn a_bar_leaving_the_shared_kind_keeps_what_it_had() {
        let mut bars = [bar(1, true, true), bar(2, true, false)];
        let mut orders = Vec::new();
        store_order(1, vec![4, 3], &bars, &mut orders);
        bars[1].shared = false;
        assert_eq!(order_of(2, &bars, &orders), [4, 3]);
        store_order(1, vec![2, 1], &bars, &mut orders);
        assert_eq!(order_of(2, &bars, &orders), [4, 3]);
        assert_eq!(order_of(1, &bars, &orders), [2, 1]);
    }

    #[test]
    fn differing_orders_resolve_to_the_main_bars_else_the_first_bars() {
        let bars = [bar(1, true, false), bar(2, true, true), bar(3, true, false)];
        let orders = vec![(1, vec![1]), (2, vec![2]), (3, vec![3])];
        assert_eq!(order_of(1, &bars, &orders), [2]);
        assert_eq!(order_of(3, &bars, &orders), [2]);
        let held = vec![(3, vec![3]), (1, vec![1])];
        let bars = [bar(1, true, false), bar(2, true, false), bar(3, true, false)];
        assert_eq!(order_of(2, &bars, &held), [1]);
        let none: [(u32, Vec<u64>); 0] = [];
        assert!(order_of(2, &bars, &none).is_empty());
    }
}
