use std::path::Path;
use chrono::{Datelike, DateTime, Duration, Local, NaiveDate};
use super::entry::FileItem;
use crate::config::SortBy;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DateGroup {
    Unknown,
    Month(i32, u32),  // (year, month 1..=12) strictly before current month
    ThisMonth,        // Same year & month as today, earlier than this week
    ThisWeek,         // Earlier in the current week (Mon..today), before yesterday
    Yesterday,        // today - 1 day
    Today,            // today
    Future(i32, u32), // Strictly after today
}

fn spanish_month_name(month: u32) -> &'static str {
    match month {
        1 => "Enero",
        2 => "Febrero",
        3 => "Marzo",
        4 => "Abril",
        5 => "Mayo",
        6 => "Junio",
        7 => "Julio",
        8 => "Agosto",
        9 => "Septiembre",
        10 => "Octubre",
        11 => "Noviembre",
        12 => "Diciembre",
        _ => "Desconocido",
    }
}

impl DateGroup {
    pub fn from_datetime(dt: Option<DateTime<Local>>, today: NaiveDate) -> Self {
        let Some(dt) = dt else {
            return DateGroup::Unknown;
        };
        Self::from_date(dt.date_naive(), today)
    }

    pub fn from_date(date: NaiveDate, today: NaiveDate) -> Self {
        if date > today {
            return DateGroup::Future(date.year(), date.month());
        }
        if date == today {
            return DateGroup::Today;
        }
        let yesterday = today - Duration::days(1);
        if date == yesterday {
            return DateGroup::Yesterday;
        }
        let days_from_monday = today.weekday().num_days_from_monday() as i64;
        let week_start = today - Duration::days(days_from_monday);
        if date >= week_start {
            return DateGroup::ThisWeek;
        }
        if date.year() == today.year() && date.month() == today.month() {
            return DateGroup::ThisMonth;
        }
        DateGroup::Month(date.year(), date.month())
    }

    pub fn label(self) -> String {
        match self {
            DateGroup::Today => "Hoy".to_string(),
            DateGroup::Yesterday => "Ayer".to_string(),
            DateGroup::ThisWeek => "Esta semana".to_string(),
            DateGroup::ThisMonth => "Este mes".to_string(),
            DateGroup::Month(year, month) | DateGroup::Future(year, month) => {
                format!("{} {}", spanish_month_name(month), year)
            }
            DateGroup::Unknown => "Sin fecha".to_string(),
        }
    }
}

pub fn group_items_by_date<'a>(items: &'a [FileItem]) -> Vec<(DateGroup, Vec<&'a FileItem>)> {
    let today = Local::now().date_naive();
    group_items_by_date_with_today(items, today)
}

pub fn group_items_by_date_with_today<'a>(
    items: &'a [FileItem],
    today: NaiveDate,
) -> Vec<(DateGroup, Vec<&'a FileItem>)> {
    let mut groups: Vec<(DateGroup, Vec<&'a FileItem>)> = Vec::new();
    for item in items {
        let grp = DateGroup::from_datetime(item.modified, today);
        if let Some((last_grp, last_items)) = groups.last_mut() {
            if *last_grp == grp {
                last_items.push(item);
                continue;
            }
        }
        groups.push((grp, vec![item]));
    }
    groups
}

pub fn read_directory(dir: &Path, show_hidden: bool) -> Vec<FileItem> {
    let mut items = Vec::new();
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return items,
    };

    for entry in entries.flatten() {
        if let Some(item) = FileItem::from_path(&entry.path()) {
            if !show_hidden && item.is_hidden {
                continue;
            }
            items.push(item);
        }
    }

    items
}

pub fn sort_items(items: &mut [FileItem], sort_by: SortBy, ascending: bool) {
    let today = Local::now().date_naive();
    sort_items_with_today(items, sort_by, ascending, today);
}

pub fn sort_items_with_today(
    items: &mut [FileItem],
    sort_by: SortBy,
    ascending: bool,
    today: NaiveDate,
) {
    items.sort_by(|a, b| {
        if sort_by == SortBy::Date {
            // Group by date bucket first (Windows Explorer style),
            // then folders before files within each group,
            // then exact timestamp, then name.
            let group_a = DateGroup::from_datetime(a.modified, today);
            let group_b = DateGroup::from_datetime(b.modified, today);
            let group_ord = if ascending {
                group_a.cmp(&group_b)
            } else {
                group_b.cmp(&group_a)
            };
            if group_ord != std::cmp::Ordering::Equal {
                return group_ord;
            }
            if a.is_dir != b.is_dir {
                return b.is_dir.cmp(&a.is_dir);
            }
            let time_ord = if ascending {
                a.modified.cmp(&b.modified)
            } else {
                b.modified.cmp(&a.modified)
            };
            return time_ord.then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        }

        // Folders always come first for Name, Size, Type
        if a.is_dir != b.is_dir {
            return b.is_dir.cmp(&a.is_dir);
        }

        let ordering = match sort_by {
            SortBy::Name => a
                .name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.name.cmp(&b.name)),
            SortBy::Date => unreachable!(),
            SortBy::Size => a.size.cmp(&b.size),
            SortBy::Type => {
                let cat_a = (a.category.display_name(), &a.extension);
                let cat_b = (b.category.display_name(), &b.extension);
                cat_a.cmp(&cat_b)
            }
        };

        let directed = if ascending {
            ordering
        } else {
            ordering.reverse()
        };

        directed.then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
}
