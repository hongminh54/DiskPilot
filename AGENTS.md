# AGENTS.md
# DiskPilot — Project Engineering Guidelines

## 1. Project Overview

DiskPilot is a lightweight Windows storage management application built with Rust, egui, and eframe.

Its primary responsibilities include:

- Monitoring disk capacity.
- Analyzing files and directories.
- Identifying storage usage.
- Safely relocating user data.
- Managing cleanup operations.
- Providing configurable storage automation.

DiskPilot is a real-world desktop utility that interacts directly with the Windows file system.

It must prioritize:

1. Data integrity.
2. System stability.
3. Application reliability.
4. Performance efficiency.
5. UI consistency.
6. Maintainability.

These priorities must guide all implementation decisions.

Do not optimize one aspect at the expense of critical requirements in another.

---

## 2. Core Engineering Principles

All development must follow these principles:

### 2.1. Understand Before Modifying

Before modifying existing code:

- Inspect the relevant source files.
- Understand the current architecture.
- Identify dependencies and relationships.
- Check existing implementations.
- Understand potential side effects.
- Reuse existing functionality whenever appropriate.

Never modify code blindly.

Do not assume that a function, module, or component is unused simply because its purpose is not immediately obvious.

### 2.2. Preserve Existing Functionality

When implementing new features or refactoring:

- Preserve existing working behavior.
- Avoid unnecessary architectural rewrites.
- Avoid duplicate implementations.
- Avoid removing existing functionality without justification.
- Keep public interfaces stable whenever possible.

Refactoring must improve the codebase without introducing unrelated regressions.

### 2.3. Prefer Simplicity

Prefer straightforward, maintainable implementations.

Avoid:

- Unnecessary abstractions.
- Overengineering.
- Excessive dependencies.
- Duplicate utility functions.
- Deeply nested logic.
- Unnecessary global state.
- Complicated solutions to simple problems.

Every abstraction should have a clear purpose.

### 2.4. No Fake Implementations

Never present an incomplete implementation as a completed feature.

Do not use:

- Hardcoded disk information.
- Fake storage statistics.
- Simulated operation success.
- Placeholder business logic.
- Dummy buttons.
- Fake progress indicators.
- Mock data in production workflows.

If a feature cannot be implemented correctly, explain its limitations.

---

## 3. Performance and Resource Management

Performance is a fundamental requirement of DiskPilot.

The application must remain lightweight, particularly on older Windows computers.

### 3.1. CPU Usage

- Avoid unnecessary background processing.
- Avoid continuous polling.
- Avoid unnecessary repaint requests.
- Avoid expensive calculations inside rendering functions.
- Avoid repeated disk enumeration.
- Do not perform storage scans during every UI frame.

When idle, CPU consumption should remain close to zero.

### 3.2. Memory Usage

- Avoid loading entire directory trees into memory unnecessarily.
- Avoid retaining large file collections without a reason.
- Release temporary buffers when they are no longer needed.
- Avoid unnecessary cloning.
- Prefer efficient data structures.
- Avoid memory leaks and unbounded caches.

Memory consumption must remain proportional to the actual workload.

### 3.3. Disk I/O

DiskPilot must be considerate of HDDs, SSDs, and external storage devices.

- Avoid unnecessary full-disk scans.
- Avoid repeated metadata queries.
- Avoid excessive small-file operations.
- Avoid unnecessary writes.
- Allow long-running scans to be cancelled.
- Use bounded worker concurrency.
- Avoid blocking the UI during I/O operations.

Do not sacrifice storage responsiveness for marginal scan-speed improvements.

### 3.4. Background Processing

Long-running operations must not execute directly on the UI thread.

Use appropriate background workers for:

- Directory scanning.
- File analysis.
- File relocation.
- Cleanup operations.
- Large directory enumeration.
- Other expensive I/O operations.

Requirements:

- Communicate results through appropriate channels.
- Support cancellation where practical.
- Avoid unbounded task queues.
- Handle worker failures.
- Prevent stale background results from overwriting newer application state.
- Shut down workers cleanly when the application exits.

### 3.5. Performance Budgets

Use these as development targets rather than absolute guarantees:

- Idle CPU: approximately 0%.
- Idle memory: preferably below 100 MB.
- No unnecessary background disk activity.
- No noticeable UI freezing during normal operations.
- Bounded resource usage during large scans.

Always measure before claiming performance improvements.

---

## 4. UI and UX Consistency

DiskPilot follows the Hybrid UI design philosophy.

The interface combines:

1. Windows 11 Fluent Design.
2. Clean Dashboard presentation.
3. Compact Utility information layouts.

The goal is a modern, professional, lightweight Windows desktop experience.

### 4.1. Design Consistency

Every page must follow the centralized design system.

Maintain consistency across:

- Colors.
- Typography.
- Spacing.
- Component dimensions.
- Border radius.
- Icons.
- Button styles.
- Navigation.
- Interaction states.
- Dialogs.
- Tables.
- Notifications.

Never introduce arbitrary visual styles without a clear design reason.

Do not create page-specific components when an existing shared component is appropriate.

### 4.2. Performance-Aware UI

Visual quality must not compromise application responsiveness.

Avoid:

- Excessive animations.
- Unnecessary shadows.
- Heavy visual effects.
- Expensive per-frame calculations.
- Repeated allocations during rendering.
- Unnecessary layout recalculations.
- Excessive repaint requests.

Prefer simple, efficient rendering.

Use animation only when it improves usability.

### 4.3. Page-Specific Design

Use the appropriate presentation style for each page:

- Dashboard: Fluent + Clean Dashboard.
- Storage Analyzer: Compact Utility.
- Smart Relocation: Step-based workflow.
- Safe Cleanup: Structured data review.
- Automation: Compact rule management.
- Activity Log: Data table.
- Settings: Windows Fluent-inspired settings layout.

Do not force all pages into identical card-based layouts.

### 4.4. UI Interaction Requirements

Every visible interactive element must have a meaningful function.

Implement appropriate states:

- Normal.
- Hover.
- Active.
- Focused.
- Disabled.
- Loading.
- Success.
- Error.

Provide clear feedback for completed and failed operations.

Never display success before the underlying operation actually succeeds.

### 4.5. Accessibility

- Maintain readable contrast.
- Use clear labels.
- Provide tooltips where appropriate.
- Support keyboard interaction where practical.
- Do not rely on color alone to communicate important states.
- Avoid excessively small controls.
- Ensure content remains usable when the window is resized.

### 4.6. Design System Enforcement

Use the existing Hybrid UI Skill when implementing or modifying UI components.

If the project contains a Skill for a specific task, follow it in addition to these project-wide rules.

If a local instruction conflicts with this file, follow the more specific applicable instruction unless it violates a higher-priority safety requirement.

---

## 5. Windows System Safety

DiskPilot interacts with Windows storage and file system operations.

Incorrect implementations can cause data loss, broken applications, permission problems, or operating system instability.

Treat file-system operations as potentially destructive.

### 5.1. Protected System Locations

Never automatically relocate, delete, or modify critical Windows locations.

Examples include:

- Windows system directories.
- WinSxS.
- Windows Installer data.
- System Volume Information.
- Recovery partitions.
- Boot-related files.
- Registry hives.
- Pagefile and hibernation files.
- Critical application installation directories.

Do not assume that a directory is safe to manipulate simply because it contains large files.

### 5.2. Administrator Privileges

Do not request Administrator privileges unnecessarily.

Use the minimum permissions required for each operation.

Do not elevate the entire application merely to perform operations that can run under the current user's permissions.

Clearly communicate when an operation requires additional permissions.

Never silently bypass Windows security restrictions.

### 5.3. Windows API Usage

When using Windows APIs:

- Validate input parameters.
- Check return values.
- Handle operating system errors.
- Release handles and resources correctly.
- Respect file sharing behavior.
- Avoid unsafe calls when a safe alternative exists.
- Document unavoidable unsafe code.

Do not assume Windows API operations always succeed.

---

## 6. File-System Integrity

This is one of the most important sections of the project.

### 6.1. Path Validation

Before any file operation:

- Canonicalize and validate paths where appropriate.
- Verify source existence.
- Verify destination validity.
- Check for source/destination conflicts.
- Detect paths that resolve inside the source directory.
- Handle symbolic links and junctions carefully.
- Prevent recursive traversal loops.
- Account for permission boundaries.

Do not rely exclusively on string comparison to establish path safety.

Use appropriate filesystem-aware checks.

### 6.2. Relocation Safety

A relocation operation must follow a controlled process:

1. Validate the source.
2. Validate the destination.
3. Check available destination capacity.
4. Check conflicts.
5. Build a relocation plan.
6. Present the plan to the user.
7. Obtain confirmation.
8. Execute the operation.
9. Verify the destination data.
10. Finalize the operation.
11. Record the result.

Never delete the original data before successful verification of the destination.

Never overwrite existing data silently.

### 6.3. Cross-Volume Moves

A cross-volume move is not equivalent to an atomic rename.

Treat it as a potentially interrupted copy-and-delete workflow.

Requirements:

- Detect cross-volume operations.
- Handle partial copies.
- Verify copied data before deleting source data.
- Preserve metadata where practical.
- Handle insufficient disk space.
- Handle locked files.
- Handle permission failures.
- Report partial completion accurately.

Do not claim atomicity when the underlying operation cannot guarantee it.

### 6.4. Junctions and Symbolic Links

Junctions and symbolic links must be treated as potentially dangerous filesystem structures.

Before creating one:

- Validate source and destination.
- Confirm the filesystem supports the operation.
- Check existing directory entries.
- Detect existing links.
- Prevent recursive references.
- Ensure the operation cannot redirect access into an unexpected location.

Never recursively delete a junction target when the user only intends to remove the junction itself.

Do not follow directory links blindly during scanning.

Clearly distinguish between a directory, junction, and symbolic link.

### 6.5. Cleanup Safety

Cleanup operations must be conservative.

- Never delete files automatically without explicit user authorization.
- Show the exact cleanup targets.
- Display estimated space recovery based on verified information.
- Avoid deleting files currently in use.
- Handle permission errors.
- Never silently skip destructive-operation warnings.

Do not implement registry cleaners or unsupported Windows optimization features.

### 6.6. External Drives

External storage devices can disconnect unexpectedly.

Before operations involving removable drives:

- Verify the drive is accessible.
- Verify the destination remains available.
- Handle disconnection during execution.
- Preserve source data when destination verification fails.
- Report incomplete operations.

Never assume a drive letter permanently identifies the same physical device.

---

## 7. Data Integrity and Recovery

Every important operation must have a defined failure strategy.

### 7.1. Failure Handling

Handle:

- Access denied.
- File not found.
- Destination unavailable.
- Insufficient disk space.
- File in use.
- Disk disconnection.
- I/O errors.
- Unexpected application shutdown.
- Partial operations.

Never silently ignore critical failures.

### 7.2. Operation State

Long-running operations should have explicit states.

Examples:

- Pending.
- Validating.
- Running.
- Cancelling.
- Verifying.
- Completed.
- Failed.
- Partially Completed.

Do not report an operation as completed until its success criteria have been satisfied.

### 7.3. Recovery

When an operation fails:

- Preserve available source data.
- Preserve verified destination data.
- Record what succeeded and what failed.
- Provide actionable recovery information.
- Avoid automatically repeating destructive operations.

Only advertise rollback when an actual rollback mechanism exists and its limitations are documented.

---

## 8. Error Handling and Logging

Use structured, meaningful error handling.

Avoid excessive use of unwrap() and expect() in production code, particularly around file-system operations.

Prefer explicit error propagation and contextual error messages.

Logging must:

- Record important operations.
- Record operation failures.
- Include useful diagnostic information.
- Avoid excessive log volume.
- Avoid storing sensitive file contents.
- Avoid exposing unnecessary personal information.

Never log file contents, credentials, or other sensitive data.

Logs should help diagnose problems without becoming a performance problem.

---

## 9. Architecture and Maintainability

Maintain clear separation between:

- Application state.
- UI rendering.
- Storage inspection.
- File scanning.
- Relocation logic.
- Cleanup logic.
- Automation.
- Configuration.
- Logging.
- Windows integration.

Do not place business logic inside egui rendering functions.

Avoid cyclic module dependencies.

Keep functions focused and reasonably sized.

Use clear naming conventions.

Prefer explicit types over ambiguous values.

Document non-obvious behavior and safety-critical code.

Do not duplicate existing functionality.

Before adding a dependency, evaluate:

- Whether it is maintained.
- Whether it is necessary.
- Its security implications.
- Its performance overhead.
- Whether the existing project can already perform the task.

---

## 10. Configuration and Persistence

Configuration must be reliable and predictable.

- Validate loaded configuration.
- Handle missing configuration files.
- Handle malformed configuration.
- Provide sensible defaults.
- Preserve user preferences.
- Avoid overwriting valid configuration with incomplete data.
- Handle configuration version changes.

Never assume user configuration is always valid.

Do not store sensitive information unnecessarily.

---

## 11. Automation Restrictions

Automation must remain explicitly controlled by the user.

Rules:

- Never enable destructive automation by default.
- Never automatically delete personal data.
- Never automatically relocate protected system directories.
- Require explicit configuration of allowed source directories.
- Require explicit destination configuration.
- Respect minimum free-space thresholds.
- Record automated operations.
- Provide an immediate way to disable automation.

Automation must never silently expand its own permissions or scope.

---

## 12. Testing and Verification

Test important functionality before considering it complete.

Prioritize:

- Path validation.
- File scanning.
- Junction detection.
- Relocation.
- Cross-volume operations.
- Cleanup validation.
- Cancellation.
- Permission failures.
- External drive disconnection.
- Configuration loading.
- Error handling.

Use temporary test directories and generated test files.

Never use real user data for destructive tests.

Never run cleanup or relocation tests against actual Windows system directories.

Do not assume successful compilation proves correct behavior.

For UI changes, inspect the actual rendered application whenever practical.

---

## 13. Build and Development Workflow

Use the existing project toolchain.

Run the necessary checks after modifications:

cargo fmt --check

cargo check

cargo test

cargo build --release

Do not introduce unrelated code changes simply to silence warnings.

Fix errors introduced by the current changes.

Do not claim a successful build unless the build actually completed successfully.

Do not hide failing tests.

Keep changes focused and explain important implementation decisions.

---

## 14. Agent Workflow

For every development task, follow this process:

### Step 1 — Inspect

Understand the existing implementation and identify relevant files.

### Step 2 — Assess

Evaluate:

- Functional impact.
- Performance impact.
- UI consistency.
- Data safety.
- Windows compatibility.
- Potential regressions.

### Step 3 — Plan

Choose the simplest maintainable implementation.

Identify risky operations before writing code.

### Step 4 — Implement

Modify only the necessary files.

Reuse existing components and utilities.

Follow project architecture and Skills.

### Step 5 — Verify

Run appropriate checks and tests.

Review the resulting behavior.

### Step 6 — Report

Summarize:

- What changed.
- Which files were modified.
- What was tested.
- Whether the build succeeded.
- Any remaining limitations or risks.

Do not claim that untested behavior is verified.

---

## 15. Decision-Making Rules

When multiple implementations are possible, prioritize in this order:

1. Data safety.
2. Correctness.
3. System stability.
4. Performance.
5. UI consistency.
6. Maintainability.
7. Implementation simplicity.
8. Visual polish.

However, these qualities should be balanced rather than treated as isolated objectives.

Examples:

- Do not introduce expensive UI rendering merely to improve appearance.
- Do not remove useful visual feedback merely to reduce a negligible amount of CPU usage.
- Do not choose a faster relocation method that increases data-loss risk.
- Do not create a complicated abstraction for a minor visual component.
- Do not sacrifice accessibility for compactness.
- Do not sacrifice existing functionality for a visual redesign.

When a proposed change has meaningful risks, explain those risks before proceeding.

---

## 16. Non-Negotiable Rules

The following rules must never be violated:

1. Never knowingly compromise user data integrity.
2. Never silently delete or overwrite user data.
3. Never manipulate protected Windows files without a clearly justified and safe implementation.
4. Never block the UI thread with long-running I/O operations.
5. Never fabricate application state or operation results.
6. Never introduce unnecessary heavyweight dependencies.
7. Never break the established Hybrid UI design system.
8. Never duplicate existing functionality without justification.
9. Never ignore critical filesystem errors.
10. Never claim functionality is complete without verification.
11. Never weaken safety checks to make a feature easier to implement.
12. Never perform destructive operations without appropriate user authorization.

---

## 17. Final Engineering Philosophy

DiskPilot is not merely a disk-cleaning application.

It is a storage management utility that must interact responsibly with real user data and the Windows operating system.

Every implementation decision must consider its impact on:

- Performance.
- User experience.
- Data integrity.
- System stability.
- Maintainability.

The application should remain lightweight without feeling incomplete.

It should remain visually polished without becoming resource-heavy.

It should provide powerful functionality without hiding risks from the user.

**Build DiskPilot as a reliable Windows application, not just a collection of features.**

## graphify

This project has a knowledge graph at graphify-out/ with god nodes, community structure, and cross-file relationships.

`graphify-out/` and `.agents/` are local-only helper data and are not tracked in Git.
The knowledge graph is rebuilt with `graphify update .` after code changes.

When the user types `/graphify`, use the installed graphify skill or instructions before doing anything else.

Rules:
- When graphify-out/graph.json exists, run `graphify query "<question>"` before your first grep, search or source-file read for a codebase question, and put this rule in every subagent prompt that explores code. Read raw files only for lines the graph or an earlier read already located. Use `graphify path "<A>" "<B>"` for relationships and `graphify explain "<concept>"` for focused concepts. When the answer is under a Markdown heading, `graphify section "<heading>"` prints that section's text, so the .md need not be opened. These return a scoped subgraph, usually much smaller than GRAPH_REPORT.md or raw grep output.
- Dirty graphify-out/ files are expected after hooks or incremental updates; dirty graph files are not a reason to skip graphify. Only skip graphify if the task is about stale or incorrect graph output, or the user explicitly says not to use it.
- If graphify-out/wiki/index.md exists, use it for broad navigation instead of raw source browsing.
- Read graphify-out/GRAPH_REPORT.md only for broad architecture review or when query/path/explain do not surface enough context.
- After modifying code, run `graphify update .` to keep the graph current (AST-only, no API cost).
- A committed graphify-out/graph.json is rewritten whole on every build, so a large diff to it in a pull request is expected. Do not flag it as churn or suggest skipping the graph rebuild or its hooks.
