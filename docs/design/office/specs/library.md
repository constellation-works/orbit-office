---
type: design
summary: "Spec: Library — layout, sources, knowledge pages, artifacts and frictions"
last_validated: 2026-11-03
last_updated: 2026-11-03
---

# Spec: Library

The Library is the user's durable memory: what came in (sources), what is
understood (knowledge), and what went out (artifacts). Markdown is the
source of truth; every claim is citable to an anchor in a source.

Source: spec §6.1–§6.5.

## Layout

```
library/
  sources/<kind>/YYYY/MM/<source-id>/
    source.md            # frontmatter + normalized, anchorable text
    original.<ext>       # raw upload: m4a, wav, png, jpg, pdf, txt
    v2.md …              # corrections, as new versions (never overwrite)
  knowledge/
    domain/<slug>.md
    runbooks/<slug>.md
  artifacts/YYYY/MM/<artifact-id>/
    artifact.md          # frontmatter + summary (the body itself for text kinds)
    <files>              # report.md, draft.eml.md, script.py, data.csv, deck.pdf …
  proposals/                   # rendered evidence for each proposal (the record is the Orbit task)
    open/<proposal-id>.md                    # waiting for the user (Orbit `proposed`)
    accepted/YYYY/MM/<proposal-id>.md        # accepted (Orbit `done`), dated by closing
    dismissed/YYYY/MM/<proposal-id>.md       # dismissed (Orbit `rejected`), dated by closing
  .office/config.yaml          # Library settings: retention, sensitivity, packs, thresholds
  .office/templates/<name>.md  # About and How-to page templates (knowledge-templates.md)
  .gitignore                   # original.*, frames/ and .office/state/ (binaries and writer state are not tracked; binaries are pinned by sha256)
```

- Proposal pages are partitioned by status, in the app's words. A page
  moves when its proposal closes: `office.proposal-accept` and
  `office.proposal-reconcile` write it at its new path and remove the old
  one in one Library commit, adding an `## Outcome` section to a closed page
  ([proposals.md](./proposals.md#record-and-lifecycle)). Nothing links to a
  proposal page by path; lookups resolve by proposal id in any status folder
  and in the legacy flat `proposals/<proposal-id>.md` layout, which
  `office.proposal-reconcile` migrates.
- The index in `plugin_state/index.sqlite` (FTS5 plus link tables) is
  rebuildable at any time with `office.reindex`. Reindex rebuilds only
  after a complete scan: a missing layer is empty, and an enumeration
  failure leaves the previous index unchanged.
- A team's **shared library** is a separate git repository, cloned to
  `{{plugin_state}}/shared/repo/` and indexed as a read-only `shared` layer
  beside this one. Documents marked `shareable` are pushed to it, and
  colleagues' documents are read from it
  ([shared-library.md](./shared-library.md)).

## Git

- The Library is its own git repository at `library/`, created by
  `office.init`. The plugin commits there after each mutating tool call,
  so the history of every page is recoverable. Binaries (`original.*`),
  generated frames (`frames/`) and per-machine writer state
  (`.office/state/`: `index.sqlite` plus its `-shm`/`-wal`,
  `library.writer.lock`, `library.writer.owner.json` and the authored
  local calendar events under `local-calendar/`) are ignored by
  the Library's own `.gitignore`, and each binary is pinned by the
  `sha256` in its source's frontmatter. `.office/config.yaml` and
  `.office/templates/` stay tracked. Parse files an older build's scribe
  left under `.office/state/scribe/` stay on disk and are no longer read
  ([decision](../4_decisions.md#the-scribe-moved-to-constellation-worksscribe)).
- The workspace repository ignores `/library/`. Orbit refuses a plugin
  write grant on the workspace's `.git`, and plugin writes to tracked
  files in the primary checkout would fail running agent tasks with
  `primary_checkout_drift`, so the workspace repo cannot be the Library
  repo ([decision](../4_decisions.md#the-library-is-its-own-git-repository-and-knowledge-reaches-agents-as-task-artifacts)).

## Scaffolding: `office.init`

The standalone [`orbit-office init [path]` command](./install.md#orbit-office-init-path)
creates or repairs the workspace and calls `orbit tool run office.init` after
setting up git, registering the workspace and enabling its plugins. The install
script calls that same installed launcher; users run `orbit-office init` directly for
a second workspace or a repair. Fresh workspaces use the office preset to suppress Orbit developer defaults and enable the daily digest, KT inbox and signals routines; existing registered workspaces are not migrated. The app also calls `office.init` as the user from Today via `POST /api/setup` when `GET /api/setup` reports a missing Library. Disabled plugins and unregistered workspaces require `orbit-office init` instead. The plugin tool remains Library-only.

`office.init` (mutating, `mcp_scope: none`) does, in order:

1. Refuses if `library_dir` is not inside the granted write root
   (`{{workspace}}/library`) after resolving existing path components, if the
   destination itself is a symlink, if `{{workspace}}/library` is a symlink
   (the grant is the workspace's own directory, never a link target, so a
   nested `library_dir` such as `library/subdir` cannot reach through it),
   or if `git` is missing. Missing destination
   components are checked against their nearest existing ancestor before any
   Library or index is created.
2. Creates the layout directories, with a `.gitkeep` in each empty one.
3. Runs `git init` in `library/` if it is not already a repository.
4. Writes `.office/config.yaml` from the plugin's bundled default, and the
   `.gitignore` ensuring `original.*`, `frames/` and `.office/state/`.
   On an existing `.gitignore` it appends a missing `frames/` or
   `.office/state/` line while preserving all existing bytes (adding a
   separating newline when needed); an existing `.office/state` line
   without the trailing slash counts as present and is not duplicated.
5. Copies each bundled page template that is missing into
   `.office/templates/` ([knowledge-templates.md](./knowledge-templates.md#templates)).
   It writes no pages: About pages come from the onboarding interview and
   later sources, each citing its evidence.
6. Creates or migrates `plugin_state/index.sqlite`, moves any legacy
   `sources/YYYY/MM/<source-id>/` directories into
   `sources/<kind>/YYYY/MM/<source-id>/` (the kind from each source's
   frontmatter; the whole directory, with its originals and sidecars),
   then reindexes. The move is idempotent: a re-run moves nothing and
   makes no commit, and a source whose destination already exists is
   left in place. Reads accept the legacy layout until the move runs.
   It then moves each retired `note` source that is not private into the
   [decision ledgers](./decisions.md#retiring-sourcesnote), records its old
   id in the ledger's `moved_sources`, and removes its directory. This
   move is idempotent too: an id already in `moved_sources` is skipped,
   and a re-run with nothing left makes no commit.
7. Commits whatever it created ("Initialize the Library"). When
   `.office/state` is tracked, it removes that path from the index with
   `git rm -r --cached` and commits the removal together with the
   `.gitignore` change in one commit. The files stay on disk, and only
   `.office/state` is untracked.

After validating the requested path and git availability, init prepares the
plugin state directory and acquires `plugin_state/library.writer.lock` before
checking completeness or writing Library files. It holds that one lock through
scaffolding, any pending-write recovery, index creation/rebuild and the commit;
recovery and reindex reuse the guard rather than acquiring it again. If another
process holds the lock past its five-second deadline, init returns
`library_lock_timeout` without creating the Library layout, config, `.gitignore`,
repository or index.

It is idempotent: it creates only what is missing and never overwrites an
existing config, `.gitignore`, template or page. A Library is complete only
when its layout, repository, config, `.gitignore` (with `frames/` and
`.office/state/` present), index, every bundled template file, and no
tracked `.office/state` path are present. A second run on a complete
Library changes nothing and reports `already_initialized`. Copying a
missing bundled template lists that file in `created` and does not report
`already_initialized`. The result lists what was created.

Other tools open the store only after the same grant decision `office.init`
uses. A `library_dir` from plugin config (`context.config.library_dir`) or
the call context (`context.library_dir`) that is absolute, or relative and
resolves outside `{{workspace}}/library`, is refused with
`library_dir_outside_workspace` before any layout directory, index or lock
is created. The check is the physical path against that root, shared with
init, and it runs before the uninitialized-Library check. An escaped root
is therefore not created and is not reported as `library_not_initialized`.
`office.status` returns that error too, rather than `initialized: false`.

A root inside the grant still opens the store, which creates the layout
directories (`LibraryStore::open`, a safety net), but those tools never
write the config, run `git init` or commit outside their own change. A tool
that finds the Library uninitialized (no repository or no config) refuses
with `library_not_initialized` and names `office.init`. `office.status` does
not refuse a root inside the grant: an absent Library reads as
`initialized: false` with zero counts, but an invalid config or a pending
write is returned as its typed error (`invalid_library_setting`,
`library_write_pending`, `library_journal_invalid`), never as an
uninitialized Library.

Demo history goes in after `office.init`, through `office.capture` and
the other tools rather than by copying files, so the seeded Library has
real commits, a real index and real provenance.

## Sources

**Id:** `src-YYYYMMDD-<slug>`, made unique with a numeric suffix.

Sources live under `sources/<kind>/YYYY/MM/<source-id>/`, partitioned by
their immutable `kind` so different kinds are easy to distinguish and a
path stays stable. Citations and every lookup use the source id
(`src-…#Ln`), never the path: enumeration, listing, search and citation
resolution scan both this layout and the legacy
`sources/YYYY/MM/<source-id>/` layout by id, until `office.init`'s
migration (step 6 above) has moved a legacy source into its kind
directory.

The `decisions` kind is the one single-file layout:
`sources/decisions/<project>.md` and `sources/decisions/global.md`, one
append-only ledger per scope, id `decisions-<scope>`, one
`dec-<scope>-<n>` entry per line. Enumeration, the index, search,
`office.source-show` and citation resolution read it beside the other
layouts; entry ids and the old ids of migrated notes resolve to their
entries ([decisions.md](./decisions.md#decision-ledger)).

**`source.md` frontmatter:**

```yaml
id: src-20261028-acme-qbr
kind: meeting            # video | meeting | chat | email | doc | receipt | bill | conversation (decisions is a ledger, below)
title: Acme QBR
occurred_at: 2026-10-28T14:00:00-04:00
captured_at: 2026-10-28T15:02:11-04:00
captured_by: upload      # upload | paste | routine | orchestrator | transcript-extractor
orchestrator: null      # conversation provider, e.g. claude; nullable on existing sources
model: null             # exact conversation model id, separate from the extractor
session_id: null        # provider session id; nullable on existing sources
origin: "Zoom recording, uploaded"     # free text: "Slack #pricing, pasted"
participants: [Jane Park (Acme), Daniel]
event: { key: "<event-key>", series: "<series-uid>" } # event-backed meetings only
sensitivity: normal      # normal | private
shareable: false         # pushed to the shared library; never with private (shared-library.md)
original: { file: original.m4a, sha256: …, bytes: 48211234, media_type: audio/mp4 }
derived_by: { transcription: { route: hosted, model: muse-voice-transcribe } }   # how the body was produced
version: 1
supersedes: null
retention: { original_until: 2027-01-26 }  # from config; null = keep
```

**Body: anchorable text.**

`office.source-show` preserves the display fields (`body` and its `text` alias,
optional anchor `span`, identity, original metadata and version), and adds
`derived_by`, `cited_by`, `chapters`, `frames` and `gotchas`. `derived_by` is the recorded
transcription/extraction/frame provenance; an unprocessed source returns `{}`.
`cited_by` contains `id`, `title` and `kind` for indexed Library backlinks
(sources, domain/runbook pages and artifacts), plus tasks tagged
`source:<source-id>`. Task lookup makes one `orbit.task.list` callback with that
exact tag and a 100-task cap, including terminal tasks. `cited_by_truncated`
reports an omitted task tail. A missing or refused callback session leaves
Library backlinks available and sets `task_citers_available: false`; consumers
must treat the task list as unknown. A malformed successful callback refuses
with `source_citers_invalid`.

`chapters` is empty without `chapters.md`; otherwise it parses the format
written by `office.extract` into `number`, `title`, `label` (`core` or
`tangent`), `start` (whole seconds) and a `#t=hh:mm:ss` anchor. An unreadable
or malformed sidecar refuses the read, with `invalid_chapters` for malformed
chapter data. The source body's anchor behavior is unchanged.

`frames` reads the persisted `frames.md` timeline into `time` (whole seconds),
`anchor`, generated PNG `file` and `text`. The file names follow the processing
order (`0000.png`, `0001.png`, …). `gotchas` reads only already extracted
`Gotcha: ` claims from `digest.json`, returning their text and citations.
The `summary` field contains the text of `summary.md` when present and is
null otherwise; the source body remains a separate field.
Use `document: summary` to select `summary.md` for `body`, `text` and `span`.
Line anchors (`#L<start>[-<end>]`) validate against the selected document;
`document: source` is the default and preserves transcript anchor behavior.
An absent selected summary refuses with `summary_missing`. The file driver
folds summary text into the source's search record, including after reindex,
without rewriting `source.md` or allocating another source id.

`office.capture` accepts `event_key` to copy the calendar occurrence's title,
start (`occurred_at`), attendee names and sensitivity into a `meeting` source.
The `event: {key, series}` mapping stores its occurrence key and series UID.
Those values replace caller-supplied metadata. An unknown key refuses with
`unknown_event`; event capture cannot append conversation entries and never
deduplicates, so several notes/transcripts may belong to one occurrence.
Uploaded VTT files import timestamped turns just like `transcript_path`.
Both lists are empty when their sidecars are absent; malformed sidecars refuse
the read rather than inventing display data.

Media is opt-in: `{"id":"<source-id>","media":"original"}` reads the
recorded original; `{"id":"<source-id>","media":"frame","frame":"0000.png"}`
reads a generated PNG under that source's `frames/`. Frame basenames have
4–10 digits; arbitrary paths are refused. The optional `media` response has
`name`, `media_type`, `bytes`, `content_base64`, `limit_bytes`, `too_large` and
`truncated`. The fixed cap is **524,288 raw bytes (512 KiB)**. Up to and including
the cap, base64 contains the complete file (at most 699,052 encoded characters).
Above it, `content_base64` is null and both flags are true; no partial media is
returned. Disk reads consume at most the cap plus one byte, regardless of the
frontmatter's claimed byte count, and verify the original's recorded digest
when returning its payload. Missing files return `source_media_unavailable`.
Media reads check the latest source and private-route policy under a
nonblocking shared writer lock; a live writer returns `library_writer_busy`.
They never create lock state. Private media follows
[the private-route rules](./models-and-privacy.md#what-private-changes).

`office.source-set-sensitivity` (mutating, `mcp_scope: none`) takes
`{"id":"<source-id>","sensitivity":"private"}` or `normal` and returns
`id`, `path`, `sensitivity` and `unshared`. Under the writer lock it updates the current
source's sensitivity, preserves unrelated metadata and body, reindexes and
commits once. Repeating the current value changes nothing and makes no commit.
Private-to-normal is refused with `sensitivity_downgrade_refused`, naming
`sensitivity`, and leaves the file, index and history unchanged. Unknown input
keys and sensitivity values are refused. Both tools have closed schemas;
their fixture conformance goldens replay offline with
`cargo test -p office-tools --lib tools::tests::show --locked`.
Setting `private` clears an existing true `shareable` field in the same commit and
reports `unshared: true` when approval was revoked (otherwise false) ([shared-library.md](./shared-library.md#the-shareable-field)).

- **Video:** the transcript as for a meeting, plus `frames.md` (frame readings, `#frame=00:12:31`) and `chapters.md` (`#chapter=3`) beside it ([kt-videos.md](./kt-videos.md#library-shape)).
- **Meeting:** one paragraph per speaker turn, prefixed with `[hh:mm:ss] Speaker:`, paragraphs separated by a blank line. The anchor is `#t=00:12:31`. The transcribe tool gives text-only replies stable positional timestamps within each chunk (see [kt-videos.md](./kt-videos.md#built-tool-contracts)); reported timestamps are shifted by the chunk offset. A chunk that reported turns contributes those turns, not a second copy of its text.

  Time anchors and source turns support hours above 99 and use checked `u64` seconds.
  A timestamp exceeding that range is refused as `anchor_invalid` by source-show
  and `unresolved_cite` by knowledge-write. An overflowing source turn is never
  treated as a valid location. Source spans compare seconds directly, without
  converting them to milliseconds.
- **Chat:** one line per message, `[timestamp] Author: text`. The anchor is `#L14-20`.
- **Email, doc:** paragraphs. The anchor is `#L…`. Converted documents add `#slide=<n>` (PowerPoint) and `#page=<n>` (PDF); conversions are in [library-bootstrap.md](./library-bootstrap.md#document-capture).
- **Digest:** any source may carry `digest.json` beside `source.md`: the per-source summary, subjects, cited claims, procedures and terms that the bootstrap's consolidation reads ([library-bootstrap.md](./library-bootstrap.md#stage-1-a-digest-per-source-cheap)).
- **Receipt, bill:** extracted fields as a YAML block plus the raw OCR text.
- **Decisions:** one ledger line per decision, `- <id> <time> #decision <JSON>` in the D13 schema; `#L<n>` anchors a ledger line, and an entry id cited bare or with `#L<n>` resolves to its verbatim quote ([decisions.md](./decisions.md#decision-ledger)).
- **Conversation:** the decision log of one orchestrator session: one timestamped line per decision, direction (verbatim), fact the user stated, action, open question, resolution or handoff, anchored `#L<n>`. It is append-only (`office.capture` with `append_to`), so nothing already recorded changes. The session-end cheap crew extracts transcript evidence; the orchestrator writes explicit resolutions ([sessions.md](./sessions.md#transcript-extraction)). Handoff entries are retired: capture refuses them ([sessions.md](./sessions.md#handoff)).

**Rules:**

- **Immutable versions.** Model transcription publishes `v1.md`, then corrections or additional completed chunks publish `v2.md`, `v3.md`, and so on, with `supersedes` set. Existing version files are never replaced. `source.md` is the materialized current view for display and indexing; its update and the new snapshot share one writer-locked journal decision. Citations name a version when it matters, otherwise the latest.
- **Dedupe.** If the `sha256` of the original, or of the normalized pasted text, matches an existing source, capture returns that source instead of creating a new one.
- **Paste capture.** When the user pastes external content into the orchestrator session (a Slack thread, an email), the skill has the agent call `office.capture` *before* acting on it, then cite the new source id in its reply. A paste names its `kind`: plain text with no kind (and no file, entries or `append_to` to infer one from) is refused with `source_kind_required`, which names `chat`, `email`, `doc` and the `decision` input. A decision goes in `office.capture`'s `decision` input, which appends one ledger entry ([decisions.md](./decisions.md#decision-ledger)); `kind: decisions` with text is refused with `decision_input_required`. Short directives typed by the user are not captured separately: they go in the `conversation` source.
- **Conversation sources.** The session-end extractor opens or updates one `conversation` source per transcript session, with nullable `orchestrator`, `model` and `session_id` provenance validated by the plugin. Directions and facts copy user evidence verbatim except credential scrubbing; ambiguous decisions remain open. Repeated session/hash inputs make no commit; changed transcripts bump `version`/`supersedes` and snapshot the previous source. Instead of an end-of-session summary, the scribe keeps the session's SCR current, and the next session starts from `office.session-brief`, which leads with the latest SCR ([sessions.md](./sessions.md)). The extractor's identity is `captured_by: transcript-extractor`, separate from the session provider/model. Definition registration and the constellation SessionEnd hook are deployment prerequisites; see the session spec.
- **Retention** is per kind (`retention.<kind>` and `sensitivity.<kind>` for each kind above plus `decisions`; a config written before the `note` kind was retired still loads, and `note` keys are ignored on read and refused on write) and shown on the Routines screen: for example, keep meeting transcripts forever and drop the audio after 90 days. Expiry deletes only the `original.*` file and records that in the frontmatter.

## Knowledge pages

```yaml
id: dom-project-acme-renewal   # dom- | rb-
type: domain                   # domain | runbook
template: project              # optional; see knowledge-templates.md
title: Acme renewal
aliases: [Acme renewal, the renewal]
summary: Acme's contract renews in March; Jane Park decides; price sensitivity high.
tags: [project:acme-renewal, client:acme]
cites:
  - src-20261028-acme-qbr#t=00:12:31
  - src-20261024-slack-pricing#L14-20
refs:                          # pointers, domain pages only
  - { label: Master services agreement, path: ~/Documents/Acme/MSA-2025.pdf }
  - { label: Renewal tickets, account: "jira:ACME" }
  - { label: QBR deck template, artifact: art-20261021-qbr-template }
related: [rb-client-qbr-prep, dom-client-acme, dom-person-jane-park]
updated_at: 2026-10-28T15:10:00-04:00
last_verified: 2026-10-28
status: current                # current | stale | retired
shareable: true                # optional; pushed to the shared library (shared-library.md)
```

- Claims in the body carry inline citations, for example `[src-…#t=00:12:31]`. The Source screen resolves these anchors in `/?source=<id>#t=hh:mm:ss` links. Line, frame and chapter fragments use the same query-selected screen.
- **Runbooks** add `inputs`, `steps` and `done_when` sections. These are what an implementing agent follows.
- **Templates.** A page may name the template it follows (`template: person`). Templates fix its id pattern and required sections, and decide when `office.attach` includes it. The bundled set and the onboarding interview that writes the first pages are in [knowledge-templates.md](./knowledge-templates.md).
- **Pointers** (files, links, contacts, templates, accounts) live in a domain page's `refs`, on the page about their subject, for example Jane Park's email on `dom-person-jane-park`. Each ref has one `path`, `url`, `contact`, `account` (`system:key`, such as `jira:ACME`) or `artifact` target. Never secrets. Contact values never reach a model ([knowledge-templates.md](./knowledge-templates.md#contact-details)).
- Knowledge may cite artifacts as well as sources, for example a research report's findings folded into a domain page. The artifact's own `cites` keep the chain back to evidence.
- **Writes** go through `office.knowledge-write` (`{"markdown": "<the whole page>"}`), which is hidden from MCP ([plugin-surface.md](./plugin-surface.md)). It writes `knowledge/domain/<id>.md` or `knowledge/runbooks/<id>.md`, replacing an existing page with that id, and commits once. A claim's extent is not machine-readable, so "every claim cites" is enforced by resolving every citation a page makes, not by refusing uncited sentences; the skill and the proposal review keep claims cited (user-authored pages may have none). Every check runs first, so a refusal writes and commits nothing. In order:
  1. **Frontmatter** (`invalid_frontmatter`, naming the field, never its value): only the fields above plus `sensitivity`, `shareable`, `as_of`, `performable`, `submission` and `scribe`; `id` is `dom-<slug>` or `rb-<slug>` and `title` is required; `type`, when present, is `domain` or `runbook` (else the id prefix decides); `status` is `current`, `stale` or `retired`; dates are `YYYY-MM-DD`; `related` holds page ids. The supported YAML is a flat mapping of plain or quoted scalars, inline `[…]` and `{…}` collections, indented block lists (of scalars, flow mappings or `key: value` items), one level of indented mapping (`submission`, `scribe`) and comments.
  2. **Template**, when the page names one ([knowledge-templates.md](./knowledge-templates.md#the-template-field-on-pages)).
  3. **Base rules:** the id prefix matches the type; `refs` only on domain pages, and `performable` (`agent` | `you`) and `submission` (`system`, `via: draft | gateway`, and `connection` for a gateway) only on runbooks; `scribe` (only `handoff: true | false`) only on `dom-scribe-rules` (still accepted, but no longer read); each ref has a `label`, exactly one target, and optionally `authoritative: true` and `as_of` (`account` is `system:key`, `artifact` an `art-` id, a `url` carries no credentials); no email address or phone number in the body (`contact_in_body`); at most 1,200 words of body (`page_too_long`); and a page tagged `policy`, or with a section whose `##` heading ends in `[policy]`, needs an `authoritative` ref and an `as_of` on that ref or the page (`policy_without_source`; [library-bootstrap.md](./library-bootstrap.md#page-rules)).
  4. **Sharing approval:** a boolean `shareable` defaults to false; true refuses private documents and unshared own citations (frontmatter, inline and artifact refs) before publication ([shared-library.md](./shared-library.md#the-shareable-field)).
  5. **Citations** (`unresolved_cite`): every frontmatter `cites` entry and every inline `[id#anchor]` (several may share brackets, separated by `;` or `,`) names a Library document of the kind its prefix says (`src-`, `SCR-`, `dec-`, `decisions-`, `dom-`, `rb-`, `art-`), never the page itself. A member-qualified citation (`<member>/<id>`) resolves against the read-only shared layer, or against the own document when the member equals `shared.member` ([shared-library.md](./shared-library.md#the-shared-layer)). A source cite needs an anchor present in that source's body: `t=hh:mm:ss` from the first speaker turn's timestamp to the last's, `L<n>` or `L<n>-<m>` within the body's lines (counted after the frontmatter, surrounding blank lines trimmed), or `slide=<n>`/`page=<n>` naming a `Slide <n>`/`Page <n>` heading. `frame=` and `chapter=` anchors are refused until `frames.md` and `chapters.md` are readable through the Library port. SCR files are resolved directly from their contained conversation paths, including v2 filenames, even before an index rebuild. SCR tag anchors use `T<n>` with a positive number and resolve an exact `- T<n>` entry in the SCR's `## Tags` section, outside fenced examples. A decision ledger entry (`dec-`) can be cited bare; an optional anchor addresses its quote. Other documents are cited without an anchor. Preference matter `cites` lists also participate in validation and indexing. Refs are pointers and are never resolved.
- **Reads:** `office.knowledge-show` (`{"id": "<page id>"}`, `page_not_found` otherwise) returns the page's model view, since it is visible to agents ([knowledge-templates.md](./knowledge-templates.md#contact-details)), and its back-links: the indexed sources, pages and artifacts whose frontmatter `cites` (bare or anchored) or `related` name it, each with `via: [cites, related]`. The model view is `office_core::domain::knowledge::Page::model_view`; `PageView::to_markdown` renders it for task attachments. The page carries `layer`, `shared_by` and `sha256`, the SHA-256 of the page file's exact bytes that `office.proposal-create` checks as `base_sha256` for a `knowledge_update` pin; it is returned for every page, including a private page whose body is withheld. A plain id prefers the own page, falling back to the shared page. `<member>/<id>` explicitly selects a shared page, or the own document for the configured member. `office.knowledge-list` includes both copies when present, each with the same fields. `office.source-show` and `office.artifact-show` return top-level `layer` and `shared_by`. Own documents always report `shared_by: null`.
- **Listing:** `office.knowledge-list` takes `{}` or `{"template":"<template name>"}`.
  It returns every matching page in `pages`, sorted by id, with `id`, nullable
  `template`, `title`, `summary`, `status` and `sensitivity`. It has no search
  query, default status filter or result cap; retired and untemplated pages
  are included. `missing_templates`, sorted by template name, contains
  `template`, fixed `id` and suggested `title` for installed bundled
  one-per-Library templates with no page. Presence is computed from all pages
  before the exact template filter is applied to both arrays. A template
  filter is a lowercase kebab-case name; an unknown name yields empty arrays.
  The read is all-or-nothing: an unreadable or invalid page or installed
  bundled template refuses the request, so an incomplete corpus cannot imply
  that a page is absent. The tool reads through Library ports and writes
  nothing. Contact refs and page bodies are not included.

The app browses the newest 100 matching outputs, grouped by kind and series.
A truncated listing is labeled “Showing the latest 100”; exact series and kind
filters narrow the read. Older outputs and series outside that window may not
appear in the unfiltered view.

### Document history

`office.knowledge-show`, `office.artifact-show` and `office.source-show` accept
an optional boolean `history`. Omitted or `false`, their responses are
unchanged and no history read is made. With `history: true`, they add:

```json
{"history":{"revisions":[{"commit":"<commit>","time":"<RFC 3339 timestamp>","summary":"<commit subject>"}],"total":1,"truncated":false}}
```

The Library port supplies newest-first commits for the resolved document path:
the knowledge page, source's `source.md`, or artifact's `artifact.md`.
At most 50 revisions are returned; `total` counts all document revisions and
`truncated` says whether more exist. An untracked document has an empty
revision list, total zero and no truncation. Author names and email addresses
are withheld. A history read failure fails the request instead of reporting an
empty history. Source anchors still select only the body span; history covers
the whole document. Artifact document history is separate from its existing
`series_history` and body `truncated` flag.

The list conformance golden replays through public dispatch with
`cargo test -p office-tools --test library_reads --locked`; the same suite checks
history at zero, one, 50 and 51 revisions for all three show tools.

## Artifacts

Artifacts are what the agents produce for the user: reports, docs, drafts,
scripts, data and reviews. A task's output is the record of one run. An
artifact is the durable, findable result, which later tasks build on.

**Id:** `art-YYYYMMDD-<slug>`. **`artifact.md` frontmatter:**

```yaml
id: art-20261029-acme-renewal-research
kind: report             # report | doc | draft | script | data | review | other
title: Acme renewal — competitor pricing research
summary: Three competitors undercut by 8–15%; recommends a two-year lock at current rate.
files: [report.md]       # one or more, beside artifact.md
task: <orbit-task-id>    # the task that produced it
produced_by: { crew: muse-wonder, runbook: rb-pricing-research, at: 2026-10-29T10:41:00-04:00 }
approved: { by: user, at: 2026-10-29T11:05:00-04:00, edited: false }   # edited = user changed it before approving; by: routine only for daily digest and meeting-prep reports
cites: [src-20261028-acme-qbr#t=00:12:31, dom-project-acme-renewal]
series: acme-renewal-research   # groups versions of the same deliverable
version: 1
supersedes: null
sensitivity: normal      # the strictest of what it cites
shareable: false         # optional; pushed to the shared library (shared-library.md)
tags: [client:acme]
```

Meeting-prep reports also carry `event_key`, the stable calendar event identity.
Routine approval for series `meeting-prep` requires that key, and publication
refuses a second report for the same key. Other artifacts omit this field.

**Lifecycle:**

1. **Produce.** The implementing agent writes its output as Orbit task artifacts (`orbit.task.artifact.put`, up to 1 MiB each), together with a manifest naming the kind, title and what it drew on. The agent never writes into the Library.
2. **Review.** The task lands in `review`, and the user sees the output under "Needs you".
3. **Promote.** Approval calls `office.artifact-promote`. It copies the task's output into `library/artifacts/…`, writes the frontmatter (task, producer, cites, whether the user edited it), indexes it and commits. Output that is rejected or never approved stays only on the Orbit task.
4. **Revise.** A re-run of the same deliverable (next week's report, a corrected draft) promotes a new artifact in the same `series` with `supersedes` set. Approved artifacts are never edited in place.

**Rules by kind:**

- **`draft`** (an email or message for someone else) records `sent_at` once the user sends it. In the current build, sending copies the draft to the clipboard.
- **`script`** in the shared layer is always refused by `office.script-run`; it must first be copied into the user's Library through a proposal. An own script is never run because it was promoted. A script runs only as a step of a routine or auto-task whose accepted proposal named it. That step pins the artifact version by `sha256` and runs inside Orbit's sandbox. That step calls `office.script-run`, which runs it with the install's pinned Python in its own run directory, offline, with dependencies fetched once at approval, and files its outputs for review ([scripts.md](./scripts.md)). Changing the script means a new version and a new proposal.
- **`review`** holds the generated reviews ([analytics-and-reviews.md](./analytics-and-reviews.md)).
- **`report`** in the series `digest-daily` is the daily digest, the one artifact promoted without review (`approved.by: routine`; [sessions.md](./sessions.md#daily-digest)).
- **`data`** (csv, json) records its schema in the summary, so later tasks can use it without opening it.

**Promotion contract.** `office.artifact-promote` takes
`{"task":"<id>","edited":false}` and an optional `manifest` task-artifact
path (default `artifact-manifest.json`). The MCP-hidden call is the user's
approval action; it accepts no approver, crew, version or approval timestamp
in input. The task must be in `review` or `done`. Its closed JSON manifest is:

```json
{
  "kind": "report",
  "title": "Renewal research",
  "summary": "Approved findings",
  "files": ["report.md", "data/prices.csv"],
  "series": "renewal-research",
  "cites": ["dom-project-acme-renewal"],
  "tags": ["client:acme"],
  "runbook": "rb-pricing-research",
  "sensitivity": "normal"
}
```

`kind`, `title`, `files` and `series` are required. The remaining fields
are optional; unknown fields are refused. Files name existing task artifacts
and keep their relative names inside the new artifact directory. Each file,
including the manifest, is at most 1 MiB. Text and base64-encoded binary
payloads are copied losslessly. Absolute paths, traversal, hidden components,
backslashes, duplicate names, file/directory conflicts and any companion
named `artifact.md` are refused. The manifest is metadata, not an output
file. A task with no artifacts returns `task_has_no_artifacts`; invalid
metadata returns `invalid_artifact`, oversized files `artifact_too_large`,
invalid payloads `artifact_payload_invalid`, and an unreviewable task
`task_not_reviewable`. All task files are read before publication, so a
callback failure writes nothing to the Library.

Promotion stamps `approved.by: user`, the current approval time, and `edited`
(default false). `produced_by.crew` and `produced_by.at` preserve the source
task's recorded crew and update timestamp; unknown values stay null. Its
runbook comes from the manifest. Cited documents must exist, and their
sensitivity raises the artifact's sensitivity when necessary. Version and
collision-free id allocation happen under the writer lock. A journal covers
the metadata and every file's exact bytes; recovery finishes that same
version and commit after an interruption. Older artifacts stay unchanged.
The shared domain refuses routine approval with
`artifact_routine_approval_refused` unless both kind `report` and series
`digest-daily` match, including when loading artifact frontmatter.

`office.artifact-show` takes `{"id":"art-YYYYMMDD-<slug>"}` or a member-qualified
artifact id (`<member>/art-YYYYMMDD-<slug>`) and returns the
complete artifact metadata, its Library-relative `path`, file `name`/`path`
pairs, `series_history` newest version first, and indexed `backlinks` with
the same shape as knowledge-show. For a `report` or `review`, it also
returns `body`: the text of the first Markdown companion, as written with
citations inline, bounded at 16,384 bytes and cut on a character boundary,
with `truncated: true` when it was cut (`false` otherwise). A companion
that is not valid UTF-8 (a binary artifact), another kind, or no Markdown
companion returns no `body`. A missing artifact returns
`artifact_not_found`. Companion files are listed, never executed or sent to
a model. Series enumeration is not limited by the search result cap.

`office.artifact-list` takes `{}` or any of `{"kind": "<kind>", "series":
"<series>", "limit": 20}` and returns the complete artifact inventory as
summaries, for the Library screen's "Outputs by kind and series" and the
Review screen. `kind` is one of `report`, `doc`, `draft`, `script`,
`data`, `review` or `other`; `series` is an exact series name; both
filters narrow the inventory before the limit. `limit` is 1–100 and
defaults to 20. Entries carry `id`, `kind`, `series`, `title`,
`approved_at` (the approval timestamp) and `sensitivity`, sorted newest
first by `approved_at` with the id breaking ties. The response's `total`
counts every matching artifact and `truncated` says whether the limit
cut the list. An unknown kind, an empty series, an out-of-range limit or
an unknown input key is refused with `invalid_argument`. The read is
all-or-nothing: an unreadable or invalid artifact document refuses the
request, so an incomplete corpus cannot imply that an output is absent.
The tool reads through Library ports and writes nothing.

The artifact conformance goldens include successful and refused requests.
Their source task and fixed clock are fixtures: run
`cargo test -p office-tools --test artifacts` to replay both files through
public dispatch with the Orbit and Library fakes, offline and without
secrets. They require that fixture setup when used in another harness.

**Compounding.** `office.attach` can attach earlier artifacts in the same
series, or approved artifacts of the same kind, as examples. Last quarter's
approved review, or the QBR deck the user accepted unedited, becomes the
template for the next one. This is the artifacts' part in "gets better
with time".

## Search and attaching to a task

**`office.search`** (read-only, workspace) is full-text search over the
index: `{"query": "<terms>"}` plus any of `kind` (`source`, `domain`,
`runbook`, `artifact`), `template` (pages that name it), `tag`, `series`,
`since` and `until` (`YYYY-MM-DD`, inclusive), `layer` (`own` or `shared`;
both when omitted) and `limit` (1–100, default 20). Each term must match, as a prefix, in a document's title, summary,
body or tags. Every filter narrows the results before the limit. A
document's date is its `occurred_at`, else `captured_at`, else
`updated_at`, else `last_verified`, else the date in a dated id
(`src-YYYYMMDD-…`, `art-YYYYMMDD-…`); a date filter excludes undated
documents. An empty or blank query, an unknown kind, a malformed date or
`since` after `until` is refused with `invalid_argument`. Hits carry `id`,
`kind`, `title`, `path`, a `snippet`, `layer` and, for shared documents,
`shared_by` (`null` for own documents). Source and artifact hits from the
clone have member-qualified ids; shared page hits keep their subject id.
Shared paths start with `shared/` and address the clone under plugin state.

**`office.attach`** (mutating, workspace) takes `{"task": "<id>"}` and
copies at most 8 Library files into that task as task artifacts at
`context/<library path>`. The task is read first with `orbit.task.show`;
an unknown task is refused with `task_not_found` before anything is read or
copied. Its title, description and tags drive the selection, and `text` and
`tags` in the input add to them. Picks fill the 8 slots in this order,
skipping repeats:

1. Pages by template attach policy, in the order of
   [knowledge-templates.md](./knowledge-templates.md#attach-policies):
   `always` (current pages only), `participants` (person pages whose title
   or an alias equals a participant of a `source:<id>` the task carries,
   ignoring a trailing `(Organization)`), `tagged` (pages carrying one of
   the task's tags) and `matched` (the glossary, when a `### Term` heading
   appears as a whole word in the source or the task text). Retired pages
   are never picked.
2. Runbooks the task names: `runbook:<id>` or `rb-…` tags, or `rb-…` ids in
   its text.
3. The task's sources (`source:<id>` tags).
4. Example artifacts in each `series:<name>` the task carries, newest first.
5. Index search hits for the task's title, then documents carrying each of
   its tags.
6. Pages `related` to a page already picked.

Each step also picks from the shared layer, and the user's own copy of a
page wins over the shared one
([shared-library.md](./shared-library.md#the-shared-layer)).
Search hits and related pages exclude domain pages whose template attaches
`never` (goals, rhythm, scribe rules). A knowledge page is copied as its model view
(`PageView::to_markdown`), so no `contact` ref value is attached; sources
and artifacts are copied as their `source.md` or `artifact.md`. `private`
documents are not attached and are listed in `omitted` with reason
`private`, as are candidates past the limit (`limit`). Page files that do
not parse are listed in `skipped`. A template that cannot be read or parsed
refuses the call with `template_invalid`.

Every file is read before the first copy, at one Library commit: attach
reads the repository's `HEAD` before and after, and refuses with
`library_changed`, copying nothing, if a write landed in between. Each copy
is staged in the Library's `.office/attach/` (never indexed or committed),
put with `orbit.task.artifact.put`, and its staging file removed
([decision](../4_decisions.md#office-attach-stages-its-copies-inside-the-library)).
A last artifact, `office-attach.json`, records the task, `library_commit`
and the attached files, including each file's `layer` (`own` or `shared`); the
response carries the same, plus `omitted` and `skipped`. With `dry_run: true` the call returns the selection and copies
nothing; without `task`, a dry run with `text` or `tags` previews a
selection without reading any task.

## Frictions

Frictions stay Orbit records (`orbit.friction.add` /
`orbit.friction.update`). The plugin adds a `cites` convention in the
friction body (source ids, task ids) and a `runbook` field when a runbook
fixes it. Re-implementing frictions in the plugin would duplicate a core
record.

Sharing approval is available through `office.share-set`; it changes only the field, commits once and makes repeated values a no-op. The artifact promotion manifest also accepts optional boolean `shareable` (default false), under the same privacy and citation rules. See [Shared Library](./shared-library.md) for the pure shared view and settings.
