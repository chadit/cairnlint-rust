<!-- dotai-review-ledger -->
## Review ledger

What each finding on this PR was answered with. A finding declined 2 times goes to an arbiter and is not raised again by either side. A finding the worker agreed with but was refused an operation for goes back to it, and to you after 2 refusals. Resolve a thread to close its finding. A settled finding leaves this file 14 days after it closed.

| Finding | Where | Declines | Disposition | State | Last answer |
| --- | --- | --- | --- | --- | --- |
| [`src-intermediate-collect-rs-007ed0cd32ee`](https://github.com/chadit/cairnlint-rust/pull/4#discussion_r5035608981) | src/intermediate_collect.rs:216<br>        let lazy_args = self.without_vec(cx.tcx, vec_args); | 0 | accepted | unresolved | The trait check now uses the original iterator for direct reductions. |
| [`src-intermediate-collect-rs-67bbef57499e`](https://github.com/chadit/cairnlint-rust/pull/4#discussion_r5035608951) | src/intermediate_collect.rs:215<br>        let vec_args = typeck.node_args(stage.hir_id); | 0 | accepted | unresolved | The filtered range reports a lower bound of 2 after collection and 0 without it. |
| `src-lib-rs-090e23e2d695` | not on a changed line | 0 | dropped | unresolved | The three private modules match this crate's layout, where lib.rs only registers the lint and the helper analyses stay sibling files, so a single importer is... |
| [`src-lib-rs-4347e4265fdf`](https://github.com/chadit/cairnlint-rust/pull/4#discussion_r5035608993) | src/lib.rs:36<br>mod borrows; | 1 | declined | unresolved | The Rust module rule calls for one responsibility per module, and these checks have separate jobs even with one caller. |
| `src-pure-iterator-rs-636b6fc9edbe` | not on a changed line | 0 | dropped | unresolved | 'Batch(Vecu32)' fails the item-drop check on the outer 'vec::IntoIterBatch', so this chain is not treated as pure and the collect is not removed. |
| [`src-pure-iterator-rs-c43e65e45516`](https://github.com/chadit/cairnlint-rust/pull/4#discussion_r5035608943) | src/pure_iterator.rs:210<br>    cx.tcx.is_lang_item(owner, LangItem::Clone) | 0 | accepted | unresolved | The mutating methods now prevent the warning when a lazy chain could skip writes. |

<details>
<summary>Machine-readable state, read by the review scripts</summary>

```json
{
  "findings": {
    "src-intermediate-collect-rs-007ed0cd32ee": {
      "anchor": "src/intermediate_collect.rs:b75c5eca3b330b94",
      "appealed": false,
      "arbiter_side": "",
      "blocked": 0,
      "closed_at": "2026-12-23T16:54:29.795990+00:00",
      "comment_id": 5035608981,
      "declines": 0,
      "line": 216,
      "path": "src/intermediate_collect.rs",
      "quote": "        let lazy_args = self.without_vec(cx.tcx, vec_args);",
      "raised_at": "c5fc2ab5912fc3cd84e2ffc2c3a2a01a2ba5f3cd",
      "reason": "The trait check now uses the original iterator for direct reductions.",
      "recovered": false,
      "resolved": false,
      "resolved_at": "",
      "resolved_by": "",
      "status": "accepted",
      "thread_id": "PRRT_kwDOV0wAQ87INbOG",
      "url": "https://github.com/chadit/cairnlint-rust/pull/4#discussion_r5035608981"
    },
    "src-intermediate-collect-rs-67bbef57499e": {
      "anchor": "src/intermediate_collect.rs:f7124eaba7536668",
      "appealed": false,
      "arbiter_side": "",
      "blocked": 0,
      "closed_at": "2026-12-23T16:54:29.796020+00:00",
      "comment_id": 5035608951,
      "declines": 0,
      "line": 215,
      "path": "src/intermediate_collect.rs",
      "quote": "        let vec_args = typeck.node_args(stage.hir_id);",
      "raised_at": "c5fc2ab5912fc3cd84e2ffc2c3a2a01a2ba5f3cd",
      "reason": "The filtered range reports a lower bound of 2 after collection and 0 without it.",
      "recovered": false,
      "resolved": false,
      "resolved_at": "",
      "resolved_by": "",
      "status": "accepted",
      "thread_id": "PRRT_kwDOV0wAQ87INbN-",
      "url": "https://github.com/chadit/cairnlint-rust/pull/4#discussion_r5035608951"
    },
    "src-lib-rs-090e23e2d695": {
      "anchor": "",
      "appealed": false,
      "arbiter_side": "worker",
      "blocked": 0,
      "closed_at": "2026-12-23T16:42:33.817598+00:00",
      "comment_id": 0,
      "declines": 0,
      "line": 0,
      "path": "",
      "quote": "",
      "raised_at": "c5fc2ab5912fc3cd84e2ffc2c3a2a01a2ba5f3cd",
      "reason": "The three private modules match this crate's layout, where lib.rs only registers the lint and the helper analyses stay sibling files, so a single importer is...",
      "recovered": false,
      "resolved": false,
      "resolved_at": "",
      "resolved_by": "",
      "status": "dropped",
      "thread_id": "",
      "url": ""
    },
    "src-lib-rs-4347e4265fdf": {
      "anchor": "src/lib.rs:65af4670dda73532",
      "appealed": false,
      "arbiter_side": "",
      "blocked": 0,
      "closed_at": "",
      "comment_id": 5035608993,
      "declines": 1,
      "line": 36,
      "path": "src/lib.rs",
      "quote": "mod borrows;",
      "raised_at": "c5fc2ab5912fc3cd84e2ffc2c3a2a01a2ba5f3cd",
      "reason": "The Rust module rule calls for one responsibility per module, and these checks have separate jobs even with one caller.",
      "recovered": false,
      "resolved": false,
      "resolved_at": "",
      "resolved_by": "",
      "status": "declined",
      "thread_id": "PRRT_kwDOV0wAQ87INbOK",
      "url": "https://github.com/chadit/cairnlint-rust/pull/4#discussion_r5035608993"
    },
    "src-pure-iterator-rs-636b6fc9edbe": {
      "anchor": "",
      "appealed": false,
      "arbiter_side": "worker",
      "blocked": 0,
      "closed_at": "2026-12-23T16:42:33.817564+00:00",
      "comment_id": 0,
      "declines": 0,
      "line": 0,
      "path": "",
      "quote": "",
      "raised_at": "c5fc2ab5912fc3cd84e2ffc2c3a2a01a2ba5f3cd",
      "reason": "'Batch(Vecu32)' fails the item-drop check on the outer 'vec::IntoIterBatch', so this chain is not treated as pure and the collect is not removed.",
      "recovered": false,
      "resolved": false,
      "resolved_at": "",
      "resolved_by": "",
      "status": "dropped",
      "thread_id": "",
      "url": ""
    },
    "src-pure-iterator-rs-c43e65e45516": {
      "anchor": "src/pure_iterator.rs:bb5ece67ba1fce3b",
      "appealed": false,
      "arbiter_side": "",
      "blocked": 0,
      "closed_at": "2026-12-23T16:54:29.796058+00:00",
      "comment_id": 5035608943,
      "declines": 0,
      "line": 210,
      "path": "src/pure_iterator.rs",
      "quote": "    cx.tcx.is_lang_item(owner, LangItem::Clone)",
      "raised_at": "c5fc2ab5912fc3cd84e2ffc2c3a2a01a2ba5f3cd",
      "reason": "The mutating methods now prevent the warning when a lazy chain could skip writes.",
      "recovered": false,
      "resolved": false,
      "resolved_at": "",
      "resolved_by": "",
      "status": "accepted",
      "thread_id": "PRRT_kwDOV0wAQ87INbN4",
      "url": "https://github.com/chadit/cairnlint-rust/pull/4#discussion_r5035608943"
    }
  },
  "schema": "dotai.review_ledger.v2"
}
```

</details>