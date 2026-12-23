<!-- dotai-review-ledger -->
## Review ledger

What each finding on this PR was answered with. A finding declined 2 times goes to an arbiter and is not raised again by either side. A finding the worker agreed with but was refused an operation for goes back to it, and to you after 2 refusals. Resolve a thread to close its finding. A settled finding leaves this file 14 days after it closed.

| Finding | Where | Declines | Disposition | State | Last answer |
| --- | --- | --- | --- | --- | --- |
| [`src-intermediate-collect-rs-007ed0cd32ee`](https://github.com/chadit/cairnlint-rust/pull/4#discussion_r5035903091) | src/intermediate_collect.rs:225<br>            Some("sum" \| "product") if self.lends_items && vec_args.type_at(0) == self.vec_iter => { | 0 | accepted | resolved (reviewer) | The lint checks the owned item type after adapters that preserve the borrowed item type. |
| [`src-intermediate-collect-rs-5bdc622c4fb6`](https://github.com/chadit/cairnlint-rust/pull/4#discussion_r5036272727) | src/intermediate_collect.rs:232<br>                    && get_iterator_item_ty(cx, vec_args.type_at(0)) | 0 | accepted | unresolved | The reduction check keeps the result type and replaces the whole receiver with the original iterator. |
| [`src-intermediate-collect-rs-67bbef57499e`](https://github.com/chadit/cairnlint-rust/pull/4#discussion_r5035608951) | src/intermediate_collect.rs:215<br>        let vec_args = typeck.node_args(stage.hir_id); | 0 | accepted | unresolved | The filtered range reports a lower bound of 2 after collection and 0 without it. |
| [`src-intermediate-collect-rs-948219b83ca9`](https://github.com/chadit/cairnlint-rust/pull/4#discussion_r5036272740) | src/intermediate_collect.rs:233<br>                        == get_iterator_item_ty(cx, self.vec_iter) => | 0 | accepted | unresolved | The new tests reproduced both missing warnings and now pass for both result types. Full validation passed. |
| `src-lib-rs-090e23e2d695` | not on a changed line | 0 | dropped | unresolved | The three private modules match this crate's layout, where lib.rs only registers the lint and the helper analyses stay sibling files, so a single importer is... |
| [`src-lib-rs-4347e4265fdf`](https://github.com/chadit/cairnlint-rust/pull/4#discussion_r5035608993) | src/lib.rs:36<br>mod borrows; | 1 | accepted | resolved (reviewer) | Both checks have one importer and now live there as private helpers. |
| `src-pure-iterator-rs-636b6fc9edbe` | not on a changed line | 0 | dropped | unresolved | 'Batch(Vecu32)' fails the item-drop check on the outer 'vec::IntoIterBatch', so this chain is not treated as pure and the collect is not removed. |
| [`src-pure-iterator-rs-c43e65e45516`](https://github.com/chadit/cairnlint-rust/pull/4#discussion_r5035608943) | src/pure_iterator.rs:210<br>    cx.tcx.is_lang_item(owner, LangItem::Clone) | 0 | accepted | resolved (reviewer) | The mutating methods now prevent the warning when a lazy chain could skip writes. |

<details>
<summary>Machine-readable state, read by the review scripts</summary>

```json
{
  "findings": {
    "src-intermediate-collect-rs-007ed0cd32ee": {
      "anchor": "src/intermediate_collect.rs:0a6208871d507190",
      "appealed": false,
      "arbiter_side": "",
      "blocked": 0,
      "closed_at": "2026-12-23T16:54:29.795990+00:00",
      "comment_id": 5035903091,
      "declines": 0,
      "line": 225,
      "path": "src/intermediate_collect.rs",
      "quote": "            Some(\"sum\" | \"product\") if self.lends_items && vec_args.type_at(0) == self.vec_iter => {",
      "raised_at": "59290428cf398fb23adedba1508096043bf3c0f4",
      "reason": "The lint checks the owned item type after adapters that preserve the borrowed item type.",
      "recovered": false,
      "resolved": true,
      "resolved_at": "3a8371bd944c2fe0b0dbf0678d16ad0cda4086ea",
      "resolved_by": "reviewer",
      "status": "accepted",
      "thread_id": "PRRT_kwDOV0wAQ87IOGIa",
      "url": "https://github.com/chadit/cairnlint-rust/pull/4#discussion_r5035903091"
    },
    "src-intermediate-collect-rs-5bdc622c4fb6": {
      "anchor": "src/intermediate_collect.rs:b5a3386339eed8e1",
      "appealed": false,
      "arbiter_side": "",
      "blocked": 0,
      "closed_at": "2026-12-23T17:46:36.208147+00:00",
      "comment_id": 5036272727,
      "declines": 0,
      "line": 232,
      "path": "src/intermediate_collect.rs",
      "quote": "                    && get_iterator_item_ty(cx, vec_args.type_at(0))",
      "raised_at": "3a8371bd944c2fe0b0dbf0678d16ad0cda4086ea",
      "reason": "The reduction check keeps the result type and replaces the whole receiver with the original iterator.",
      "recovered": false,
      "resolved": false,
      "resolved_at": "",
      "resolved_by": "",
      "status": "accepted",
      "thread_id": "PRRT_kwDOV0wAQ87IO7Uq",
      "url": "https://github.com/chadit/cairnlint-rust/pull/4#discussion_r5036272727"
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
    "src-intermediate-collect-rs-948219b83ca9": {
      "anchor": "src/intermediate_collect.rs:e89c15e239250292",
      "appealed": false,
      "arbiter_side": "",
      "blocked": 0,
      "closed_at": "2026-12-23T17:46:36.208214+00:00",
      "comment_id": 5036272740,
      "declines": 0,
      "line": 233,
      "path": "src/intermediate_collect.rs",
      "quote": "                        == get_iterator_item_ty(cx, self.vec_iter) =>",
      "raised_at": "3a8371bd944c2fe0b0dbf0678d16ad0cda4086ea",
      "reason": "The new tests reproduced both missing warnings and now pass for both result types. Full validation passed.",
      "recovered": false,
      "resolved": false,
      "resolved_at": "",
      "resolved_by": "",
      "status": "accepted",
      "thread_id": "PRRT_kwDOV0wAQ87IO7Uz",
      "url": "https://github.com/chadit/cairnlint-rust/pull/4#discussion_r5036272740"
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
      "closed_at": "2026-12-23T17:16:20.465961+00:00",
      "comment_id": 5035608993,
      "declines": 1,
      "line": 36,
      "path": "src/lib.rs",
      "quote": "mod borrows;",
      "raised_at": "c5fc2ab5912fc3cd84e2ffc2c3a2a01a2ba5f3cd",
      "reason": "Both checks have one importer and now live there as private helpers.",
      "recovered": false,
      "resolved": true,
      "resolved_at": "3a8371bd944c2fe0b0dbf0678d16ad0cda4086ea",
      "resolved_by": "reviewer",
      "status": "accepted",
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
      "resolved": true,
      "resolved_at": "59290428cf398fb23adedba1508096043bf3c0f4",
      "resolved_by": "reviewer",
      "status": "accepted",
      "thread_id": "PRRT_kwDOV0wAQ87INbN4",
      "url": "https://github.com/chadit/cairnlint-rust/pull/4#discussion_r5035608943"
    }
  },
  "schema": "dotai.review_ledger.v2"
}
```

</details>