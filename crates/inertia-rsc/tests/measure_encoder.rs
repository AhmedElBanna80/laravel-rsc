//! What it costs to make and to write server content. The times:
//!
//! cargo test --release -p inertia-rsc --test measure_encoder -- --ignored --nocapture

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::time::Instant;

use futures_util::FutureExt;
use inertia_rsc::rust_rsc::known::{client_with_children, el, text};
use inertia_rsc::rust_rsc::{list, render_to_string, Node};
use inertia_rsc::Props;

struct Counting;
thread_local!(static COUNT: Cell<usize> = const { Cell::new(0) });

// SAFETY: everything is passed on to the system's allocator.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = COUNT.try_with(|count| count.set(count.get() + 1));
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn counted<T>(run: impl FnOnce() -> T) -> (T, usize) {
    let before = COUNT.get();
    let result = run();
    (result, COUNT.get() - before)
}

/// As a compiled `.rsx` file makes it.
fn table(rows: usize) -> Node {
    let row = |id: usize| {
        el(
            "tr",
            Props::new().named("className", "row"),
            (
                el(
                    "td",
                    Props::new().named("className", "name"),
                    format!("Venue number {id}"),
                ),
                el("td", (), text("Gent")),
                el("td", (), format!("up to {} guests", 40 + id % 200)),
                el(
                    "td",
                    (),
                    client_with_children(
                        "FavoriteButton",
                        Props::new().named("name", format!("Venue number {id}")),
                        (),
                    ),
                ),
            ),
        )
        .key(id)
    };
    el("table", (), el("tbody", (), list((1..=rows).map(row))))
}

fn write(node: Node) -> String {
    render_to_string(node)
        .now_or_never()
        .expect("nothing to wait for")
}

#[test]
fn writing_needs_no_memory_for_each_text() {
    let (_, few) = counted(|| write(table(10))); // Whatever is made once.
    let node = table(1000);
    let (text, writing) = counted(|| write(node));
    assert!(text.len() > 200_000);
    assert!(
        writing < few + 100,
        "{writing} allocations to write 1000 rows"
    );
}

#[test]
fn tags_and_names_of_props_need_no_memory() {
    let (_, making) = counted(|| table(1000));
    // For each row: 3 texts made by `format!`, its key, 6 elements, and the lists of their props and children.
    assert!(
        making < 1000 * 30,
        "{} allocations for each row",
        making / 1000
    );
}

#[test]
#[ignore = "a measurement"]
fn times() {
    for rows in [10, 1000] {
        let times = 20_000 / rows;
        let start = Instant::now();
        let nodes: Vec<_> = (0..times).map(|_| table(rows)).collect();
        let making = start.elapsed() / times as u32;
        let start = Instant::now();
        drop((0..times).map(|_| table(rows)).collect::<Vec<_>>());
        let dropping = (start.elapsed() / times as u32).saturating_sub(making);
        let start = Instant::now();
        let bytes: usize = nodes.into_iter().map(|node| write(node).len()).sum();
        println!(
            "{rows} rows, {} bytes: {making:?} to make, {:?} to write and drop ({dropping:?})",
            bytes / times,
            start.elapsed() / times as u32
        );
    }
    let (node, making) = counted(|| table(1000));
    let (_, writing) = counted(|| write(node));
    println!(
        "allocations for each row: {} to make, {} to write",
        making / 1000,
        writing / 1000
    );
}
