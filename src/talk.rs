//! What Byte wants to say while it is still saying something else.

use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// Small talk. Nobody misses it.
    Chat,
    /// To a click. Only the newest one matters.
    Answer,
    /// Warnings, reminders and the weather. Each one should be heard.
    News,
}

pub struct Remark {
    pub text: String,
    pub secs: f32,
    pub kind: Kind,
    since: Instant,
}

impl Remark {
    pub fn new(text: String, secs: f32, kind: Kind) -> Self {
        Self { text, secs, kind, since: Instant::now() }
    }

    fn is_old(&self) -> bool {
        self.since.elapsed() > Duration::from_secs(if self.kind == Kind::News { 60 } else { 12 })
    }
}

#[derive(Default)]
pub struct Queue(Vec<Remark>);

impl Queue {
    pub fn push(&mut self, new: Remark) {
        self.0.retain(|r| r.kind != Kind::Chat && (r.kind, new.kind) != (Kind::Answer, Kind::Answer));
        match new.kind {
            Kind::Chat if !self.0.is_empty() => {}
            // You are waiting for it.
            Kind::Answer => self.0.insert(0, new),
            Kind::Chat | Kind::News => self.0.push(new),
        }
        self.0.truncate(4);
    }

    /// What to say now. While news is still on screen, only an answer may take its place.
    pub fn next(&mut self, news_on_screen: bool) -> Option<Remark> {
        self.0.retain(|r| !r.is_old());
        let i = self.0.iter().position(|r| !news_on_screen || r.kind == Kind::Answer)?;
        Some(self.0.remove(i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(queue: &mut Queue) -> Vec<String> {
        std::iter::from_fn(|| queue.next(false)).map(|r| r.text).collect()
    }

    fn filled(remarks: &[(&str, Kind)]) -> Queue {
        let mut q = Queue::default();
        for (text, kind) in remarks {
            q.push(Remark::new(text.to_string(), 5.0, *kind));
        }
        q
    }

    #[test]
    fn no_news_gets_lost() {
        let mut q = filled(&[("chat", Kind::Chat), ("weather", Kind::News), ("too hot", Kind::News), ("more chat", Kind::Chat)]);
        assert_eq!(all(&mut q), ["weather", "too hot"]);
    }

    #[test]
    fn many_clicks_give_one_answer() {
        let mut q = filled(&[("water", Kind::News), ("one", Kind::Answer), ("two", Kind::Answer), ("three", Kind::Answer)]);
        assert_eq!(all(&mut q), ["three", "water"]);
        assert_eq!(all(&mut filled(&[("a", Kind::Chat), ("b", Kind::Chat)])), ["b"]);
    }

    #[test]
    fn news_stays_on_screen() {
        let mut q = filled(&[("weather", Kind::News)]);
        assert!(q.next(true).is_none());
        q.push(Remark::new("boop".into(), 5.0, Kind::Answer));
        assert_eq!(q.next(true).unwrap().text, "boop");
        assert_eq!(all(&mut q), ["weather"]);
    }

    #[test]
    fn forgets_old_remarks() {
        let mut q = filled(&[("news", Kind::News), ("boop", Kind::Answer)]);
        for r in &mut q.0 {
            r.since = Instant::now().checked_sub(Duration::from_secs(20)).unwrap();
        }
        assert_eq!(all(&mut q), ["news"]);
    }
}
