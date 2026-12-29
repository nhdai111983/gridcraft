//! NexusOffice: pictures of our own for commands that shared one (original artwork, drawn on the
//! same 16×16 grid as the rest of the set).

use egui::Color32;

use super::{G, Icon};

/// The colours of one drawing: the icon's own, a faint shade of it, the paper, and the accents.
pub(super) struct Ink {
    pub(super) main: Color32,
    pub(super) light: Color32,
    pub(super) paper: Color32,
    pub(super) blue: Color32,
    pub(super) green: Color32,
}

/// Points on the circle around (`x`, `y`), from turn `from` to `to` (in turns, clockwise from the right).
fn arc(x: f32, y: f32, r: f32, from: f32, to: f32) -> Vec<(f32, f32)> {
    (0..=14)
        .map(|i| {
            let a = std::f32::consts::TAU * (from + (to - from) * i as f32 / 14.0);
            (x + r * a.cos(), y + r * a.sin())
        })
        .collect()
}

/// Draws `icon` when it is one of these.
pub(super) fn paint(g: &G<'_>, icon: Icon, ink: &Ink) {
    let c = ink.main;
    match icon {
        // A pen whose barrel is its ink, over the line it has drawn. The outline keeps a black
        // pen visible in the dark theme.
        Icon::InkPen(color) => {
            let barrel = [(4.6, 9.2), (11.2, 2.0), (13.8, 4.4), (7.2, 11.6)];
            g.poly(&barrel, color);
            g.closed(&barrel, c, 0.9);
            g.poly(&[(4.6, 9.2), (7.2, 11.6), (3.4, 12.6)], c);
            g.line(&[(2.0, 14.6), (13.5, 14.6)], color, 1.7);
        }
        // A broad, blunt pen over a wide band of its ink.
        Icon::Marker(color) => {
            g.poly(&[(1.5, 11.8), (14.5, 11.8), (14.5, 15.2), (1.5, 15.2)], color);
            let barrel = [(5.0, 6.6), (9.8, 1.2), (14.0, 5.0), (9.2, 10.2)];
            g.poly(&barrel, color);
            g.closed(&barrel, c, 0.9);
            g.poly(&[(5.0, 6.6), (9.2, 10.2), (4.2, 10.8)], c);
        }
        // One to one: the sheet at its own size.
        Icon::ZoomActual => {
            g.rect(1.5, 3.0, 13.0, 10.0, None, Some(c));
            g.line(&[(4.0, 6.4), (5.4, 5.4), (5.4, 10.6)], c, 1.3);
            g.circle(8.0, 6.9, 0.75, Some(ink.blue), None);
            g.circle(8.0, 9.7, 0.75, Some(ink.blue), None);
            g.line(&[(10.4, 6.4), (11.8, 5.4), (11.8, 10.6)], c, 1.3);
        }
        // A selected block between corner marks that move apart.
        Icon::ZoomSelection => {
            g.rect(5.0, 5.5, 6.0, 5.0, Some(ink.blue.gamma_multiply(0.35)), Some(ink.blue));
            for (x, y, dx, dy) in [(1.5, 2.0, 1.0, 1.0), (14.5, 2.0, -1.0, 1.0), (1.5, 14.0, 1.0, -1.0), (14.5, 14.0, -1.0, -1.0)] {
                g.line(&[(x + 3.2 * dx, y), (x, y), (x, y + 3.2 * dy)], c, 1.3);
            }
        }
        // Three small tables on the left, and the one they are made into.
        Icon::Consolidate => {
            for y in [1.5, 6.3, 11.1] {
                g.rect(1.0, y, 4.4, 3.4, Some(ink.paper), Some(c));
                g.stroke(&[(1.0, y + 1.5), (5.4, y + 1.5)], c);
            }
            g.stroke(&[(6.3, 8.0), (7.6, 8.0)], ink.blue);
            g.poly(&[(9.2, 8.0), (7.2, 6.4), (7.2, 9.6)], ink.blue);
            g.rect(10.0, 3.0, 5.2, 10.0, Some(ink.paper), Some(ink.green));
            g.poly(&[(10.0, 3.0), (15.2, 3.0), (15.2, 5.6), (10.0, 5.6)], ink.green);
            for y in [8.0, 10.5] {
                g.stroke(&[(10.0, y), (15.2, y)], ink.green);
            }
        }
        // A search line over the commands it finds.
        Icon::CommandList => {
            g.rect(1.5, 1.5, 13.0, 4.6, None, Some(c));
            g.circle(4.2, 3.6, 1.1, None, Some(ink.blue));
            g.stroke(&[(5.1, 4.4), (6.0, 5.2)], ink.blue);
            for y in [8.6, 11.3, 14.0] {
                g.circle(3.0, y, 0.8, Some(ink.blue), None);
                g.stroke(&[(5.4, y), (13.5, y)], c);
            }
        }
        // A small robot: an assistant drives the window.
        Icon::Agent => {
            g.rect(3.0, 5.0, 10.0, 8.0, Some(ink.paper), Some(c));
            g.stroke(&[(8.0, 5.0), (8.0, 2.6)], c);
            g.circle(8.0, 2.0, 1.1, Some(ink.green), None);
            g.circle(5.9, 8.4, 1.0, Some(ink.blue), None);
            g.circle(10.1, 8.4, 1.0, Some(ink.blue), None);
            g.stroke(&[(6.0, 11.0), (10.0, 11.0)], c);
            g.stroke(&[(1.5, 7.5), (1.5, 10.5)], c);
            g.stroke(&[(14.5, 7.5), (14.5, 10.5)], c);
        }
        // A bound notebook with its entries ticked off.
        Icon::Journal => {
            g.rect(3.0, 1.5, 11.0, 13.0, Some(ink.paper), Some(c));
            for y in [3.8, 8.0, 12.2] {
                g.stroke(&[(1.5, y), (4.4, y)], c);
            }
            for y in [4.8, 8.2, 11.6] {
                g.line(&[(6.0, y), (6.8, y + 0.9), (8.2, y - 0.9)], ink.green, 1.1);
                g.stroke(&[(9.4, y), (12.2, y)], ink.light);
            }
        }
        // Two arrows chasing each other round.
        Icon::Updates => {
            g.line(&arc(8.0, 8.0, 5.2, 0.54, 0.92), ink.blue, 1.4);
            g.poly(&[(14.6, 4.0), (14.0, 8.0), (10.6, 5.6)], ink.blue);
            g.line(&arc(8.0, 8.0, 5.2, 0.04, 0.42), c, 1.4);
            g.poly(&[(1.4, 12.0), (2.0, 8.0), (5.4, 10.4)], c);
        }
        // A script page with a plus: a macro to write.
        Icon::MacroNew => {
            g.rect(2.0, 1.5, 9.0, 12.0, Some(ink.paper), Some(c));
            for y in [4.5, 7.0] {
                g.stroke(&[(4.0, y), (9.0, y)], ink.light);
            }
            g.line(&[(11.5, 8.5), (11.5, 14.5)], ink.green, 1.8);
            g.line(&[(8.5, 11.5), (14.5, 11.5)], ink.green, 1.8);
        }
        _ => {}
    }
}
