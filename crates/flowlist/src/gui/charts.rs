//! Lightweight charts drawn directly with GPUI's canvas painter. The report
//! pages use flat, theme-aware figures with hoverable data points so they read
//! like printed reports rather than glossy dashboard widgets.

use gpui::{
    AnyElement, Background, Bounds, Context, Corners, Div, Hsla, IntoElement, Path, PathBuilder,
    Pixels, Window, div, point, prelude::*, px, size,
};

use super::theme::Theme;
use super::widgets::TipExt;
use super::{FlowlistApp, sid};

const PLOT_TOP: f32 = 12.0;
const PLOT_BOTTOM: f32 = 12.0;
const AXIS_WIDTH: f32 = 36.0;

pub(super) struct ChartSeries {
    pub(super) values: Vec<f64>,
    pub(super) color: Hsla,
    pub(super) fill: bool,
}

/// A flat figure surface: hairline border, solid theme surface, no sheen.
pub(super) fn card(theme: Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .w_full()
        .rounded_lg()
        .border_1()
        .border_color(theme.border_soft)
        .bg(theme.raised)
        .overflow_hidden()
}

fn tick_step(rough: f64) -> f64 {
    if rough <= 0.0 {
        return 1.0;
    }
    let pow = 10f64.powf(rough.log10().floor());
    let n = rough / pow;
    let nice = if n <= 1.0 {
        1.0
    } else if n <= 2.0 {
        2.0
    } else if n <= 5.0 {
        5.0
    } else {
        10.0
    };
    (nice * pow).max(1.0).round()
}

/// Integer count scale with about four or five clean grid lines.
fn nice_ticks(max_value: f64) -> (f64, Vec<String>) {
    let max_value = max_value.max(0.0);
    let rough = (max_value / 4.0).max(1.0);
    let step = tick_step(rough);
    let top = if max_value <= 0.0 {
        1.0
    } else {
        (max_value / step).ceil() * step
    };
    let intervals = ((top / step).round() as usize).clamp(1, 8);
    let ticks = (0..=intervals)
        .rev()
        .map(|index| format!("{:.0}", index as f64 * step))
        .collect();
    (top, ticks)
}

fn paint_disk(window: &mut Window, cx: f32, cy: f32, radius: f32, color: impl Into<Background>) {
    if radius <= 0.0 {
        return;
    }
    let steps = 40;
    let mut builder = PathBuilder::fill();
    for index in 0..=steps {
        let angle = index as f32 / steps as f32 * std::f32::consts::TAU;
        let x = cx + angle.cos() * radius;
        let y = cy + angle.sin() * radius;
        let corner = point(px(x), px(y));
        if index == 0 {
            builder.move_to(corner);
        } else {
            builder.line_to(corner);
        }
    }
    builder.close();
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

fn ring_segment_path(
    ox: f32,
    oy: f32,
    cx: f32,
    cy: f32,
    outer: f32,
    inner: f32,
    start: f32,
    end: f32,
) -> Option<Path<Pixels>> {
    if end <= start {
        return None;
    }
    let sweep = end - start;
    let steps = ((sweep / std::f32::consts::TAU * 96.0).ceil() as usize).max(2);
    let mut builder = PathBuilder::fill();
    for index in 0..=steps {
        let angle = start + sweep * index as f32 / steps as f32;
        let corner = point(
            px(ox + cx + angle.cos() * outer),
            px(oy + cy + angle.sin() * outer),
        );
        if index == 0 {
            builder.move_to(corner);
        } else {
            builder.line_to(corner);
        }
    }
    for index in (0..=steps).rev() {
        let angle = start + sweep * index as f32 / steps as f32;
        builder.line_to(point(
            px(ox + cx + angle.cos() * inner),
            px(oy + cy + angle.sin() * inner),
        ));
    }
    builder.close();
    builder.build().ok()
}

/// A flat donut ring with a centre figure. The inner cut-out is painted with
/// the card surface so it reads as a clean hole on every theme.
pub(super) fn donut_chart(
    theme: Theme,
    segments: &[(String, usize, Hsla)],
    center_value: String,
    center_label: &str,
    size: f32,
) -> AnyElement {
    let total: usize = segments.iter().map(|(_, value, _)| *value).sum();
    let painted: Vec<(usize, Hsla)> = segments
        .iter()
        .filter(|(_, value, _)| *value > 0)
        .map(|(_, value, color)| (*value, *color))
        .collect();
    let canvas = gpui::canvas(
        move |_, _, _| (),
        move |bounds, _, window, _| {
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            let ox = f32::from(bounds.origin.x);
            let oy = f32::from(bounds.origin.y);
            let cx = w / 2.0;
            let cy = h / 2.0;
            let outer = (w.min(h) / 2.0 - 4.0).max(1.0);
            let inner = outer * 0.63;
            paint_disk(window, ox + cx, oy + cy, outer, theme.field);
            if total > 0 {
                let gap = if painted.len() > 1 { 0.04 } else { 0.0 };
                let mut cursor = -std::f32::consts::FRAC_PI_2;
                for (value, color) in &painted {
                    let sweep = *value as f32 / total as f32 * std::f32::consts::TAU;
                    let start = cursor + gap / 2.0;
                    let end = cursor + sweep - gap / 2.0;
                    if let Some(path) = ring_segment_path(ox, oy, cx, cy, outer, inner, start, end)
                    {
                        window.paint_path(path, *color);
                    }
                    cursor += sweep;
                }
            }
            paint_disk(window, ox + cx, oy + cy, inner, theme.raised);
        },
    );
    div()
        .relative()
        .size(px(size))
        .flex_shrink_0()
        .child(canvas.w_full().h_full())
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_0p5()
                .child(
                    div()
                        .text_size(px(30.))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme.text)
                        .child(center_value),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text_faint)
                        .child(center_label.to_string()),
                ),
        )
        .into_any_element()
}

fn x_label_slots(theme: Theme, labels: &[String], left: f32) -> AnyElement {
    let mut row = div().flex().w_full().pt_1p5().pl(px(left));
    for label in labels {
        row = row.child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .justify_center()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_xs()
                .text_color(theme.text_faint)
                .child(label.clone()),
        );
    }
    row.into_any_element()
}

fn y_axis(theme: Theme, ticks: &[String], height: f32) -> AnyElement {
    let plot_height = (height - PLOT_TOP - PLOT_BOTTOM).max(1.0);
    let count = ticks.len();
    let mut axis = div()
        .relative()
        .w(px(AXIS_WIDTH))
        .flex_shrink_0()
        .h(px(height));
    for (index, tick) in ticks.iter().enumerate() {
        let y = if count > 1 {
            PLOT_TOP + index as f32 / (count - 1) as f32 * plot_height
        } else {
            height / 2.0
        };
        axis = axis.child(
            div()
                .absolute()
                .top(px(y - 7.0))
                .left_0()
                .right(px(8.))
                .flex()
                .justify_end()
                .text_xs()
                .line_height(px(14.))
                .text_color(theme.text_faint)
                .child(tick.clone()),
        );
    }
    axis.into_any_element()
}

fn smooth_contour(builder: &mut PathBuilder, xs: &[f32], ys: &[f32], baseline: Option<f32>) {
    if xs.is_empty() {
        return;
    }
    builder.move_to(point(px(xs[0]), px(ys[0])));
    for index in 0..xs.len().saturating_sub(1) {
        let dx = xs[index + 1] - xs[index];
        builder.cubic_bezier_to(
            point(px(xs[index + 1]), px(ys[index + 1])),
            point(px(xs[index] + dx * 0.42), px(ys[index])),
            point(px(xs[index + 1] - dx * 0.42), px(ys[index + 1])),
        );
    }
    if let Some(baseline) = baseline {
        builder.line_to(point(px(*xs.last().unwrap_or(&xs[0])), px(baseline)));
        builder.line_to(point(px(xs[0]), px(baseline)));
        builder.close();
    }
}

fn hover_slots(
    app: &FlowlistApp,
    cx: &mut Context<FlowlistApp>,
    theme: Theme,
    chart_id: &str,
    selection_key: &str,
    selected: Option<usize>,
    tooltips: Vec<String>,
) -> AnyElement {
    let mut hits = div()
        .id(sid(format!("chart-hits:{chart_id}")))
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .flex();
    for (index, tip) in tooltips.into_iter().enumerate() {
        let is_selected = selected == Some(index);
        let click_key = selection_key.to_string();
        let tip = format!("{tip} · click for details");
        hits = hits.child(
            div()
                .id(sid(format!("chart-slot:{chart_id}:{index}")))
                .flex_1()
                .h_full()
                .cursor_pointer()
                .when(is_selected, |this| this.bg(theme.accent.opacity(0.11)))
                .hover(|style| style.bg(theme.hover.opacity(0.32)))
                .flow_tip(app, cx, theme, tip)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let pair = (click_key.clone(), index);
                    this.report_bucket_selected =
                        if this.report_bucket_selected.as_ref() == Some(&pair) {
                            None
                        } else {
                            Some(pair)
                        };
                    cx.notify();
                })),
        );
    }
    hits.into_any_element()
}

/// Multi-series flat line/area chart. Hover columns expose the full bucket
/// values through tooltips; a hovered column gets a quiet band highlight.
#[allow(clippy::too_many_arguments)]
pub(super) fn area_chart(
    app: &FlowlistApp,
    cx: &mut Context<FlowlistApp>,
    chart_id: &str,
    selection_key: &str,
    selected: Option<usize>,
    theme: Theme,
    series: Vec<ChartSeries>,
    labels: Vec<String>,
    tooltips: Vec<String>,
    height: f32,
) -> AnyElement {
    let count = series
        .iter()
        .map(|line| line.values.len())
        .max()
        .unwrap_or(1)
        .max(1);
    let max_value = series
        .iter()
        .flat_map(|line| line.values.iter().copied())
        .fold(0.0_f64, f64::max);
    let (y_max, ticks) = nice_ticks(max_value);
    let tick_count = ticks.len();
    let painted_series: Vec<(Vec<f64>, Hsla, bool)> = series
        .into_iter()
        .map(|line| (line.values, line.color, line.fill))
        .collect();
    let canvas = gpui::canvas(
        move |_, _, _| (),
        move |bounds, _, window, _| {
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            let ox = f32::from(bounds.origin.x);
            let oy = f32::from(bounds.origin.y);
            let plot_top = oy + PLOT_TOP;
            let plot_bottom = oy + h - PLOT_BOTTOM;
            let plot_height = (plot_bottom - plot_top).max(1.0);
            let x_for = |index: usize| ox + (index as f32 + 0.5) / count as f32 * w;
            let y_for = |value: f64| {
                let fraction = (value / y_max).clamp(0.0, 1.0) as f32;
                plot_bottom - fraction * plot_height
            };
            // Flat translucent washes sit beneath the grid.
            for (values, color, fill) in &painted_series {
                if !*fill || values.len() < 2 {
                    continue;
                }
                let xs: Vec<f32> = (0..values.len()).map(x_for).collect();
                let ys: Vec<f32> = values.iter().map(|value| y_for(*value)).collect();
                let mut builder = PathBuilder::fill();
                smooth_contour(&mut builder, &xs, &ys, Some(plot_bottom));
                if let Ok(path) = builder.build() {
                    window.paint_path(path, color.opacity(0.10));
                }
            }
            // Quiet grid lines.
            if tick_count > 1 {
                for index in 0..tick_count {
                    let fraction = index as f32 / (tick_count - 1) as f32;
                    let y = plot_top + fraction * plot_height;
                    let color = if index == tick_count - 1 {
                        theme.border
                    } else {
                        theme.border_soft
                    };
                    window.paint_quad(gpui::fill(
                        Bounds {
                            origin: point(px(ox), px(y)),
                            size: size(px(w), px(1.0)),
                        },
                        color,
                    ));
                }
            }
            if let Some(index) = selected.filter(|index| *index < count) {
                let x = x_for(index);
                window.paint_quad(gpui::fill(
                    Bounds {
                        origin: point(px(x - 0.75), px(plot_top)),
                        size: size(px(1.5), px(plot_height)),
                    },
                    theme.accent.opacity(0.38),
                ));
            }
            // Crisp strokes with no glow.
            for (values, color, _) in &painted_series {
                if values.len() < 2 {
                    continue;
                }
                let xs: Vec<f32> = (0..values.len()).map(x_for).collect();
                let ys: Vec<f32> = values.iter().map(|value| y_for(*value)).collect();
                let mut line = PathBuilder::stroke(px(2.0));
                smooth_contour(&mut line, &xs, &ys, None);
                if let Ok(path) = line.build() {
                    window.paint_path(path, *color);
                }
            }
            let show_all_dots = count <= 24;
            for (values, color, _) in &painted_series {
                if values.is_empty() {
                    continue;
                }
                for (index, value) in values.iter().enumerate() {
                    let latest = index + 1 == values.len();
                    if !latest && !show_all_dots {
                        continue;
                    }
                    let x = x_for(index);
                    let y = y_for(*value);
                    if latest {
                        paint_disk(window, x, y, 4.8, theme.raised);
                        paint_disk(window, x, y, 3.2, *color);
                    } else {
                        paint_disk(window, x, y, 2.3, *color);
                    }
                }
            }
        },
    );
    let hits = hover_slots(app, cx, theme, chart_id, selection_key, selected, tooltips);
    div()
        .flex()
        .flex_col()
        .w_full()
        .px_4()
        .pb_4()
        .child(
            div()
                .flex()
                .w_full()
                .items_start()
                .child(y_axis(theme, &ticks, height))
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w(px(0.))
                        .h(px(height))
                        .child(canvas.w_full().h_full())
                        .child(hits),
                ),
        )
        .child(x_label_slots(theme, &labels, AXIS_WIDTH))
        .into_any_element()
}

/// Flat rounded vertical bars. Each bar column has a hover tooltip.
#[allow(clippy::too_many_arguments)]
pub(super) fn bar_chart(
    app: &FlowlistApp,
    cx: &mut Context<FlowlistApp>,
    chart_id: &str,
    selection_key: &str,
    selected: Option<usize>,
    theme: Theme,
    values: Vec<f64>,
    labels: Vec<String>,
    tooltips: Vec<String>,
    color: Hsla,
    height: f32,
) -> AnyElement {
    let count = values.len().max(1);
    let max_value = values.iter().copied().fold(0.0_f64, f64::max);
    let (y_max, ticks) = nice_ticks(max_value);
    let tick_count = ticks.len();
    let canvas = gpui::canvas(
        move |_, _, _| (),
        move |bounds, _, window, _| {
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            let ox = f32::from(bounds.origin.x);
            let oy = f32::from(bounds.origin.y);
            let plot_top = oy + PLOT_TOP;
            let plot_bottom = oy + h - PLOT_BOTTOM;
            let plot_height = (plot_bottom - plot_top).max(1.0);
            if tick_count > 1 {
                for index in 0..tick_count {
                    let fraction = index as f32 / (tick_count - 1) as f32;
                    let y = plot_top + fraction * plot_height;
                    let line_color = if index == tick_count - 1 {
                        theme.border
                    } else {
                        theme.border_soft
                    };
                    window.paint_quad(gpui::fill(
                        Bounds {
                            origin: point(px(ox), px(y)),
                            size: size(px(w), px(1.0)),
                        },
                        line_color,
                    ));
                }
            }
            let slot = w / count as f32;
            let bar_width = (slot * 0.54).clamp(4.0, 32.0);
            for (index, value) in values.iter().enumerate() {
                if *value <= 0.0 {
                    continue;
                }
                let fraction = (*value / y_max).clamp(0.0, 1.0) as f32;
                let bar_height = (fraction * plot_height).max(2.0);
                let cx = ox + (index as f32 + 0.5) * slot;
                let radius = (bar_width / 2.0).min(4.0);
                let fill_color = if selected.is_some() && selected != Some(index) {
                    color.opacity(0.45)
                } else {
                    color
                };
                window.paint_quad(
                    gpui::fill(
                        Bounds {
                            origin: point(px(cx - bar_width / 2.0), px(plot_bottom - bar_height)),
                            size: size(px(bar_width), px(bar_height)),
                        },
                        fill_color,
                    )
                    .corner_radii(Corners {
                        top_left: px(radius),
                        top_right: px(radius),
                        bottom_right: px(0.),
                        bottom_left: px(0.),
                    }),
                );
            }
        },
    );
    let hits = hover_slots(app, cx, theme, chart_id, selection_key, selected, tooltips);
    div()
        .flex()
        .flex_col()
        .w_full()
        .px_4()
        .pb_4()
        .child(
            div()
                .flex()
                .w_full()
                .items_start()
                .child(y_axis(theme, &ticks, height))
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w(px(0.))
                        .h(px(height))
                        .child(canvas.w_full().h_full())
                        .child(hits),
                ),
        )
        .child(x_label_slots(theme, &labels, AXIS_WIDTH))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_are_clean_integer_counts_above_the_data() {
        for (max, expected_top) in [(0.0, 1.0), (1.0, 1.0), (3.0, 3.0), (7.0, 8.0), (9.0, 10.0)] {
            let (top, ticks) = nice_ticks(max);
            assert_eq!(top, expected_top, "max {max}");
            assert!(top >= max.max(1.0));
            assert!(ticks.len() >= 2);
            assert_eq!(
                ticks.first().map(String::as_str),
                Some(format!("{top:.0}").as_str())
            );
            assert_eq!(ticks.last().map(String::as_str), Some("0"));
            let numbers: Vec<f64> = ticks.iter().map(|tick| tick.parse().unwrap()).collect();
            assert!(numbers.windows(2).all(|pair| pair[0] > pair[1]));
        }
    }
}
