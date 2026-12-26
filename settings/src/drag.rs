//! Frames around the clock and the panels on the preview picture, to drag them with the mouse or a finger.

use crate::Message;
use ascii_wallpaper_common::SCREEN;
use cosmic::iced::mouse::{self, Cursor, Interaction};
use cosmic::iced::widget::Action;
use cosmic::iced::{Event, Point, Rectangle, Renderer, Size, touch};
use cosmic::widget::canvas::{self, Frame, Geometry, Path, Stroke};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Item {
    System,
    Weather,
    Clock,
}

/// Where an item is, on a screen 1920 wide.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub item: Item,
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

/// Lies exactly on the preview picture. The last place is on top, as in the wallpaper.
pub struct DragArea {
    pub places: Vec<Place>,
}

/// What was grabbed and where, measured from its upper left corner.
type Grab = Option<(Item, f64, f64)>;

/// The mouse in the units of the wallpaper, also outside of the picture.
fn on_screen(cursor: Cursor, bounds: Rectangle) -> Option<(f64, f64)> {
    let units = SCREEN / f64::from(bounds.width.max(1.0));
    cursor.position().map(|p| (f64::from(p.x - bounds.x) * units, f64::from(p.y - bounds.y) * units))
}

impl DragArea {
    fn hovered(&self, bounds: Rectangle, cursor: Cursor) -> Option<&Place> {
        let (x, y) = on_screen(cursor, bounds).filter(|_| cursor.is_over(bounds))?;
        self.places.iter().rev().find(|p| (p.left..=p.left + p.width).contains(&x) && (p.top..=p.top + p.height).contains(&y))
    }
}

impl canvas::Program<Message, cosmic::Theme, Renderer> for DragArea {
    type State = Grab;

    fn update(&self, grab: &mut Grab, event: &Event, bounds: Rectangle, cursor: Cursor) -> Option<Action<Message>> {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) | Event::Touch(touch::Event::FingerPressed { .. }) => {
                let ((x, y), place) = (on_screen(cursor, bounds)?, self.hovered(bounds, cursor)?);
                *grab = Some((place.item, x - place.left, y - place.top));
                Some(Action::request_redraw().and_capture())
            }
            // Also without a known position, or it would stick to the mouse.
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) | Event::Touch(touch::Event::FingerLifted { .. } | touch::Event::FingerLost { .. }) => {
                grab.take().map(|_| Action::request_redraw().and_capture())
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) | Event::Touch(touch::Event::FingerMoved { .. }) => match *grab {
                Some((item, dx, dy)) => {
                    let (x, y) = on_screen(cursor, bounds)?;
                    Some(Action::publish(Message::Moved(item, x - dx, y - dy)).and_capture())
                }
                None => Some(Action::request_redraw()), // the frame lights up below the mouse
            },
            _ => None,
        }
    }

    fn draw(&self, grab: &Grab, renderer: &Renderer, theme: &cosmic::Theme, bounds: Rectangle, cursor: Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let k = f64::from(bounds.width) / SCREEN;
        let chosen = grab.map(|g| g.0).or_else(|| self.hovered(bounds, cursor).map(|p| p.item));
        for c in &self.places {
            let area = Path::rounded_rectangle(
                Point::new((c.left * k) as f32 - 4.0, (c.top * k) as f32 - 4.0),
                Size::new((c.width * k) as f32 + 8.0, (c.height * k) as f32 + 8.0),
                4.0.into(),
            );
            let active = chosen == Some(c.item);
            let mut color: cosmic::iced::Color = theme.cosmic().accent_color().into();
            frame.stroke(&area, Stroke::default().with_color(color).with_width(if active { 2.5 } else { 1.5 }));
            color.a = if active { 0.25 } else { 0.08 };
            frame.fill(&area, color);
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(&self, grab: &Grab, bounds: Rectangle, cursor: Cursor) -> Interaction {
        if grab.is_some() {
            Interaction::Grabbing
        } else if self.hovered(bounds, cursor).is_some() {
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

    fn send(area: &DragArea, grab: &mut Grab, event: mouse::Event, at: Option<(f32, f32)>) -> Option<Message> {
        let cursor = at.map_or(Cursor::Unavailable, |(x, y)| Cursor::Available(Point::new(x, y)));
        area.update(grab, &Event::Mouse(event), PICTURE, cursor).and_then(|a| a.into_inner().0)
    }

    #[test]
    fn dragging() {
        let below = Place { item: Item::Weather, left: 180.0, top: 80.0, width: 100.0, height: 100.0 };
        let clock = Place { item: Item::Clock, left: 200.0, top: 100.0, width: 400.0, height: 200.0 };
        let (area, mut grab) = (DragArea { places: vec![below, clock] }, None);
        let press = mouse::Event::ButtonPressed(mouse::Button::Left);
        let release = mouse::Event::ButtonReleased(mouse::Button::Left);
        let moved = |x, y| (mouse::Event::CursorMoved { position: Point::new(x, y) }, Some((x, y)));

        send(&area, &mut grab, press, Some((150.0, 60.0)));
        assert_eq!(grab, None, "beside both");
        send(&area, &mut grab, press, Some((195.0, 95.0)));
        assert_eq!(grab, Some((Item::Weather, 10.0, 10.0)));
        send(&area, &mut grab, press, Some((210.0, 110.0)));
        assert_eq!(grab, Some((Item::Clock, 20.0, 20.0)), "the upper one");
        for ((x, y), (left, top)) in [((260.0, 130.0), (300.0, 140.0)), ((20.0, 900.0), (-180.0, 1680.0))] {
            let (event, at) = moved(x, y);
            let Some(Message::Moved(Item::Clock, l, t)) = send(&area, &mut grab, event, at) else { panic!("does not move") };
            assert_eq!((l, t), (left, top));
        }
        send(&area, &mut grab, release, None);
        assert_eq!(grab, None, "let go outside of the window");
        let (event, at) = moved(260.0, 130.0);
        assert!(send(&area, &mut grab, event, at).is_none(), "no longer moves");
    }
}
