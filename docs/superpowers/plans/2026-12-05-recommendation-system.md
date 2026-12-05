# Recommendation System Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Improve personalized picks and radio queue ranking using existing taste signals, recency, and artist diversity.

**Architecture:** Keep recommendation helpers in `server.py` to follow the current single-file design. Add pure score/selection helpers and route both home picks and background radio candidates through them. Keep `taste.json` unchanged; derive recency from existing history in memory.

**Tech Stack:** Python 3.14, pytest, existing Flask application.

**Spec:** `docs/superpowers/specs/2026-12-05-recommendation-system-design.md`

## Global Constraints
- Use local profile data and existing YouTube Music/Last.fm sources only.
- No new dependency, required service, persistence schema, or telemetry.
- Preserve manual requests, album/playlist playback, station playback, and API response shape.
- A 20-track recent window applies a noticeable but non-absolute artist-repeat penalty.
- Maintain backward compatibility with existing `taste.json`.

## Review Focus
- Missing artist/title/unknown duration: score neutrally, no crash. Test in Task 1.
- Empty/sparse candidate set: fill what is available without blocking playback. Test in Task 2.
- All candidates are the same artist: relax diversity constraints rather than return an incomplete queue. Test in Task 2.
- Unknown artist with matching genre tags: genre affinity can outrank irrelevant unknowns and carries truthful reason. Test in Task 1.
- Existing history unavailable or profile empty: no artificial penalty or accidental cross-profile data. Test in Task 1.

---

### Task 1: Taste score and recency signals

**Files:**
- Modify: `server.py` near `score_candidate_pick`
- Create: `tests/test_recommendations.py`

**Interfaces:**
- Add `recent_artist_counts(profile_name, limit=20) -> dict[str, int]`, derived only from profile-scoped persisted history. Global runtime history must not be attributed to an account unless playback items are explicitly tagged with their originating profile.
- Extend `score_candidate_pick(profile_name, pick, recent_counts=None) -> tuple[float, str]`; existing two-argument callers remain valid.

- [ ] **Step 1: Write behavior tests**
  Cover a liked artist outranking a neutral artist; a disliked artist ranking below neutral; matching cached genre tags helping unknown artists with a truthful reason; repeated recent artist penalized below an otherwise equal candidate with `reason == 'Недавно звучал этот артист'` when recency caused the demotion; empty history and missing artist/title remaining neutral and safe; and profile-specific recency not leaking across accounts; untagged global runtime deque items must be ignored, while tagged items count only for an exact matching `profile_name`.

- [ ] **Step 2: Run tests to observe expected failures**
  Run `python -m pytest tests/test_recommendations.py -q`.
  Expected: import/helper errors or assertions showing existing scorer ignores recency and existing playback state does not expose per-profile artist counts.

- [ ] **Step 3: Implement only required helpers/scoring**
  Use capped, logarithmic/linear bounded contributions so large histories cannot dominate artist affinity. Read history from existing profile-scoped `history_store`; deduplicate track IDs where appropriate; unknown metadata and empty histories produce zero recency penalty. Preserve the existing reason strings where still accurate.

- [ ] **Step 4: Run Task 1 tests**
  Run `python -m pytest tests/test_recommendations.py -q`.
  Expected: all Task 1 assertions pass.

### Task 2: Diversified candidate selection

**Files:**
- Modify: `server.py` near recommendation helpers
- Modify: `tests/test_recommendations.py`

**Interfaces:**
- Add `select_diverse_candidates(candidates, limit, recent_counts=None) -> list[dict]`; each candidate has a score supplied separately or as a private tuple, and is returned unchanged.

- [ ] **Step 1: Write selector tests**
  Verify it prefers higher quality subject to at most two same-artist items in a rolling five-slot window when alternatives exist; never emits duplicate video IDs; fills `limit` when all candidates share one artist or fewer candidates exist; preserves candidate objects/metadata; and selects on every fifth element selected by a single selector call, prefer an artist with a non-empty normalized name absent as a key from the profile's `taste.json` affinity map (a present zero-valued key is known), only when its score is no more than 1.0 point below the best remaining candidate. Candidates without artist metadata are not exploration candidates. Count only items selected by that selector invocation; preexisting/base/manual queue elements do not count. Reset the counter for each selector call and do not persist it.

- [ ] **Step 2: Run selector tests to observe expected failures**
  Run `python -m pytest tests/test_recommendations.py -q`.
  Expected: import error for selector or failing selection behavior.

- [ ] **Step 3: Implement deterministic greedy selector**
  At each slot choose the highest-scoring candidate not violating the short-window artist cap. If none qualifies, choose the highest remaining candidate to relax the constraint. Do not introduce randomness inside the selector.

- [ ] **Step 4: Run Task 1 and Task 2 tests**
  Run `python -m pytest tests/test_recommendations.py -q`.
  Expected: all tests pass.

### Task 3: Wire improved selection into home picks, radio expansion, and dismissal refill

**Files:**
- Modify: `server.py` in `build_home_picks`, `dj_thread`'s `bg_expand_recommendations`, and `fill_queue_after_dismissal`
- Modify: `tests/test_recommendations.py`

- [ ] **Step 1: Add integration tests for home picks and queue expansion**
  Exercise real local selection functions with controlled candidate sources; assert recent tracks are demoted, duplicate IDs are removed, an alternative artist is selected before a third same-artist item, and radio queues including dismissal replacement still fill their targets when only one artist is available. Assert an artist absent from the profile affinity map is selected on the fifth item emitted by one selector call when within 1.0 point; a present zero-valued affinity key and an empty artist name are not new; assert it is not selected when outside the threshold; assert preexisting/manual/base items do not increment the cadence and each new selector call resets it. Assert exact recency reason only when freshness changes ranking. Verify manual ordered playlist playback is not sent through the selector.

- [ ] **Step 2: Run integration tests to observe failures**
  Run `python -m pytest tests/test_recommendations.py -q`.
  Expected: current home/radio implementations violate at least freshness or candidate-set diversity assertions.

- [ ] **Step 3: Wire shared scoring and selection**
  Compute profile-scoped recent counts once per recommendation operation, score all candidates before appending, and use the selector in home picks, generated radio candidates, and dismissal refills. Keep seed-generation, album boundary, blocked-artist filters, queue capacity, and generation cancellation intact. Keep deterministic ranking except a small bounded tie-breaker at the consumer if needed.

- [ ] **Step 4: Run the focused suite**
  Run `python -m pytest tests/test_recommendations.py -q`.
  Expected: all integration assertions pass.

### Task 4: Full verification and compatibility

**Files:**
- Verify only: `server.py`, `tests/test_recommendations.py`, existing repository files

- [ ] **Step 1: Run all Python tests**
  Run `python -m pytest -q`.
  Expected: pass; if repository has no discoverable tests beyond the new suite, pytest reports the exact collected count.

- [ ] **Step 2: Run syntax and diff checks**
  Run `python -m py_compile server.py tests/test_recommendations.py` and `git diff --check`.
  Expected: exit 0.

- [ ] **Step 3: Verify compatibility fixtures**
  Load the existing `taste.json` shape in an isolated test fixture; assert it remains readable and no write/migration is triggered by recommendation scoring. Confirm all modified files remain scoped.