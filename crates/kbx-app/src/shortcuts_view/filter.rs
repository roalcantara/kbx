//! The shortcuts filter popover (⌘P): All Apps, the four statuses with totals, then every app in the list's order.

use kbx_domain::board::{Board, Status};
use kbx_domain::outline::{AppLine, Filter, Presence};

use crate::catalog::Messages;
pub use crate::ui::action_panel::{PanelPage, PanelRow, PanelSection, RowLead};
use crate::ui::app_heading::AppIcon;
use crate::ui::status_icon;

/// Builds the filter page and the [`Filter`] corresponding to each row, in row order.
#[must_use]
pub fn page(board: &Board, apps: &[AppLine], current: &Filter, messages: &Messages) -> (PanelPage, Vec<Filter>) {
    page_with_icons(board, apps, current, messages, |app| {
        AppIcon::resolve(None, board.contexts().icons.get(app).map(String::as_str))
    })
}

/// As [`page`], resolving each app's icon with `icon` (so cached PNG app icons show in the popover).
#[must_use]
pub(super) fn page_with_icons(
    board: &Board,
    apps: &[AppLine],
    current: &Filter,
    messages: &Messages,
    icon: impl Fn(&str) -> AppIcon,
) -> (PanelPage, Vec<Filter>) {
    let mut sections = Vec::new();
    let mut filters = Vec::new();

    // Section 0: All Apps, then the four statuses with their totals across the board.
    let mut top_rows = Vec::with_capacity(1 + Status::ALL.len());
    top_rows.push(PanelRow {
        label: messages.all_apps.clone(),
        count: Some(board.entries().len()),
        checked: *current == Filter::All,
        ..PanelRow::default()
    });
    filters.push(Filter::All);

    for status in Status::ALL {
        let count = board.entries().iter().filter(|entry| entry.has(status)).count();
        top_rows.push(PanelRow {
            label: status_icon::label(status, messages).to_string(),
            lead: Some(RowLead::Status(status)),
            count: Some(count),
            checked: *current == Filter::Status(status),
            ..PanelRow::default()
        });
        filters.push(Filter::Status(status));
    }
    sections.push(PanelSection {
        label: None,
        rows: top_rows,
    });

    // App sections in list order, grouped by presence: In Front, Active Now, Other Apps.
    let buckets: [(&str, &[Presence]); 3] = [
        (&messages.in_front, &[Presence::InFront]),
        (&messages.active_now, &[Presence::ActiveNow]),
        (&messages.other_apps, &[Presence::Running, Presence::NotRunning]),
    ];
    for (heading, presences) in buckets {
        let rows: Vec<PanelRow> = apps
            .iter()
            .filter(|app| presences.contains(&app.presence))
            .map(|app| {
                filters.push(Filter::App(app.app.clone()));
                PanelRow {
                    label: app.app.clone(),
                    lead: Some(RowLead::AppIcon(icon(&app.app))),
                    count: Some(app.count),
                    checked: matches!(current, Filter::App(name) if name == &app.app),
                    ..PanelRow::default()
                }
            })
            .collect();
        if !rows.is_empty() {
            sections.push(PanelSection {
                label: Some(heading.to_string()),
                rows,
            });
        }
    }

    (
        PanelPage {
            crumb: None,
            sections,
            searchable: true,
        },
        filters,
    )
}
