#![allow(dead_code, unused_variables)]

// Before edition 2024 a returned `impl Trait` captures only the lifetimes its
// bounds name, so the lazy iterator needs `+ '_`, which callers can notice.

fn args(list: &[String]) -> impl Iterator<Item = String> {
    list.iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .into_iter()
}

fn args_captured(list: &[String]) -> impl Iterator<Item = String> + '_ {
    list.iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .into_iter()
}

fn args_owned(list: Vec<&str>) -> impl Iterator<Item = usize> {
    list.into_iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .into_iter()
        .map(|s| s.len())
}

fn ids_owned(ids: Vec<u32>) -> impl Iterator<Item = u32> {
    ids.into_iter()
        .map(|id| id + 1)
        .collect::<Vec<_>>()
        .into_iter()
}

struct Store<'a> {
    names: &'a [String],
}

impl<'a> Store<'a> {
    // The lifetime comes from the impl, and the return type does not name it.
    fn names(self) -> impl Iterator<Item = String> {
        self.names
            .iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>()
            .into_iter()
    }

    fn names_captured(self) -> impl Iterator<Item = String> + 'a {
        self.names
            .iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>()
            .into_iter()
    }
}

fn main() {}
