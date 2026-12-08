# Graph Report - DiskPilot  (2026-12-08)

## Corpus Check
- 20 files · ~32,376 words
- Verdict: corpus is large enough that graph structure adds value.

## Summary
- 699 nodes · 1596 edges · 41 communities (29 shown, 12 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 54 edges (avg confidence: 0.83)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- DiskPilotApp
- activity.rs
- DiskPilot
- config.rs
- storage.rs
- DiskPilot Hybrid UI Design Skill
- DiskPilot — Project Engineering Guidelines
- Icon
- diskpilot
- scanner.rs
- relocation.rs
- 14. Agent Workflow
- Page
- 4. UI and UX Consistency
- junction.rs
- 6. File-System Integrity
- 3. Performance and Resource Management
- 2. Core Engineering Principles
- 5. Windows System Safety
- 7. Data Integrity and Recovery
- automation.rs
- config.rs
- tokens.rs
- cleanup.rs
- app.rs
- theme.rs
- Entry
- Action
- Status
- ActivityFilter

## God Nodes (most connected - your core abstractions)
1. `DiskPilotApp` - 67 edges
2. `Palette` - 35 edges
3. `Icon` - 30 edges
4. `DiskPilot — Project Engineering Guidelines` - 19 edges
5. `components_render_in_a_narrow_window()` - 18 edges
6. `DiskPilot Hybrid UI Design Skill` - 18 edges
7. `caption()` - 17 edges
8. `RelocationEvent` - 17 edges
9. `invalid()` - 17 edges
10. `banner()` - 16 edges

## Surprising Connections (you probably didn't know these)
- `DiskPilotApp` --references--> `Watcher`  [INFERRED]
  src/app.rs → src/automation.rs
- `DiskPilotApp` --references--> `Removal`  [INFERRED]
  src/app.rs → src/junction.rs
- `DiskPilotApp` --references--> `Entry`  [EXTRACTED]
  src/app.rs → src/activity.rs
- `DiskPilotApp` --references--> `Report`  [EXTRACTED]
  src/app.rs → src/automation.rs
- `DiskPilotApp` --references--> `AppConfig`  [EXTRACTED]
  src/app.rs → src/config.rs

## Import Cycles
- 1-file cycle: `src/scanner.rs -> src/scanner.rs`
- 1-file cycle: `src/storage.rs -> src/storage.rs`
- 1-file cycle: `src/ui/icons.rs -> src/ui/icons.rs`
- 1-file cycle: `src/persistence.rs -> src/persistence.rs`

## Communities (41 total, 12 thin omitted)

### Community 0 - "DiskPilotApp"
Cohesion: 0.08
Nodes (35): DiskPilotApp, every_page_renders_in_both_themes(), format_modified(), render_drive_card(), banner(), capacity_bar(), capacity_card(), capacity_color() (+27 more)

### Community 1 - "activity.rs"
Cohesion: 0.26
Nodes (7): civil_dates_match_the_gregorian_calendar(), civil_from_days(), format_time(), format_time_with_offset(), local_offset_secs(), MAX_ENTRIES, renders_seconds_as_local_date_and_clock()

### Community 2 - "DiskPilot"
Cohesion: 0.17
Nodes (11): Build and run, Current features, Data safety and current limits, DiskPilot, Interface layout, License, Project layout, Requirements (+3 more)

### Community 3 - "config.rs"
Cohesion: 0.20
Nodes (3): MAX_CHECK_INTERVAL_MINUTES, MAX_RULES, MIN_CHECK_INTERVAL_MINUTES

### Community 4 - "storage.rs"
Cohesion: 0.15
Nodes (14): DRIVE_FIXED, DRIVE_REMOTE, DRIVE_REMOVABLE, drive_type_label(), format_bytes(), formats_byte_counts_in_binary_units(), free_bytes_for_path(), labels_drive_types_and_detects_reparse_support() (+6 more)

### Community 5 - "DiskPilot Hybrid UI Design Skill"
Cohesion: 0.06
Nodes (34): 10. Egui Engineering Standards, 11. Performance Standards, 12. Data Integrity and UI Safety, 13. Theme Management, 14. Responsive Layout, 15. Code Modification Rules, 16. Quality Assurance, 17. Final Rule (+26 more)

### Community 6 - "DiskPilot — Project Engineering Guidelines"
Cohesion: 0.14
Nodes (12): 10. Configuration and Persistence, 11. Automation Restrictions, 12. Testing and Verification, 13. Build and Development Workflow, 15. Decision-Making Rules, 16. Non-Negotiable Rules, 17. Final Engineering Philosophy, 1. Project Overview (+4 more)

### Community 7 - "Icon"
Cohesion: 0.07
Nodes (31): Header, ALL, Canvas, draw(), every_icon_fits_its_box_and_stays_big_enough_to_read(), flatten(), Icon, Analyzer (+23 more)

### Community 9 - "scanner.rs"
Cohesion: 0.13
Nodes (23): add_bounded_bucket(), aggregation_caps_unique_names_and_preserves_overflow_bytes(), FolderSize, LargeFile, MAX_FILE_TYPE_BUCKETS, MAX_FOLDER_BUCKETS, MAX_LARGEST_FILES, OTHER_FILE_TYPES (+15 more)

### Community 10 - "relocation.rs"
Cohesion: 0.11
Nodes (46): a_failed_junction_restores_the_original_path(), annotate(), cancellation_before_copy_keeps_the_source(), clear_source(), copies_and_verifies_files_without_overwriting(), copy_and_verify(), copy_tree(), destination_check_refuses_an_existing_path() (+38 more)

### Community 11 - "14. Agent Workflow"
Cohesion: 0.29
Nodes (7): 14. Agent Workflow, Step 1 — Inspect, Step 2 — Assess, Step 3 — Plan, Step 4 — Implement, Step 5 — Verify, Step 6 — Report

### Community 12 - "Page"
Cohesion: 0.25
Nodes (8): Page, Activity, Analyzer, Automation, Cleanup, Dashboard, Relocation, Settings

### Community 13 - "4. UI and UX Consistency"
Cohesion: 0.29
Nodes (7): 4.1. Design Consistency, 4.2. Performance-Aware UI, 4.3. Page-Specific Design, 4.4. UI Interaction Requirements, 4.5. Accessibility, 4.6. Design System Enforcement, 4. UI and UX Consistency

### Community 14 - "junction.rs"
Cohesion: 0.10
Nodes (33): buffer_matches_the_documented_mount_point_layout(), classify(), create_directory_junction(), creation_refuses_existing_paths_and_unusable_targets(), drive_path(), invalid(), is_reparse_point(), junction_reads_back_its_target_and_survives_link_removal() (+25 more)

### Community 15 - "6. File-System Integrity"
Cohesion: 0.29
Nodes (7): 6.1. Path Validation, 6.2. Relocation Safety, 6.3. Cross-Volume Moves, 6.4. Junctions and Symbolic Links, 6.5. Cleanup Safety, 6.6. External Drives, 6. File-System Integrity

### Community 16 - "3. Performance and Resource Management"
Cohesion: 0.33
Nodes (6): 3.1. CPU Usage, 3.2. Memory Usage, 3.3. Disk I/O, 3.4. Background Processing, 3.5. Performance Budgets, 3. Performance and Resource Management

### Community 17 - "2. Core Engineering Principles"
Cohesion: 0.40
Nodes (5): 2.1. Understand Before Modifying, 2.2. Preserve Existing Functionality, 2.3. Prefer Simplicity, 2.4. No Fake Implementations, 2. Core Engineering Principles

### Community 18 - "5. Windows System Safety"
Cohesion: 0.50
Nodes (4): 5.1. Protected System Locations, 5.2. Administrator Privileges, 5.3. Windows API Usage, 5. Windows System Safety

### Community 19 - "7. Data Integrity and Recovery"
Cohesion: 0.50
Nodes (4): 7.1. Failure Handling, 7.2. Operation State, 7.3. Recovery, 7. Data Integrity and Recovery

### Community 20 - "automation.rs"
Cohesion: 0.12
Nodes (41): a_valid_cross_drive_pair_becomes_a_candidate(), alert_signature_only_changes_when_a_drive_starts_or_stops_alarming(), assess_rule(), assess_rules(), Blocked, Candidate, destination_capacity_comes_from_the_reported_drives(), destination_free_bytes() (+33 more)

### Community 21 - "config.rs"
Cohesion: 0.21
Nodes (7): AppConfig, AutomationConfig, CleanupConfig, normalization_repairs_non_finite_thresholds(), normalization_repairs_out_of_range_values(), rules_round_trip_through_toml(), theme_choice_survives_a_save_round_trip()

### Community 22 - "tokens.rs"
Cohesion: 0.06
Nodes (26): BODY, CAPACITY_BAR_HEIGHT, CARD_TITLE, CONTENT_PADDING, hex(), hex_parses_token_values(), ICON, ICON_SMALL (+18 more)

### Community 23 - "cleanup.rs"
Cohesion: 0.08
Nodes (48): BATCH, cancellation_marks_a_partial_list(), cancellation_stops_before_the_shell_call(), Candidate, Category, TempFile, confirm_removal(), DEFAULT_MIN_AGE_DAYS (+40 more)

### Community 26 - "app.rs"
Cohesion: 0.07
Nodes (35): a_finished_recycle_run_updates_the_list_and_history(), a_partial_recycle_run_is_reported_as_partial(), a_refused_cleanup_scan_lists_nothing_and_logs_nothing(), a_suggestion_prefills_the_relocation_pair(), an_idle_interface_schedules_no_repeated_repaints(), an_inspection_result_for_another_path_is_ignored(), app(), cleanup_summary() (+27 more)

### Community 30 - "theme.rs"
Cohesion: 0.10
Nodes (16): dark_theme_never_queries_the_registry(), install_system_font(), refresh_is_limited_to_system_mode_and_a_timer(), segoe_ui_bytes(), set_text_size(), should_refresh(), style_carries_the_palette_into_every_slot(), style_for() (+8 more)

### Community 32 - "Entry"
Cohesion: 0.33
Nodes (8): Entry, load(), LogFile, now_secs(), path(), save(), tail(), truncates_oldest_entries_to_the_bound()

### Community 33 - "Action"
Cohesion: 0.29
Nodes (6): Action, Automation, Cleanup, JunctionRemove, Move, Scan

### Community 34 - "Status"
Cohesion: 0.25
Nodes (6): Status, Cancelled, Failed, Info, Partial, Success

### Community 35 - "ActivityFilter"
Cohesion: 0.25
Nodes (7): ActivityFilter, All, Automation, Cleanups, Junctions, Moves, Scans

## Knowledge Gaps
- **74 isolated node(s):** `Dashboard`, `Analyzer`, `Relocation`, `Cleanup`, `Automation` (+69 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 273 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **12 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `DiskPilotApp` connect `DiskPilotApp` to `Entry`, `Status`, `ActivityFilter`, `scanner.rs`, `relocation.rs`, `Page`, `junction.rs`, `automation.rs`, `config.rs`, `app.rs`, `theme.rs`?**
  _High betweenness centrality (0.098) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `DiskPilotApp` (e.g. with `Watcher` and `Removal`) actually correct?**
  _`DiskPilotApp` has 2 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Dashboard`, `Analyzer`, `Relocation` to the rest of the system?**
  _74 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `DiskPilotApp` be split into smaller, more focused modules?**
  _Cohesion score 0.08139825218476904 - nodes in this community are weakly interconnected._
- **Why does `Icon` connect `Icon` to `DiskPilotApp`, `app.rs`?**
  _High betweenness centrality (0.063) - this node is a cross-community bridge._
- **Should `storage.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.14736842105263157 - nodes in this community are weakly interconnected._
- **Why does `Palette` connect `DiskPilotApp` to `app.rs`, `theme.rs`, `tokens.rs`?**
  _High betweenness centrality (0.041) - this node is a cross-community bridge._