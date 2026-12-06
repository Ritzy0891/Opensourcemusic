//! Cola de reproducción con aleatorio y repetición. No sabe nada de GTK:
//! guarda los elementos tal cual (en la app, las filas de la biblioteca).

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

impl Repeat {
    pub fn cycle(self) -> Self {
        match self {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        }
    }
}

#[derive(Debug)]
pub struct Queue<T> {
    /// Orden en que se eligió la lista (para volver al quitar el aleatorio).
    original: Vec<T>,
    items: Vec<T>,
    pos: Option<usize>,
    shuffle: bool,
    pub repeat: Repeat,
}

impl<T> Default for Queue<T> {
    fn default() -> Self {
        Self {
            original: Vec::new(),
            items: Vec::new(),
            pos: None,
            shuffle: false,
            repeat: Repeat::Off,
        }
    }
}

impl<T: Clone + PartialEq> Queue<T> {
    /// Empieza a reproducir `list` desde `index`.
    pub fn start(&mut self, list: Vec<T>, index: usize) {
        self.original = list;
        self.items = self.original.clone();
        self.pos = (index < self.items.len()).then_some(index);
        if self.shuffle {
            self.shuffle_rest();
        }
    }

    pub fn clear(&mut self) {
        self.original.clear();
        self.items.clear();
        self.pos = None;
    }

    pub fn items(&self) -> &[T] {
        &self.items
    }

    pub fn pos(&self) -> Option<usize> {
        self.pos
    }

    pub fn current(&self) -> Option<&T> {
        self.items.get(self.pos?)
    }

    pub fn shuffle(&self) -> bool {
        self.shuffle
    }

    pub fn set_shuffle(&mut self, on: bool) {
        if on == self.shuffle {
            return;
        }
        self.shuffle = on;
        if on {
            self.shuffle_rest();
        } else {
            let current = self.current().cloned();
            self.items = self.original.clone();
            self.pos = current.and_then(|c| self.items.iter().position(|t| *t == c));
        }
    }

    /// Siguiente canción. `auto` indica que la anterior terminó sola (para
    /// «repetir una»). Devuelve `None` al acabar la cola sin repetición.
    pub fn next(&mut self, auto: bool) -> Option<&T> {
        let pos = self.pos?;
        let next = if auto && self.repeat == Repeat::One {
            pos
        } else if pos + 1 < self.items.len() {
            pos + 1
        } else if self.repeat != Repeat::Off {
            0
        } else {
            return None;
        };
        self.pos = Some(next);
        self.current()
    }

    pub fn prev(&mut self) -> Option<&T> {
        let pos = self.pos?;
        self.pos = Some(match pos {
            0 if self.repeat != Repeat::Off => self.items.len() - 1,
            0 => 0,
            p => p - 1,
        });
        self.current()
    }

    pub fn jump(&mut self, index: usize) -> Option<&T> {
        if index < self.items.len() {
            self.pos = Some(index);
        }
        self.current()
    }

    /// Pone `item` justo después de la canción actual (si ya estaba en la
    /// cola en otro sitio, se mueve). Con la cola vacía, empieza por ella.
    pub fn play_next(&mut self, item: T) {
        let Some(pos) = self.pos else {
            return self.start(vec![item], 0);
        };
        if self.items[pos] == item {
            return;
        }
        let pos = self.remove_other(&item, pos);
        self.items.insert(pos + 1, item.clone());
        let current = self.items[pos].clone();
        let at = self.original.iter().position(|t| *t == current);
        self.original
            .insert(at.map_or(self.original.len(), |i| i + 1), item);
    }

    /// Pone `item` al final de la cola (si ya estaba en otro sitio, se mueve).
    pub fn enqueue(&mut self, item: T) {
        let Some(pos) = self.pos else {
            return self.start(vec![item], 0);
        };
        if self.items[pos] == item {
            return;
        }
        self.remove_other(&item, pos);
        self.items.push(item.clone());
        self.original.push(item);
    }

    /// Quita `item` de la cola salvo en `pos`; devuelve la nueva `pos`.
    fn remove_other(&mut self, item: &T, pos: usize) -> usize {
        let mut pos = pos;
        let mut i = 0;
        while i < self.items.len() {
            if i != pos && self.items[i] == *item {
                self.items.remove(i);
                if i < pos {
                    pos -= 1;
                }
            } else {
                i += 1;
            }
        }
        self.original.retain(|t| t != item);
        self.pos = Some(pos);
        pos
    }

    /// Deja la canción actual la primera y baraja el resto.
    fn shuffle_rest(&mut self) {
        if let Some(pos) = self.pos {
            self.items.swap(0, pos);
            self.pos = Some(0);
        }
        let start = usize::from(self.pos.is_some());
        let rest = &mut self.items[start..];
        // Fisher–Yates con el generador de GLib (sin dependencias extra).
        for i in (1..rest.len()).rev() {
            let j = gtk::glib::random_int_range(0, i as i32 + 1) as usize;
            rest.swap(i, j);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn queue(n: u32) -> Queue<u32> {
        let mut q = Queue::default();
        q.start((0..n).collect(), 0);
        q
    }

    #[test]
    fn stops_at_end_without_repeat() {
        let mut q = queue(2);
        assert_eq!(q.next(true), Some(&1));
        assert_eq!(q.next(true), None);
    }

    #[test]
    fn repeat_all_wraps_and_one_repeats() {
        let mut q = queue(2);
        q.repeat = Repeat::All;
        q.next(true);
        assert_eq!(q.next(true), Some(&0));
        q.repeat = Repeat::One;
        assert_eq!(q.next(true), Some(&0));
        // Pulsar «siguiente» a mano sí avanza.
        assert_eq!(q.next(false), Some(&1));
    }

    #[test]
    fn shuffle_keeps_current_first_and_restores_order() {
        let mut q = Queue::default();
        q.start((0..50).collect(), 7);
        q.set_shuffle(true);
        assert_eq!(q.current(), Some(&7));
        assert_eq!(q.pos(), Some(0));
        let mut sorted = q.items().to_vec();
        sorted.sort();
        assert_eq!(sorted, (0..50).collect::<Vec<_>>());
        q.next(false);
        let now = *q.current().unwrap();
        q.set_shuffle(false);
        assert_eq!(q.current(), Some(&now));
        assert_eq!(q.items(), (0..50).collect::<Vec<_>>().as_slice());
    }

    #[test]
    fn play_next_moves_after_current() {
        let mut q = queue(5);
        q.jump(1);
        q.play_next(4);
        assert_eq!(q.items(), &[0, 1, 4, 2, 3]);
        assert_eq!(q.current(), Some(&1));
        q.play_next(0);
        assert_eq!(q.items(), &[1, 0, 4, 2, 3]);
        assert_eq!(q.pos(), Some(0));
        assert_eq!(q.next(false), Some(&0));
    }

    #[test]
    fn enqueue_moves_to_end_and_starts_empty_queue() {
        let mut q = queue(4);
        q.enqueue(1);
        assert_eq!(q.items(), &[0, 2, 3, 1]);
        assert_eq!(q.current(), Some(&0));
        let mut e = Queue::default();
        e.enqueue(9);
        assert_eq!(e.current(), Some(&9));
    }
}
