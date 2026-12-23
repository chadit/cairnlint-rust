#![allow(dead_code, unused_variables)]

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read};
use std::sync::mpsc::Receiver;
use std::thread;

// Where a quiet case has a near twin that is flagged, the twin is named `*_twin`,
// and it shows the silence comes from the one thing that differs.

fn args(list: &[&str]) -> impl Iterator<Item = String> {
    list.iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .into_iter()
}

fn work(id: u32) -> u32 {
    id + 1
}

// Every thread has to start before the first join.
fn spawn_then_join() -> Vec<u32> {
    (0..4)
        .map(|i| thread::spawn(move || work(i)))
        .collect::<Vec<_>>()
        .into_iter()
        .map(|h| h.join().unwrap())
        .collect::<Vec<_>>()
}

fn spawn_then_join_twin() -> Vec<u32> {
    (0..4)
        .map(|i| i + 1)
        .collect::<Vec<_>>()
        .into_iter()
        .map(|i| work(i))
        .collect::<Vec<_>>()
}

// `io::Lines` reads the file as it advances, and it cannot run backwards.
fn reversed_lines(reader: BufReader<&[u8]>) -> Vec<String> {
    reader
        .lines()
        .map(|l| l.unwrap())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect()
}

fn remove_odd(map: &mut HashMap<u32, String>) {
    map.keys()
        .copied()
        .filter(|k| k % 2 == 1)
        .collect::<Vec<_>>()
        .into_iter()
        .for_each(|k| {
            map.remove(&k);
        });
}

fn remove_odd_twin(map: &HashMap<u32, String>, other: &mut HashMap<u32, String>) {
    map.keys()
        .copied()
        .filter(|k| k % 2 == 1)
        .collect::<Vec<_>>()
        .into_iter()
        .for_each(|k| {
            other.remove(&k);
        });
}

// A lazy chain would run these effects between the later stages, or skip some of
// them when a later stage stops early.

fn prints(ids: &[u32]) -> u32 {
    ids.iter()
        .map(|id| {
            println!("{id}");
            *id
        })
        .collect::<Vec<_>>()
        .into_iter()
        .sum()
}

fn counts(ids: &[u32]) -> (u32, u32) {
    let mut seen = 0;
    let total = ids
        .iter()
        .map(|id| {
            seen += 1;
            *id
        })
        .collect::<Vec<_>>()
        .into_iter()
        .take(2)
        .sum();
    (total, seen)
}

fn counts_twin(ids: &[u32]) -> u32 {
    let offset = 1;
    ids.iter()
        .map(|id| {
            let shifted = *id + offset;
            if shifted > 3 { shifted } else { 0 }
        })
        .collect::<Vec<_>>()
        .into_iter()
        .take(2)
        .sum()
}

fn calls_named_function(ids: Vec<u32>) -> u32 {
    ids.into_iter()
        .map(work)
        .collect::<Vec<_>>()
        .into_iter()
        .sum()
}

fn calls_named_function_twin(ids: Vec<&str>) -> usize {
    ids.into_iter()
        .map(String::from)
        .collect::<Vec<_>>()
        .into_iter()
        .count()
}

struct Meter {
    total: Cell<u32>,
}

impl Meter {
    fn record(&self, id: u32) -> u32 {
        self.total.set(self.total.get() + id);
        id
    }
}

fn calls_method(ids: &[u32], meter: &Meter) -> u32 {
    ids.iter()
        .map(|id| meter.record(*id))
        .collect::<Vec<_>>()
        .into_iter()
        .sum()
}

fn calls_parameter<F: Fn(u32) -> u32>(ids: Vec<u32>, convert: F) -> u32 {
    ids.into_iter()
        .map(convert)
        .collect::<Vec<_>>()
        .into_iter()
        .sum()
}

fn calls_boxed(ids: Vec<u32>, convert: Box<dyn Fn(u32) -> u32>) -> u32 {
    ids.into_iter()
        .map(convert)
        .collect::<Vec<_>>()
        .into_iter()
        .sum()
}

fn calls_pointer(ids: Vec<u32>, convert: fn(u32) -> u32) -> u32 {
    ids.into_iter()
        .map(convert)
        .collect::<Vec<_>>()
        .into_iter()
        .sum()
}

fn calls_closure_bound_earlier(ids: Vec<u32>) -> u32 {
    let convert = |id| work(id);
    ids.into_iter()
        .map(convert)
        .collect::<Vec<_>>()
        .into_iter()
        .sum()
}

fn calls_closure_bound_earlier_twin(ids: Vec<u32>) -> u32 {
    let convert = |id| Some(id);
    ids.into_iter()
        .map(convert)
        .collect::<Vec<_>>()
        .into_iter()
        .flatten()
        .sum()
}

// Each `next` blocks until a message arrives, so a lazy chain would handle the
// first one before the last is sent.
fn drains_channel(messages: Receiver<u32>) -> u32 {
    messages.iter().collect::<Vec<_>>().into_iter().sum()
}

fn drains_nested_channels(channels: &[Receiver<u32>]) -> u32 {
    channels
        .iter()
        .flatten()
        .collect::<Vec<_>>()
        .into_iter()
        .sum()
}

fn flattens_collections_twin(groups: Vec<Vec<u32>>) -> u32 {
    groups
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .into_iter()
        .sum()
}

fn unknown_iterator(ids: impl Iterator<Item = u32>) -> u32 {
    ids.collect::<Vec<_>>().into_iter().sum()
}

fn unknown_boxed_iterator(ids: Box<dyn Iterator<Item = u32>>) -> u32 {
    ids.collect::<Vec<_>>().into_iter().sum()
}

// `by_ref` leaves the caller's iterator after the third id, not after the one
// `take(1)` would stop at.
fn advances_borrowed_iterator(ids: &mut std::slice::Iter<'_, u32>) -> u32 {
    ids.by_ref()
        .take(3)
        .copied()
        .collect::<Vec<_>>()
        .into_iter()
        .take(1)
        .sum()
}

// Stopping early would leave the rest of the matches in `ids`.
fn extracts_every_match(ids: &mut Vec<u32>) -> Option<u32> {
    ids.extract_if(.., |id| *id > 3)
        .collect::<Vec<_>>()
        .into_iter()
        .take(1)
        .max()
}

fn extracts_every_match_from_set(ids: &mut HashSet<u32>) -> usize {
    ids.extract_if(|id| *id > 3)
        .collect::<Vec<_>>()
        .into_iter()
        .take(1)
        .count()
}

struct Permit {
    slot: usize,
}

impl Drop for Permit {
    fn drop(&mut self) {
        println!("released {}", self.slot);
    }
}

struct Ticket {
    slot: usize,
}

// Every permit is released before the first slot is used.
fn releases_permits(permits: Vec<Permit>) -> usize {
    permits
        .into_iter()
        .map(|permit| permit.slot)
        .collect::<Vec<_>>()
        .into_iter()
        .sum()
}

fn releases_permits_twin(tickets: Vec<Ticket>) -> usize {
    tickets
        .into_iter()
        .map(|ticket| ticket.slot)
        .collect::<Vec<_>>()
        .into_iter()
        .sum()
}

// `filter` drops each permit it rejects.
fn releases_rejected_permits(permits: Vec<Permit>) -> usize {
    permits
        .into_iter()
        .filter(|permit| permit.slot > 1)
        .collect::<Vec<_>>()
        .into_iter()
        .count()
}

struct Shared(Vec<u32>);

impl std::ops::Deref for Shared {
    type Target = Vec<u32>;

    fn deref(&self) -> &Vec<u32> {
        println!("deref");
        &self.0
    }
}

fn runs_deref_impl(groups: &[Shared]) -> usize {
    groups
        .iter()
        .map(|group| (*group).clone())
        .map(|ids| Some(ids))
        .collect::<Vec<_>>()
        .into_iter()
        .count()
}

fn reads_mutable_static(ids: &[u32]) -> u32 {
    static mut OFFSET: u32 = 0;
    // SAFETY: only this function can name `OFFSET` and nothing calls it, so no
    // two threads reach the static at once.
    unsafe {
        ids.iter()
            .map(|id| *id + OFFSET)
            .collect::<Vec<_>>()
            .into_iter()
            .map(|id| {
                OFFSET += id;
                id
            })
            .sum()
    }
}

/// # Safety
///
/// Both pointers must be aligned and point to an initialized `u32` that is valid
/// for reads, and for writes through `same_offset`. Neither may point into `ids`,
/// and no other thread may use what they point to during the call.
unsafe fn reads_pointer(ids: &[u32], offset: *mut u32, same_offset: *mut u32) -> u32 {
    // SAFETY: the caller guarantees both pointers are aligned, valid, outside
    // `ids`, and unused by other threads during the call.
    unsafe {
        ids.iter()
            .map(|id| *id + *offset)
            .collect::<Vec<_>>()
            .into_iter()
            .map(|id| {
                *same_offset += id;
                id
            })
            .sum()
    }
}

struct Money(u32);

impl std::ops::Add<u32> for Money {
    type Output = u32;

    fn add(self, other: u32) -> u32 {
        println!("add");
        self.0 + other
    }
}

fn runs_operator_impl(ids: &[u32]) -> u32 {
    ids.iter()
        .map(|id| Money(*id) + 1)
        .collect::<Vec<_>>()
        .into_iter()
        .sum()
}

impl std::ops::Neg for Money {
    type Output = u32;

    fn neg(self) -> u32 {
        println!("neg");
        self.0
    }
}

fn runs_unary_operator_impl(ids: &[u32]) -> u32 {
    ids.iter()
        .map(|id| -Money(*id))
        .collect::<Vec<_>>()
        .into_iter()
        .sum()
}

fn runs_index_impl(ids: &[usize], names: &HashMap<usize, u32>) -> u32 {
    ids.iter()
        .map(|id| names[id])
        .collect::<Vec<_>>()
        .into_iter()
        .sum()
}

fn runs_index_impl_twin(ids: &[usize], names: &[u32]) -> u32 {
    ids.iter()
        .map(|id| names[*id])
        .collect::<Vec<_>>()
        .into_iter()
        .sum()
}

// A later stage needs more than the lazy iterator has.

fn reverses_keys(map: &HashMap<u32, String>) -> Vec<u32> {
    map.keys()
        .copied()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect()
}

fn reverses_keys_twin(ids: &[u32]) -> Vec<u32> {
    ids.iter()
        .copied()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect()
}

fn counts_exactly(ids: &[u32]) -> usize {
    ids.iter()
        .filter(|id| **id > 3)
        .collect::<Vec<_>>()
        .into_iter()
        .len()
}

fn counts_exactly_twin(ids: &[u32]) -> usize {
    ids.iter()
        .map(|id| *id + 3)
        .collect::<Vec<_>>()
        .into_iter()
        .len()
}

fn finds_largest<T: Clone + Ord>(items: &[T]) -> Option<T> {
    items.iter().cloned().collect::<Vec<_>>().into_iter().max()
}

// The second stage is the one that needs both ends.
fn reverses_after_map(ids: &[u32]) -> Vec<u32> {
    ids.iter()
        .copied()
        .take_while(|id| *id > 3)
        .collect::<Vec<_>>()
        .into_iter()
        .map(|id| id + 1)
        .rev()
        .collect()
}

fn reads_rest_as_slice(ids: &[u32]) -> usize {
    ids.iter()
        .copied()
        .collect::<Vec<_>>()
        .into_iter()
        .as_slice()
        .len()
}

trait Boxed: Iterator + Sized {
    fn boxed(self) -> Box<dyn Iterator<Item = Self::Item>>
    where
        Self: 'static;
}

impl<I: Iterator> Boxed for I {
    fn boxed(self) -> Box<dyn Iterator<Item = I::Item>>
    where
        I: 'static,
    {
        Box::new(self)
    }
}

trait BoxedFor: Iterator + Sized {
    fn boxed_for<'a>(self) -> Box<dyn Iterator<Item = Self::Item> + 'a>
    where
        Self: 'a;
}

impl<I: Iterator> BoxedFor for I {
    fn boxed_for<'a>(self) -> Box<dyn Iterator<Item = I::Item> + 'a>
    where
        I: 'a,
    {
        Box::new(self)
    }
}

trait Finish: Iterator + Sized {
    fn finish(self) -> usize;
}

impl<I: Iterator + 'static> Finish for I {
    fn finish(self) -> usize {
        self.count()
    }
}

fn boxes_static(ids: &[u32]) -> Box<dyn Iterator<Item = u32>> {
    ids.iter().copied().collect::<Vec<_>>().into_iter().boxed()
}

fn boxes_static_twin(ids: Vec<u32>) -> Box<dyn Iterator<Item = u32>> {
    ids.into_iter()
        .map(|id| id + 1)
        .collect::<Vec<_>>()
        .into_iter()
        .boxed()
}

// The boxed iterator would hold the borrow of `map` without its type saying so.
fn boxes_borrowed(map: &mut HashMap<u32, String>) {
    let keys = map
        .keys()
        .copied()
        .collect::<Vec<_>>()
        .into_iter()
        .boxed_for();
    for key in keys {
        map.remove(&key);
    }
}

// The impl asks for `'static`, not the method.
fn finishes_static(ids: &[u32]) -> usize {
    ids.iter().copied().collect::<Vec<_>>().into_iter().finish()
}

// `T` could hold a borrow of its own.
fn boxes_generic<T: ToString>(items: Vec<T>) -> Box<dyn Iterator<Item = String>> {
    items
        .into_iter()
        .map(|item| item.to_string())
        .collect::<Vec<_>>()
        .into_iter()
        .boxed()
}

// A later stage uses a place the lazy iterator would still borrow.

fn removes_through_binding(map: &mut HashMap<u32, String>) {
    let keys = map.keys();
    keys.copied()
        .collect::<Vec<_>>()
        .into_iter()
        .for_each(|key| {
            map.remove(&key);
        });
}

fn removes_through_binding_twin(map: &HashMap<u32, String>) -> u32 {
    let keys = map.keys();
    keys.copied()
        .collect::<Vec<_>>()
        .into_iter()
        .map(|key| key + 1)
        .sum()
}

fn removes_through_pattern((map, limit): (&mut HashMap<u32, String>, u32)) {
    map.keys()
        .copied()
        .collect::<Vec<_>>()
        .into_iter()
        .filter(|key| *key > limit)
        .for_each(|key| {
            map.remove(&key);
        });
}

fn removes_through_pattern_twin((map, other): (&HashMap<u32, String>, &mut HashMap<u32, String>)) {
    map.keys()
        .copied()
        .collect::<Vec<_>>()
        .into_iter()
        .for_each(|key| {
            other.remove(&key);
        });
}

fn moves_borrowed_source(ids: Vec<u32>) -> usize {
    ids.iter()
        .copied()
        .collect::<Vec<_>>()
        .into_iter()
        .zip(ids)
        .count()
}

fn moves_borrowed_source_twin(ids: Vec<u32>, others: Vec<u32>) -> usize {
    ids.iter()
        .copied()
        .collect::<Vec<_>>()
        .into_iter()
        .zip(others)
        .count()
}

// `next()` leaves the iterator in a temporary that lasts as long as the
// `if let`. Dropping a `Drain` uses its borrow of `ids`, and `Copied` has no
// drop to run.
fn requeues_first(ids: &mut Vec<u32>) {
    if let Some(id) = ids.drain(..).collect::<Vec<_>>().into_iter().next() {
        ids.push(id);
    }
}

fn requeues_first_twin(ids: &mut Vec<u32>) {
    if let Some(id) = ids.iter().copied().collect::<Vec<_>>().into_iter().next() {
        ids.push(id);
    }
}

fn sums_drained_twin(ids: &mut Vec<u32>) -> u32 {
    ids.drain(..).collect::<Vec<_>>().into_iter().sum()
}

// The lazy iterator copies `offset`, so using it again is fine.
fn reuses_copied_local(ids: Vec<u32>, offset: u32) -> u32 {
    ids.into_iter()
        .map(move |id| id + offset)
        .collect::<Vec<_>>()
        .into_iter()
        .map(|id| id * offset)
        .sum()
}

// `len` keeps no borrow of the name, so `map` can take each `String` by value. A
// stage that keeps one, as `trim` does, would borrow from a dropped `String`.
fn lends_items(names: &[&str]) -> usize {
    names
        .iter()
        .map(|name| name.to_string())
        .collect::<Vec<_>>()
        .iter()
        .map(|name| name.len())
        .sum()
}

fn lends_and_clones(names: &[&str]) -> Vec<String> {
    names
        .iter()
        .map(|name| name.to_string())
        .collect::<Vec<_>>()
        .iter()
        .rev()
        .enumerate()
        .filter(|(index, name)| *index > 0)
        .map(|(_, name)| name.clone())
        .collect()
}

fn lends_with_limit(ids: &[u32], limit: &u32) -> u32 {
    ids.iter()
        .map(|id| *id + 1)
        .collect::<Vec<_>>()
        .iter()
        .filter(|id| *id > limit)
        .copied()
        .sum()
}

fn lends_to_borrowing_map(names: &[&str]) -> usize {
    names
        .iter()
        .map(|name| name.to_string())
        .collect::<Vec<_>>()
        .iter()
        .map(|name| name.trim())
        .filter(|name| !name.is_empty())
        .count()
}

fn lends_to_borrowing_flat_map(names: &[&str]) -> usize {
    names
        .iter()
        .map(|name| name.to_string())
        .collect::<Vec<_>>()
        .iter()
        .flat_map(|name| name.chars())
        .filter(|letter| *letter == 'a')
        .count()
}

fn lends_to_outer_set(names: &[&str]) -> usize {
    let mut seen = HashSet::new();
    names
        .iter()
        .map(|name| name.to_string())
        .collect::<Vec<_>>()
        .iter()
        .filter(|name| seen.insert(name.as_str()))
        .count()
}

fn lends_to_outer_set_twin(names: &[&str], known: HashSet<&str>) -> usize {
    names
        .iter()
        .map(|name| name.to_string())
        .collect::<Vec<_>>()
        .iter()
        .filter(|name| known.contains(name.as_str()))
        .count()
}

fn lends_to_outer_cell(names: &[&str]) -> usize {
    let last = Cell::new("");
    names
        .iter()
        .map(|name| name.to_string())
        .collect::<Vec<_>>()
        .iter()
        .filter(|name| last.replace(name.as_str()) != "")
        .count()
}

fn lends_borrowed_items(text: &str) -> usize {
    text.split(',')
        .collect::<Vec<_>>()
        .iter()
        .copied()
        .filter(|part| !part.is_empty())
        .count()
}

fn lends_to_function(text: &str) -> String {
    text.split(',')
        .collect::<Vec<_>>()
        .iter()
        .map(ToString::to_string)
        .collect()
}

fn lends_longest(names: &[&str]) -> usize {
    names
        .iter()
        .map(|name| name.to_string())
        .collect::<Vec<_>>()
        .iter()
        .max()
        .map_or(0, |name| name.len())
}

// The other iterator still yields `&String`, so an owned item cannot sit beside
// it.
fn lends_beside_borrowed(names: &[&str], extra: &[String]) -> usize {
    names
        .iter()
        .map(|name| name.to_string())
        .collect::<Vec<_>>()
        .iter()
        .chain(extra.iter())
        .map(|name| name.len())
        .sum()
}

fn lends_beside_borrowed_twin(names: &[&str], extra: usize) -> usize {
    names
        .iter()
        .map(|name| name.to_string())
        .collect::<Vec<_>>()
        .iter()
        .skip(extra)
        .map(|name| name.len())
        .sum()
}

fn lends_to_comparison(names: &[&str], wanted: &[String]) -> bool {
    names
        .iter()
        .map(|name| name.to_string())
        .collect::<Vec<_>>()
        .iter()
        .eq(wanted.iter())
}

// Code outside the chain can depend on the `Vec`, as `looped_over` does when it
// removes from the map its keys came from, so these stay quiet.

fn bound_to_name(ids: &[u32]) -> u32 {
    let shifted = ids.iter().map(|id| *id + 1).collect::<Vec<_>>().into_iter();
    shifted.sum()
}

fn passed_to_call(ids: &[u32], totals: &mut Vec<u32>) {
    totals.extend(ids.iter().map(|id| *id + 1).collect::<Vec<_>>().into_iter());
}

fn looped_over(map: &mut HashMap<u32, String>) {
    for key in map.keys().copied().collect::<Vec<_>>().into_iter() {
        map.remove(&key);
    }
}

// Callers see the declared return type, so the collect is avoidable only when the
// lazy iterator satisfies that type too.

fn named_type(ids: &[u32]) -> std::vec::IntoIter<u32> {
    ids.iter().map(|id| *id + 1).collect::<Vec<_>>().into_iter()
}

fn named_type_twin(ids: &[u32]) -> impl Iterator<Item = u32> {
    ids.iter()
        .map(|id| *id + 1)
        .collect::<Vec<_>>()
        .into_iter()
        .filter(|id| *id > 3)
}

fn promises_both_ends(map: &HashMap<u32, String>) -> impl DoubleEndedIterator<Item = u32> {
    map.keys().copied().collect::<Vec<_>>().into_iter()
}

fn promises_both_ends_twin(ids: &[u32]) -> impl DoubleEndedIterator<Item = u32> {
    ids.iter().copied().collect::<Vec<_>>().into_iter()
}

fn returns_twice(ids: &[u32]) -> impl Iterator<Item = u32> {
    if ids.is_empty() {
        return vec![0].into_iter();
    }
    ids.iter().copied().collect::<Vec<_>>().into_iter()
}

fn borrows_owned_parameter(ids: Vec<u32>) -> impl Iterator<Item = u32> {
    ids.iter().copied().collect::<Vec<_>>().into_iter()
}

fn borrows_owned_parameter_twin(ids: Vec<u32>) -> impl Iterator<Item = u32> {
    ids.into_iter()
        .map(|id| id + 1)
        .collect::<Vec<_>>()
        .into_iter()
}

fn captures_local(ids: &[u32]) -> impl Iterator<Item = u32> {
    let offset = ids.len() as u32;
    ids.iter()
        .map(|id| *id + offset)
        .collect::<Vec<_>>()
        .into_iter()
}

fn captures_local_twin(ids: &[u32]) -> impl Iterator<Item = u32> {
    let offset = ids.len() as u32;
    ids.iter()
        .map(move |id| *id + offset)
        .collect::<Vec<_>>()
        .into_iter()
}

fn matches_borrowed_items(ids: &[Option<u32>]) -> impl Iterator<Item = u32> {
    ids.iter()
        .map(|id| match id {
            Some(id) => *id,
            None => 0,
        })
        .collect::<Vec<_>>()
        .into_iter()
}

fn borrows_temporary(text: &str) -> impl Iterator<Item = u32> {
    vec![text.len() as u32, 1]
        .iter()
        .copied()
        .collect::<Vec<_>>()
        .into_iter()
}

static IDS: [u32; 2] = [1, 2];

fn borrows_static() -> impl Iterator<Item = u32> {
    IDS.iter().copied().collect::<Vec<_>>().into_iter()
}

fn borrows_through_binding(text: &str) -> impl Iterator<Item = String> {
    let upper = text.to_uppercase();
    let parts = upper.split(',');
    parts
        .map(|part| part.to_string())
        .collect::<Vec<_>>()
        .into_iter()
}

fn promises_static(ids: &[u32]) -> impl Iterator<Item = u32> + 'static {
    ids.iter().copied().collect::<Vec<_>>().into_iter()
}

fn promises_static_twin(ids: Vec<u32>) -> impl Iterator<Item = u32> + 'static {
    ids.into_iter()
        .map(|id| id + 1)
        .collect::<Vec<_>>()
        .into_iter()
}

// The closure's signature names a lifetime, but the closure holds no borrow.
fn promises_static_labels(ids: Vec<u32>) -> impl Iterator<Item = &'static str> + 'static {
    ids.into_iter()
        .map(|id| if id > 1 { "many" } else { "one" })
        .collect::<Vec<_>>()
        .into_iter()
}

fn promises_static_generic<T: ToString>(items: Vec<T>) -> impl Iterator<Item = String> + 'static {
    items
        .into_iter()
        .map(|item| item.to_string())
        .collect::<Vec<_>>()
        .into_iter()
}

fn captures_nothing(ids: &[u32]) -> impl Iterator<Item = u32> + use<> {
    ids.iter().copied().collect::<Vec<_>>().into_iter()
}

fn promises_one_of_two<'a, 'b>(
    ids: &'a [u32],
    others: &'b [u32],
) -> impl Iterator<Item = u32> + 'a {
    others.iter().copied().collect::<Vec<_>>().into_iter()
}

struct Store {
    ids: Vec<u32>,
}

impl Store {
    fn ids(&self) -> impl Iterator<Item = u32> {
        self.ids.iter().copied().collect::<Vec<_>>().into_iter()
    }

    fn into_ids(self) -> impl Iterator<Item = u32> {
        self.ids.iter().copied().collect::<Vec<_>>().into_iter()
    }
}

// A closure's return type has no signature to check.
fn returned_from_closure(groups: &[Vec<u32>]) -> usize {
    groups
        .iter()
        .flat_map(|group| {
            let ids = group;
            ids.iter().copied().collect::<Vec<_>>().into_iter()
        })
        .count()
}

async fn returned_from_async(ids: &[u32]) -> impl Iterator<Item = u32> {
    ids.iter().copied().collect::<Vec<_>>().into_iter()
}

// A collect can also convert or deduplicate the items, so the chain would give a
// different result without it.

struct Word(u32);

// This conversion drops items, so the chain after it sees fewer of them.
impl FromIterator<Word> for Vec<Ticket> {
    fn from_iter<I: IntoIterator<Item = Word>>(words: I) -> Self {
        let mut tickets = Vec::new();
        for word in words {
            if word.0 > 0 {
                tickets.push(Ticket {
                    slot: word.0 as usize,
                });
            }
        }
        tickets
    }
}

fn converts_items(words: Vec<Word>) -> usize {
    words
        .into_iter()
        .collect::<Vec<Ticket>>()
        .into_iter()
        .count()
}

fn removes_duplicates(ids: &[u32]) -> u32 {
    ids.iter()
        .copied()
        .collect::<HashSet<_>>()
        .into_iter()
        .sum()
}

// The iterator before the collect is a `vec::IntoIter` too, so even its own
// methods are there without it.
fn rebuilds_same_vec(ids: Vec<u32>) -> usize {
    ids.into_iter()
        .collect::<Vec<_>>()
        .into_iter()
        .as_slice()
        .len()
}

fn returns_named_type(ids: Vec<u32>) -> std::vec::IntoIter<u32> {
    ids.into_iter().collect::<Vec<_>>().into_iter()
}

macro_rules! shifted {
    ($ids:expr) => {
        $ids.iter()
            .map(|id| *id + 1)
            .collect::<Vec<_>>()
            .into_iter()
            .sum::<u32>()
    };
}

fn inside_macro(ids: &[u32]) -> u32 {
    shifted!(ids)
}

macro_rules! gathered {
    ($ids:expr) => {
        $ids.iter().copied().collect::<Vec<_>>()
    };
}

fn collected_by_macro(ids: &[u32]) -> u32 {
    gathered!(ids).into_iter().sum()
}

macro_rules! total {
    ($ids:expr) => {
        $ids.into_iter().sum::<u32>()
    };
}

fn consumed_by_macro(ids: &[u32]) -> u32 {
    total!(ids.iter().copied().collect::<Vec<_>>())
}

fn updates_last_with_clone_from(last: &mut u32) -> u32 {
    (1..4)
        .map(|number| {
            last.clone_from(&number);
            number
        })
        .collect::<Vec<_>>()
        .into_iter()
        .take(1)
        .sum()
}

fn updates_last_with_clone_into(last: &mut u32) -> u32 {
    (1_u32..4)
        .map(|number| {
            number.clone_into(last);
            number
        })
        .collect::<Vec<_>>()
        .into_iter()
        .take(1)
        .sum()
}

fn filtered_bounds() -> (usize, Option<usize>) {
    (0..4)
        .filter(|number| *number < 2)
        .collect::<Vec<_>>()
        .into_iter()
        .size_hint()
}

fn filtered_bounds_after_skip() -> (usize, Option<usize>) {
    (0..4)
        .filter(|number| *number < 2)
        .collect::<Vec<_>>()
        .iter()
        .skip(1)
        .size_hint()
}

struct Total(u32);

impl<'a> std::iter::Sum<&'a u32> for Total {
    fn sum<I: Iterator<Item = &'a u32>>(numbers: I) -> Self {
        Self(numbers.sum())
    }
}

impl<'a> std::iter::Product<&'a u32> for Total {
    fn product<I: Iterator<Item = &'a u32>>(numbers: I) -> Self {
        Self(numbers.product())
    }
}

fn sums_references_only() -> Total {
    (1_u32..4).collect::<Vec<_>>().iter().sum()
}

fn multiplies_references_only() -> Total {
    (1_u32..4).collect::<Vec<_>>().iter().product()
}

fn sums_references_only_twin() -> u32 {
    (1_u32..4).collect::<Vec<_>>().iter().sum()
}

fn multiplies_references_only_twin() -> u32 {
    (1_u32..4).collect::<Vec<_>>().iter().product()
}

fn first_owned_pair(pairs: &[(String, &str)]) -> Option<(String, String)> {
    pairs
        .iter()
        .map(|(key, value)| (key.clone(), (*value).to_owned()))
        .collect::<Vec<_>>()
        .into_iter()
        .next()
}

fn sums_references_after_skip() -> Total {
    (1_u32..4).collect::<Vec<_>>().iter().skip(1).sum()
}

fn multiplies_references_after_skip() -> Total {
    (1_u32..4).collect::<Vec<_>>().iter().skip(1).product()
}

fn sums_after_skip_into_u32() -> u32 {
    (1_u32..4).collect::<Vec<_>>().iter().skip(1).sum()
}

fn multiplies_after_skip_into_u32() -> u32 {
    (1_u32..4).collect::<Vec<_>>().iter().skip(1).product()
}

fn sums_filtered_references() -> Total {
    (1_u32..4)
        .collect::<Vec<_>>()
        .iter()
        .filter(|number| number.is_power_of_two())
        .sum()
}

fn sums_filtered_references_twin() -> u32 {
    (1_u32..4)
        .collect::<Vec<_>>()
        .iter()
        .filter(|number| number.is_power_of_two())
        .sum()
}

fn multiplies_references_after_take_while() -> Total {
    (1_u32..4)
        .collect::<Vec<_>>()
        .iter()
        .take_while(|number| **number < 3)
        .product()
}

fn multiplies_references_after_take_while_twin() -> u32 {
    (1_u32..4)
        .collect::<Vec<_>>()
        .iter()
        .take_while(|number| **number < 3)
        .product()
}

fn main() {}
