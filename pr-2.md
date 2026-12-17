<!-- dotai-review-ledger -->
## Review ledger

What each finding on this PR was answered with. A finding declined 2 times goes to an arbiter and is not raised again by either side. A finding the worker agreed with but was refused an operation for goes back to it, and to you after 2 refusals. Resolve a thread to close its finding. A settled finding leaves this file 14 days after it closed.

| Finding | Where | Declines | Disposition | State | Last answer |
| --- | --- | --- | --- | --- | --- |
| [`src-stringified-error-rs-410e77e7e83a`](https://github.com/chadit/cairnlint-rust/pull/2#discussion_r4956530326) | src/stringified_error.rs:139<br>            Component::Alias(rigidity, alias) => Ty::new_alias(cx.tcx, rigidity, alias), | 0 | accepted | resolved (reviewer) |  |
| [`src-stringified-error-rs-530024fc4f5c`](https://github.com/chadit/cairnlint-rust/pull/2#discussion_r4956145118) | src/stringified_error.rs:97<br>    let borrows = error_ty.walk().any(\|arg\| arg.as_region().is_some()); | 0 | accepted | resolved (reviewer) | The UI cases distinguish borrowed errors from static sources. |
| [`src-stringified-error-rs-84e47bf8c0ec`](https://github.com/chadit/cairnlint-rust/pull/2#discussion_r4956530345) | src/stringified_error.rs:189<br>    result_error(cx, output).is_some_and(\|error\| error.is_lang_item(cx, LangItem::String)) | 0 | open | unresolved |  |
| [`src-stringified-error-rs-b5cb6aa3e622`](https://github.com/chadit/cairnlint-rust/pull/2#discussion_r4956145092) | src/stringified_error.rs:129<br>    if trait_method.is_local() { | 0 | accepted | resolved (reviewer) | The associated constant no longer triggers a function signature lookup. |
| [`src-stringified-error-rs-f75edf49db15`](https://github.com/chadit/cairnlint-rust/pull/2#discussion_r4956145128) | src/stringified_error.rs:138<br>        .walk() | 0 | accepted | resolved (reviewer) | A String on the success side no longer suppresses the warning. |

<details>
<summary>Machine-readable state, read by the review scripts</summary>

```json
{
  "findings": {
    "src-stringified-error-rs-410e77e7e83a": {
      "anchor": "src/stringified_error.rs:c8840133efcd2635",
      "appealed": false,
      "arbiter_side": "",
      "blocked": 0,
      "closed_at": "2026-12-17T17:57:43.334641+00:00",
      "comment_id": 4956530326,
      "declines": 0,
      "line": 139,
      "path": "src/stringified_error.rs",
      "quote": "            Component::Alias(rigidity, alias) => Ty::new_alias(cx.tcx, rigidity, alias),",
      "raised_at": "2182ff76df42ce1a450d144c36d970f7b85c8874",
      "reason": "",
      "recovered": false,
      "resolved": true,
      "resolved_at": "6a1201d7096753b04172a967dd4f0894e88fe616",
      "resolved_by": "reviewer",
      "status": "accepted",
      "thread_id": "PRRT_kwDOV0wAQ87FW1m1",
      "url": "https://github.com/chadit/cairnlint-rust/pull/2#discussion_r4956530326"
    },
    "src-stringified-error-rs-530024fc4f5c": {
      "anchor": "src/stringified_error.rs:9fbfdff185c3a40c",
      "appealed": false,
      "arbiter_side": "",
      "blocked": 0,
      "closed_at": "2026-12-17T02:30:26.652389+00:00",
      "comment_id": 4956145118,
      "declines": 0,
      "line": 97,
      "path": "src/stringified_error.rs",
      "quote": "    let borrows = error_ty.walk().any(|arg| arg.as_region().is_some());",
      "raised_at": "4ae58b24224bb0eec01ff0f894692f3fca17b8a0",
      "reason": "The UI cases distinguish borrowed errors from static sources.",
      "recovered": false,
      "resolved": true,
      "resolved_at": "2182ff76df42ce1a450d144c36d970f7b85c8874",
      "resolved_by": "reviewer",
      "status": "accepted",
      "thread_id": "PRRT_kwDOV0wAQ87FV9sM",
      "url": "https://github.com/chadit/cairnlint-rust/pull/2#discussion_r4956145118"
    },
    "src-stringified-error-rs-84e47bf8c0ec": {
      "anchor": "src/stringified_error.rs:f74ca1e83e5f1145",
      "appealed": false,
      "arbiter_side": "",
      "blocked": 0,
      "closed_at": "",
      "comment_id": 4956530345,
      "declines": 0,
      "line": 189,
      "path": "src/stringified_error.rs",
      "quote": "    result_error(cx, output).is_some_and(|error| error.is_lang_item(cx, LangItem::String))",
      "raised_at": "2182ff76df42ce1a450d144c36d970f7b85c8874",
      "reason": "",
      "recovered": false,
      "resolved": false,
      "resolved_at": "",
      "resolved_by": "",
      "status": "open",
      "thread_id": "PRRT_kwDOV0wAQ87FW1nB",
      "url": "https://github.com/chadit/cairnlint-rust/pull/2#discussion_r4956530345"
    },
    "src-stringified-error-rs-b5cb6aa3e622": {
      "anchor": "src/stringified_error.rs:e3658679b5a2a5bf",
      "appealed": false,
      "arbiter_side": "",
      "blocked": 0,
      "closed_at": "2026-12-17T02:30:26.652418+00:00",
      "comment_id": 4956145092,
      "declines": 0,
      "line": 129,
      "path": "src/stringified_error.rs",
      "quote": "    if trait_method.is_local() {",
      "raised_at": "4ae58b24224bb0eec01ff0f894692f3fca17b8a0",
      "reason": "The associated constant no longer triggers a function signature lookup.",
      "recovered": false,
      "resolved": true,
      "resolved_at": "2182ff76df42ce1a450d144c36d970f7b85c8874",
      "resolved_by": "reviewer",
      "status": "accepted",
      "thread_id": "PRRT_kwDOV0wAQ87FV9r4",
      "url": "https://github.com/chadit/cairnlint-rust/pull/2#discussion_r4956145092"
    },
    "src-stringified-error-rs-f75edf49db15": {
      "anchor": "src/stringified_error.rs:b88b90ba5b78a9b2",
      "appealed": false,
      "arbiter_side": "",
      "blocked": 0,
      "closed_at": "2026-12-17T02:30:26.652436+00:00",
      "comment_id": 4956145128,
      "declines": 0,
      "line": 138,
      "path": "src/stringified_error.rs",
      "quote": "        .walk()",
      "raised_at": "4ae58b24224bb0eec01ff0f894692f3fca17b8a0",
      "reason": "A String on the success side no longer suppresses the warning.",
      "recovered": false,
      "resolved": true,
      "resolved_at": "2182ff76df42ce1a450d144c36d970f7b85c8874",
      "resolved_by": "reviewer",
      "status": "accepted",
      "thread_id": "PRRT_kwDOV0wAQ87FV9sV",
      "url": "https://github.com/chadit/cairnlint-rust/pull/2#discussion_r4956145128"
    }
  },
  "schema": "dotai.review_ledger.v2"
}
```

</details>