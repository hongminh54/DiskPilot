---
name: diskpilot-hybrid-ui
description: Design, implement, refactor, and maintain DiskPilot's Hybrid UI using Rust, egui, and eframe. Combines Windows 11 Fluent Design, clean dashboard layouts, and compact data-dense utility interfaces. Use whenever creating or modifying application pages, components, themes, layouts, navigation, dialogs, tables, or visual interactions.
---

# DiskPilot Hybrid UI Design Skill

## 1. Purpose

This skill defines the permanent UI/UX design standards for DiskPilot.

Every UI implementation must follow this design system unless the project owner explicitly requests a different direction.

The goal is to maintain a consistent, professional, lightweight Windows desktop application.

DiskPilot uses a Hybrid UI approach:

1. Fluent Design for the overall visual language.
2. Clean Dashboard for storage information and recommendations.
3. Compact Utility for technical and data-heavy interfaces.

This skill applies to all existing and future application pages.

## 2. Technology Constraints

Mandatory technologies:

- Rust.
- egui.
- eframe.
- Windows 10 and Windows 11.

Rules:

- Never migrate the UI to Electron, Tauri, React, or WebView.
- Never introduce a second UI framework.
- Use the existing project dependencies whenever possible.
- Follow the egui and eframe versions already defined in Cargo.toml.
- Keep rendering logic separate from business logic.
- Never perform expensive file operations during UI rendering.

## 3. Core Design Philosophy

### 3.1 Fluent Design

Use:

- Subtle rounded corners.
- Clean spacing.
- Consistent typography.
- Soft surface separation.
- Restrained accent colors.
- Clear navigation.
- Predictable interaction states.

Avoid:

- Excessive transparency.
- Excessive blur effects.
- Heavy shadows.
- Excessive gradients.
- Unnecessary animations.
- Overly decorative backgrounds.

The result should feel native to a modern Windows desktop environment without copying Windows Settings.

### 3.2 Clean Dashboard

Information hierarchy must be immediately understandable.

Prioritize:

1. Important information.
2. Current status.
3. Actionable recommendations.
4. Secondary details.

Do not make every component visually equally important.

### 3.3 Compact Utility

For technical pages:

- Optimize information density.
- Prefer tables over oversized cards.
- Keep columns aligned.
- Use consistent row heights.
- Support sorting and filtering.
- Avoid unnecessary whitespace.
- Preserve readability.

Do not apply dashboard-style cards to every single piece of information.

## 4. Design Tokens

All shared visual properties must be centralized.

Recommended token groups:

### Colors

Dark theme:

| Token | Value |
|---|---|
| background | #17191D |
| sidebar | #1C1F24 |
| surface | #22262C |
| surface_elevated | #292E36 |
| text_primary | #F1F3F5 |
| text_secondary | #A3AAB4 |
| border | #363C45 |
| accent | #4C8DFF |
| success | #43A982 |
| warning | #E5A63B |
| danger | #DF6262 |

Light theme:

| Token | Value |
|---|---|
| background | #F4F6F8 |
| sidebar | #FFFFFF |
| surface | #FFFFFF |
| surface_elevated | #FFFFFF |
| text_primary | #20242A |
| text_secondary | #68717D |
| border | #E2E6EB |
| accent | #3478E5 |
| success | #278C65 |
| warning | #B98224 |
| danger | #D64F4F |

Do not duplicate these values in individual page implementations.

### Spacing

Use the following spacing scale:

- XS: 4 px.
- SM: 8 px.
- MD: 12 px.
- LG: 16 px.
- XL: 20 px.
- XXL: 24 px.
- XXXL: 32 px.

Use consistent spacing between related components.

### Typography

Use Segoe UI when available.

| Role | Size |
|---|---:|
| Page title | 23–26 px |
| Section title | 16–18 px |
| Card title | 14–16 px |
| Body | 13–14 px |
| Secondary | 11–12 px |
| Large statistics | 25–32 px |

Do not use large typography for ordinary metadata.

## 5. Application Layout Standards

### Main window

Recommended minimum size: 850 × 600 px.

Recommended sidebar width: 190–210 px.

Main content padding: 20–24 px.

The main content area must adapt to window resizing.

### Navigation

Maintain the following navigation structure:

- Dashboard.
- Storage Analyzer.
- Smart Relocation.
- Safe Cleanup.
- Automation.
- Activity Log.
- Settings.

Navigation must include:

- Consistent icons.
- Active state.
- Hover state.
- Readable labels.
- Consistent spacing.

Avoid excessive navigation nesting.

### Page structure

Every page should use a consistent structure:

1. Page header.
2. Optional contextual description.
3. Primary actions.
4. Main content.
5. Optional secondary information.

Do not repeat unnecessary information.

## 6. Component Design Standards

Build reusable components instead of implementing each element independently.

Recommended shared components:

- AppSidebar.
- PageHeader.
- StorageCard.
- CapacityBar.
- StatusBadge.
- PrimaryButton.
- SecondaryButton.
- IconButton.
- SearchField.
- DataTable.
- EmptyState.
- WarningBanner.
- ConfirmationDialog.
- ProgressIndicator.
- Tooltip.

Component requirements:

- Consistent sizing.
- Consistent spacing.
- Consistent colors.
- Consistent interaction behavior.
- Theme compatibility.

Components should accept data and configuration rather than contain hardcoded page-specific information.

## 7. Page-specific Guidelines

### Dashboard

Purpose: Provide an immediate understanding of storage status.

Priority:

- C: drive status.
- Other available drives.
- Critical storage warnings.
- Actionable recommendations.
- Quick actions.

C: should receive greater visual prominence than other drives.

Use compact storage cards.

Never exaggerate warning severity.

### Storage Analyzer

Purpose: Display detailed storage usage.

Use:

- Folder tree.
- Data table.
- File size indicators.
- Search.
- Filters.
- Sorting.
- Scan progress.

Keep the interface compact.

Do not force every file or folder into a large card.

### Smart Relocation

Purpose: Guide users through safe data relocation.

Use a step-based workflow.

Clearly separate:

- Source selection.
- Destination selection.
- Relocation preview.
- Confirmation.
- Execution.
- Verification.

Dangerous actions must have explicit confirmation.

### Safe Cleanup

Purpose: Review removable data.

Display:

- File category.
- Location.
- File count.
- Total size.
- Safety classification.

Never use misleading cleanup claims.

### Automation

Purpose: Manage user-approved automation rules.

Use compact rule cards or structured lists.

Every rule must clearly show:

- Name.
- Trigger.
- Action.
- Enabled state.
- Execution state.

Never hide automation behavior from the user.

### Activity Log

Purpose: Present operation history.

Prefer a compact table with:

- Timestamp.
- Operation.
- Source.
- Destination.
- Status.

Use filters when appropriate.

### Settings

Purpose: Configure application behavior.

Group related options into logical sections.

Support:

- Appearance.
- Theme.
- Storage thresholds.
- Scanning.
- Relocation.
- Automation.
- Notifications.
- Advanced options.

## 8. Interaction States

Every interactive component must define appropriate states:

- Normal.
- Hovered.
- Pressed.
- Focused.
- Disabled.
- Loading.
- Error.
- Success.

Use subtle visual feedback.

Do not rely solely on color to communicate state.

Provide tooltips for controls whose purpose is not immediately obvious.

Keyboard interaction should be supported where practical.

## 9. Icon Standards

Use one consistent icon family.

Preferred visual style:

- Lucide-inspired.
- Simple outlines.
- Consistent stroke weight.
- Consistent dimensions.

Use egui-compatible icon fonts or existing project icon resources.

Avoid:

- Emoji as primary icons.
- Mixed icon families.
- Random Unicode symbols.
- Decorative icons without meaning.

Icon-only buttons must provide tooltips.

## 10. Egui Engineering Standards

Centralize styling in dedicated theme and component modules.

Suggested organization:

ui/
├── mod.rs
├── theme.rs
├── tokens.rs
├── components/
│   ├── mod.rs
│   ├── sidebar.rs
│   ├── cards.rs
│   ├── buttons.rs
│   ├── tables.rs
│   ├── dialogs.rs
│   └── indicators.rs
└── pages/
    ├── mod.rs
    ├── dashboard.rs
    ├── analyzer.rs
    ├── relocation.rs
    ├── cleanup.rs
    ├── automation.rs
    ├── activity_log.rs
    └── settings.rs

This is a suggested structure, not a mandatory rewrite.

Preserve the existing project organization if it already follows a reasonable modular architecture.

Implementation rules:

- Use reusable UI functions.
- Avoid duplicated styling.
- Avoid unnecessary heap allocations.
- Avoid excessive cloning.
- Keep UI state predictable.
- Use background workers for long-running operations.
- Communicate background results through appropriate channels.
- Avoid blocking the main UI thread.
- Avoid unnecessary repaint requests.

Do not create abstractions that make simple egui code unnecessarily complicated.

## 11. Performance Standards

DiskPilot is intended for low-resource Windows computers.

Always prioritize:

- Low idle CPU usage.
- Low memory consumption.
- Minimal unnecessary allocations.
- Efficient table rendering.
- Controlled repainting.
- Asynchronous or background file operations.

Never scan storage during every UI frame.

Never load an entire disk's file list into memory unnecessarily.

Avoid unnecessary animations and visual effects.

## 12. Data Integrity and UI Safety

The interface must accurately represent real application state.

Rules:

- Never display fabricated disk information.
- Never invent cleanup candidates.
- Never display fake relocation progress.
- Never show success before the operation actually succeeds.
- Always distinguish warnings from errors.
- Always confirm destructive operations.
- Always communicate failed operations clearly.

UI changes must never weaken existing file-system safety mechanisms.

The interface must not bypass business-layer validation.

## 13. Theme Management

Support three theme modes:

- Dark.
- Light.
- System.

Theme switching must update all shared components consistently.

Do not implement separate, duplicated layouts for dark and light themes.

Use centralized tokens and theme-aware component rendering.

Persist the selected theme.

## 14. Responsive Layout

The application is desktop-first.

Nevertheless:

- Support window resizing.
- Avoid fixed widths for all main content.
- Prevent text clipping.
- Prevent overlapping controls.
- Adapt card columns to available space.
- Use scroll areas for large datasets.
- Preserve important controls when the window becomes smaller.

The sidebar may be adjusted at smaller window widths if necessary, but navigation must remain accessible.

## 15. Code Modification Rules

Before modifying UI code:

1. Inspect the existing component.
2. Understand its current behavior.
3. Identify dependencies.
4. Check whether a reusable component already exists.
5. Preserve existing functionality.
6. Apply the design system consistently.

Do not:

- Rewrite unrelated business logic.
- Delete existing working features.
- Introduce unnecessary dependencies.
- Create duplicate components.
- Leave nonfunctional buttons.
- Hardcode real storage data.
- Ignore compiler warnings related to the modified code.

## 16. Quality Assurance

After UI changes:

- Run cargo fmt --check.
- Run cargo check.
- Run cargo test.
- Run cargo build --release.

Verify:

- Dark theme.
- Light theme.
- Sidebar navigation.
- Window resizing.
- Dialog interactions.
- Table rendering.
- Empty states.
- Loading states.
- Error states.
- Real data integration.

A successful compilation alone does not guarantee UI quality.

Review the actual rendered application whenever screenshot or runtime inspection is available.

## 17. Final Rule

Every new UI implementation must follow the DiskPilot Hybrid UI design system.

When there is a conflict between visual decoration and usability, choose usability.

When there is a conflict between visual effects and performance, choose performance.

When there is a conflict between convenience and data safety, choose data safety.

Maintain a consistent identity across the entire application.

**DiskPilot should look like a polished Windows storage utility: modern, compact, intuitive, and reliable.**