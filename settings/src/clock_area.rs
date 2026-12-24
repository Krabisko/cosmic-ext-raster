//! A frame around the clock on the preview picture, to drag it with the mouse or a finger.

use crate::Message;
use ascii_wallpaper_common::{ClockBox, SCREEN};
use cosmic::iced::mouse::{self, Cursor, Interaction};
use cosmic::iced::widget::Action;
use cosmic::iced::{Event, Point, Rectangle, Renderer, Size, touch};
use cosmic::widget::canvas::{self, Frame, Geometry, Path, Stroke};

/// Lies exactly on the preview picture.
pub struct ClockArea {
    pub clock: ClockBox,
}

/// Where the clock was grabbed, measured from its upper left corner.
type Grab = Option<(f64, f64)>;

/// The mouse in the units of the wallpaper, also outside of the picture.
fn on_screen(cursor: Cursor, bounds: Rectangle) -> Option<(f64, f64)> {
    let units = SCREEN / f64::from(bounds.width.max(1.0));
    cursor.position().map(|p| (f64::from(p.x - bounds.x) * units, f64::from(p.y - bounds.y) * units))
}

impl ClockArea {
    fn hovered(&self, bounds: Rectangle, cursor: Cursor) -> bool {
        cursor.is_over(bounds) && on_screen(cursor, bounds).is_some_and(|(x, y)| self.clock.contains(x, y))
    }
}

impl canvas::Program<Message, cosmic::Theme, Renderer> for ClockArea {
    type State = Grab;

    fn update(&self, grab: &mut Grab, event: &Event, bounds: Rectangle, cursor: Cursor) -> Option<Action<Message>> {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) | Event::Touch(touch::Event::FingerPressed { .. }) => {
                let (x, y) = on_screen(cursor, bounds).filter(|_| self.hovered(bounds, cursor))?;
                *grab = Some((x - self.clock.left, y - self.clock.top));
                Some(Action::request_redraw().and_capture())
            }
            // Also without a known position, or the clock would stick to the mouse.
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) | Event::Touch(touch::Event::FingerLifted { .. } | touch::Event::FingerLost { .. }) => {
                grab.take().map(|_| Action::request_redraw().and_capture())
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) | Event::Touch(touch::Event::FingerMoved { .. }) => match *grab {
                Some((dx, dy)) => {
                    let (x, y) = on_screen(cursor, bounds)?;
                    Some(Action::publish(Message::ClockMoved(x - dx, y - dy)).and_capture())
                }
                None => Some(Action::request_redraw()), // the frame lights up below the mouse
            },
            _ => None,
        }
    }

    fn draw(&self, grab: &Grab, renderer: &Renderer, theme: &cosmic::Theme, bounds: Rectangle, cursor: Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let k = f64::from(bounds.width) / SCREEN;
        let c = &self.clock;
        let area = Path::rounded_rectangle(
            Point::new((c.left * k) as f32 - 4.0, (c.top * k) as f32 - 4.0),
            Size::new((c.width * k) as f32 + 8.0, (c.height * k) as f32 + 8.0),
            4.0.into(),
        );
        let active = grab.is_some() || self.hovered(bounds, cursor);
        let mut color: cosmic::iced::Color = theme.cosmic().accent_color().into();
        frame.stroke(&area, Stroke::default().with_color(color).with_width(if active { 2.5 } else { 1.5 }));
        color.a = if active { 0.25 } else { 0.08 };
        frame.fill(&area, color);
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(&self, grab: &Grab, bounds: Rectangle, cursor: Cursor) -> Interaction {
        if grab.is_some() {
            Interaction::Grabbing
        } else if self.hovered(bounds, cursor) {
            Interaction::Grab
        } else {
            Interaction::None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmic::widget::canvas::Program;

    /// The picture is 960 wide, half of the screen, and does not start at the corner of the window.
    const PICTURE: Rectangle = Rectangle { x: 100.0, y: 50.0, width: 960.0, height: 540.0 };

    fn send(area: &ClockArea, grab: &mut Grab, event: mouse::Event, at: Option<(f32, f32)>) -> Option<Message> {
        let cursor = at.map_or(Cursor::Unavailable, |(x, y)| Cursor::Available(Point::new(x, y)));
        area.update(grab, &Event::Mouse(event), PICTURE, cursor).and_then(|a| a.into_inner().0)
    }

    #[test]
    fn dragging() {
        let clock = ClockBox { left: 200.0, top: 100.0, width: 400.0, height: 200.0, digits: 150.0, scale: 0.5, text: 1.0 };
        let (area, mut grab) = (ClockArea { clock }, None);
        let press = mouse::Event::ButtonPressed(mouse::Button::Left);
        let release = mouse::Event::ButtonReleased(mouse::Button::Left);
        let moved = |x, y| (mouse::Event::CursorMoved { position: Point::new(x, y) }, Some((x, y)));

        send(&area, &mut grab, press, Some((150.0, 60.0)));
        assert_eq!(grab, None, "beside the clock");
        send(&area, &mut grab, press, Some((210.0, 110.0)));
        assert_eq!(grab, Some((20.0, 20.0)));
        for ((x, y), (left, top)) in [((260.0, 130.0), (300.0, 140.0)), ((20.0, 900.0), (-180.0, 1680.0))] {
            let (event, at) = moved(x, y);
            let Some(Message::ClockMoved(l, t)) = send(&area, &mut grab, event, at) else { panic!("does not move") };
            assert_eq!((l, t), (left, top));
        }
        send(&area, &mut grab, release, None);
        assert_eq!(grab, None, "let go outside of the window");
        let (event, at) = moved(260.0, 130.0);
        assert!(send(&area, &mut grab, event, at).is_none(), "no longer moves");
    }
}
