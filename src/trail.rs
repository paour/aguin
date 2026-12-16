/// Older places than this are forgotten.
const MAX_PLACES: usize = 100;

/// The places that Back and Forward lead to, the nearest one last.
pub struct Trail<T> {
    back: Vec<T>,
    forward: Vec<T>,
}

impl<T> Default for Trail<T> {
    fn default() -> Self {
        Self {
            back: Vec::new(),
            forward: Vec::new(),
        }
    }
}

impl<T> Trail<T> {
    /// Remembers the place that the user leaves for a new one.
    pub fn leave(&mut self, place: T) {
        self.forward.clear();
        self.back.push(place);
        if self.back.len() > MAX_PLACES {
            self.back.remove(0);
        }
    }

    /// Returns the place to go to, and keeps the current one for the way back.
    pub fn step(&mut self, forward: bool, current: T) -> Option<T> {
        let (from, to) = if forward {
            (&mut self.forward, &mut self.back)
        } else {
            (&mut self.back, &mut self.forward)
        };
        let place = from.pop()?;
        to.push(current);
        Some(place)
    }

    pub fn can_step(&self, forward: bool) -> bool {
        let places = if forward { &self.forward } else { &self.back };
        !places.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_back_and_forward_until_a_new_place() {
        let mut trail = Trail::default();
        assert_eq!(trail.step(false, 'a'), None);
        assert!(!trail.can_step(true), "a failed step leaves no trace");
        trail.leave('a');
        trail.leave('b');
        assert_eq!(trail.step(false, 'c'), Some('b'));
        assert_eq!(trail.step(false, 'b'), Some('a'));
        assert!(!trail.can_step(false) && trail.can_step(true));
        assert_eq!(trail.step(true, 'a'), Some('b'));
        trail.leave('b');
        assert!(!trail.can_step(true), "a new place ends the way forward");
        assert_eq!(trail.step(false, 'd'), Some('b'));
    }

    #[test]
    fn forgets_the_oldest_places() {
        let mut trail = Trail::default();
        for place in 0..=MAX_PLACES {
            trail.leave(place);
        }
        assert_eq!(trail.back.len(), MAX_PLACES);
        assert_eq!(trail.back[0], 1);
    }
}
