use serde::{Deserialize, Serialize};
use tauri::WebviewWindow;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedWindowBounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Collects physical bounding rectangles for all monitors connected to `window`.
pub fn collect_monitor_rects(window: &WebviewWindow) -> Vec<MonitorRect> {
    window
        .available_monitors()
        .unwrap_or_default()
        .into_iter()
        .map(|m| {
            let pos = m.position();
            let size = m.size();
            MonitorRect {
                x: pos.x,
                y: pos.y,
                width: size.width,
                height: size.height,
            }
        })
        .collect()
}

/// Validates that saved bounds have reasonable dimensions and their center point
/// falls inside at least one connected monitor so the overlay never opens off-screen.
pub fn bounds_fit_monitors(
    bounds_x: i32,
    bounds_y: i32,
    width: u32,
    height: u32,
    monitors: &[MonitorRect],
) -> bool {
    if width < 240 || height < 32 {
        return false;
    }
    if monitors.is_empty() {
        return true;
    }
    let cx = bounds_x as i64 + (width as i64 / 2);
    let cy = bounds_y as i64 + (height as i64 / 2);

    monitors.iter().any(|m| {
        let mx0 = m.x as i64;
        let my0 = m.y as i64;
        let mx1 = mx0 + m.width as i64;
        let my1 = my0 + m.height as i64;
        cx >= mx0 && cx < mx1 && cy >= my0 && cy < my1
    })
}

/// Computes taskbar-safe `(x, y)` physical coordinates for the detached Settings window
/// relative to the main lyrics overlay inside `work_area`:
/// - Opens **below** the overlay if there is enough room above the taskbar.
/// - Otherwise opens **upward above** the overlay (e.g., when preview is at bottom-right).
/// - Horizontally right-aligns when the preview is in the right half of the monitor,
///   left-aligns in the left half, and clamps strictly inside `work_area`.
pub fn compute_settings_position(
    main_rect: MonitorRect,
    settings_size: (u32, u32),
    work_area: MonitorRect,
    gap_px: i32,
) -> (i32, i32) {
    let sw = settings_size.0 as i64;
    let sh = settings_size.1 as i64;
    let gap = gap_px as i64;

    let wa_left = work_area.x as i64;
    let wa_top = work_area.y as i64;
    let wa_right = wa_left + work_area.width as i64;
    let wa_bottom = wa_top + work_area.height as i64;

    let main_left = main_rect.x as i64;
    let main_top = main_rect.y as i64;
    let main_right = main_left + main_rect.width as i64;
    let main_bottom = main_top + main_rect.height as i64;

    let space_below = wa_bottom - (main_bottom + gap);
    let space_above = (main_top - gap) - wa_top;

    let raw_y = if space_below >= sh {
        main_bottom + gap
    } else if space_above >= sh || space_above >= space_below {
        main_top - sh - gap
    } else {
        main_bottom + gap
    };

    let main_center_x = main_left + (main_rect.width as i64 / 2);
    let wa_center_x = wa_left + (work_area.width as i64 / 2);
    let raw_x = if main_center_x >= wa_center_x {
        main_right - sw
    } else {
        main_left
    };

    let max_x = (wa_right - sw).max(wa_left);
    let max_y = (wa_bottom - sh).max(wa_top);

    let clamped_x = raw_x.clamp(wa_left, max_x) as i32;
    let clamped_y = raw_y.clamp(wa_top, max_y) as i32;
    (clamped_x, clamped_y)
}

/// Computes a sleek horizontal strip rectangle snapped inside the Windows taskbar band
/// derived from the difference between `monitor_rect` and `work_area`.
/// Falls back cleanly to a bottom-edge strip if the taskbar is auto-hidden (`work_area == monitor_rect`).
pub fn compute_taskbar_dock_rect(
    monitor_rect: MonitorRect,
    work_area: MonitorRect,
    align: &str,
    strip_width_px: u32,
    fallback_height_px: u32,
    min_width_px: u32,
    min_height_px: u32,
) -> MonitorRect {
    let m_left = monitor_rect.x;
    let m_top = monitor_rect.y;
    let m_right = m_left + monitor_rect.width as i32;
    let m_bottom = m_top + monitor_rect.height as i32;

    let wa_top = work_area.y;
    let wa_bottom = wa_top + work_area.height as i32;

    let bottom_bar = (m_bottom - wa_bottom).max(0) as u32;
    let top_bar = (wa_top - m_top).max(0) as u32;
    let min_h = min_height_px.max(36);

    let (raw_y, raw_h) = if bottom_bar >= 28 {
        (wa_bottom, bottom_bar)
    } else if top_bar >= 28 {
        (m_top, top_bar)
    } else {
        let h = fallback_height_px.max(min_h);
        (m_bottom - h as i32, h)
    };

    let final_h = raw_h.max(min_h).min(monitor_rect.height.max(min_h));
    let clamped_y = raw_y.clamp(m_top, (m_bottom - final_h as i32).max(m_top));

    let min_w = min_width_px.max(280);
    let max_w = monitor_rect.width.saturating_sub(24).max(min_w);
    let safe_w = strip_width_px.clamp(min_w, max_w);
    let margin = 12;

    let x = match align {
        "left" => m_left + margin,
        "right" => m_right - safe_w as i32 - margin,
        _ => m_left + ((monitor_rect.width as i32 - safe_w as i32) / 2),
    };

    let clamped_x = x.clamp(m_left, (m_right - safe_w as i32).max(m_left));
    MonitorRect {
        x: clamped_x,
        y: clamped_y,
        width: safe_w,
        height: final_h,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_bounds_inside_monitor_and_rejects_offscreen() {
        let monitors = vec![MonitorRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        }];
        assert!(bounds_fit_monitors(200, 200, 720, 200, &monitors));
        assert!(!bounds_fit_monitors(3000, 200, 720, 200, &monitors));
        assert!(!bounds_fit_monitors(200, 200, 100, 20, &monitors));
    }

    #[test]
    fn computes_taskbar_dock_strip_on_bottom_and_top_taskbars() {
        let mon = MonitorRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let wa_bottom = MonitorRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1032,
        };
        let strip = compute_taskbar_dock_rect(mon, wa_bottom, "center", 480, 44, 280, 36);
        assert_eq!(strip.y, 1032);
        assert_eq!(strip.height, 48);
        assert_eq!(strip.width, 480);
        assert_eq!(strip.x, 720);

        let wa_top = MonitorRect {
            x: 0,
            y: 44,
            width: 1920,
            height: 1036,
        };
        let top_strip = compute_taskbar_dock_rect(mon, wa_top, "right", 400, 44, 280, 36);
        assert_eq!(top_strip.y, 0);
        assert_eq!(top_strip.height, 44);
        assert_eq!(top_strip.x, 1920 - 400 - 12);

        // High-DPI thin taskbar: enforces scaled min_height without overflowing off bottom edge.
        let wa_thin = MonitorRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1044, // 36px taskbar on 150% DPI where min_height_px = 54
        };
        let hidpi_strip = compute_taskbar_dock_rect(mon, wa_thin, "left", 320, 66, 420, 54);
        assert_eq!(hidpi_strip.height, 54);
        assert_eq!(hidpi_strip.width, 420);
        assert!(hidpi_strip.y + hidpi_strip.height as i32 <= 1080);
    }

    #[test]
    fn places_settings_upward_and_right_aligned_when_overlay_is_bottom_right() {
        let work_area = MonitorRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040, // 40px taskbar excluded
        };
        let main_rect = MonitorRect {
            x: 1300,
            y: 860,
            width: 580,
            height: 140,
        };
        let (x, y) = compute_settings_position(main_rect, (368, 560), work_area, 10);
        // Right-aligned with main (1300 + 580 - 368 = 1512)
        assert_eq!(x, 1512);
        // Placed upward above main (860 - 560 - 10 = 290), well above taskbar (1040)
        assert_eq!(y, 290);
        assert!(y + 560 <= 1040);
    }

    #[test]
    fn places_settings_downward_and_left_aligned_when_overlay_is_top_left() {
        let work_area = MonitorRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        };
        let main_rect = MonitorRect {
            x: 40,
            y: 40,
            width: 600,
            height: 140,
        };
        let (x, y) = compute_settings_position(main_rect, (368, 560), work_area, 10);
        assert_eq!(x, 40);
        assert_eq!(y, 190); // 40 + 140 + 10
    }

    #[test]
    fn clamps_settings_inside_secondary_monitor_work_area() {
        let work_area = MonitorRect {
            x: -1920,
            y: 0,
            width: 1920,
            height: 1040,
        };
        let main_rect = MonitorRect {
            x: -1910,
            y: 900,
            width: 340,
            height: 120,
        };
        let (x, y) = compute_settings_position(main_rect, (368, 560), work_area, 10);
        assert!(x >= -1920 && x + 368 <= 0);
        assert!(y >= 0 && y + 560 <= 1040);
    }
}
