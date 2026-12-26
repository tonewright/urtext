// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;
use std::convert::Infallible;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Condvar, Mutex, MutexGuard};

// How far work may run ahead of the next answer to take. Far, so that one long item does not hold up small ones.
const AHEAD: usize = 16_384;
// Waiting answers stay in memory. Past this many bytes of them, only the next item to take may begin.
const HELD: usize = 256 << 20;

/// Runs `work` over every item on `threads` threads and returns the answers in the items' order. Each thread keeps one
/// `W`.
pub fn each<T: Sync, W: Default, R: Send>(items: &[T], threads: usize, work: impl Fn(&mut W, &T) -> R + Sync) -> Vec<R> {
    let mut answers = Vec::with_capacity(items.len());
    // Every answer is kept, so holding work back would save no memory.
    let Ok(()) = line_up(items, threads, usize::MAX, |_| 0, work, |answer| {
        answers.push(answer);
        Ok::<(), Infallible>(())
    });
    answers
}

/// Runs `work` as [`each`] does, and hands each answer to `take` on the calling thread, in the items' order. Work
/// pauses while too many answers wait, by number or by bytes, which `size` returns. If `take` fails, the rest is not
/// done.
pub fn in_turn<T: Sync, W: Default, R: Send, E>(items: &[T], threads: usize, size: impl Fn(&R) -> usize + Sync, work: impl Fn(&mut W, &T) -> R + Sync, take: impl FnMut(R) -> Result<(), E>) -> Result<(), E> {
    line_up(items, threads, AHEAD, size, work, take)
}

fn line_up<T: Sync, W: Default, R: Send, E>(items: &[T], threads: usize, ahead: usize, size: impl Fn(&R) -> usize + Sync, work: impl Fn(&mut W, &T) -> R + Sync, mut take: impl FnMut(R) -> Result<(), E>) -> Result<(), E> {
    let (next, line) = (AtomicUsize::new(0), Line::default());
    std::thread::scope(|scope| {
        // This guard must exist before the first thread starts. If a later one cannot start, the scope waits for those
        // that run, and only the guard ends them.
        let _ending = Ending { line: &line, however: true };
        for _ in 0..threads.clamp(1, items.len().max(1)) {
            scope.spawn(|| {
                let (mut held, _ending) = (W::default(), Ending { line: &line, however: false });
                loop {
                    let n = next.fetch_add(1, Relaxed);
                    let Some(item) = items.get(n) else { return };
                    if !line.admits(n, ahead) {
                        return;
                    }
                    let answer = work(&mut held, item);
                    line.join(n, size(&answer), answer);
                }
            });
        }
        for n in 0..items.len() {
            match line.leave(n) {
                Some(answer) => take(answer)?,
                None => break,
            }
        }
        Ok(())
    })
}

struct Line<R> {
    held: Mutex<Held<R>>,
    made: Condvar,
    taken: Condvar,
}

struct Held<R> {
    answers: BTreeMap<usize, (usize, R)>,
    bytes: usize,
    turn: usize,
    ended: bool,
}

impl<R> Default for Line<R> {
    fn default() -> Self {
        Line { held: Mutex::new(Held { answers: BTreeMap::new(), bytes: 0, turn: 0, ended: false }), made: Condvar::new(), taken: Condvar::new() }
    }
}

impl<R> Line<R> {
    fn held(&self) -> MutexGuard<'_, Held<R>> {
        self.held.lock().expect("nothing panics while it holds the line")
    }

    // Waits until item `n` may begin. False if no more answers are taken.
    fn admits(&self, n: usize, ahead: usize) -> bool {
        let held = self.taken.wait_while(self.held(), |held| !held.ended && n != held.turn && (n - held.turn >= ahead || held.bytes > HELD));
        !held.expect("nothing panics while it holds the line").ended
    }

    fn join(&self, n: usize, bytes: usize, answer: R) {
        let mut held = self.held();
        held.bytes += bytes;
        held.answers.insert(n, (bytes, answer));
        if n == held.turn {
            self.made.notify_one();
        }
    }

    // Waits for answer `n`. `None` if a worker panicked before it was made.
    fn leave(&self, n: usize) -> Option<R> {
        let mut held = self.held();
        held.turn = n;
        self.taken.notify_all();
        let mut held = self.made.wait_while(held, |held| !held.ended && !held.answers.contains_key(&n)).expect("nothing panics while it holds the line");
        let (bytes, answer) = held.answers.remove(&n)?;
        held.bytes -= bytes;
        Some(answer)
    }
}

// Wakes every waiting thread when its owner leaves, so that none waits forever: the caller always, a worker if it
// panics.
struct Ending<'l, R> {
    line: &'l Line<R>,
    however: bool,
}

impl<R> Drop for Ending<'_, R> {
    fn drop(&mut self) {
        if self.however || std::thread::panicking() {
            self.line.held().ended = true;
            self.line.made.notify_all();
            self.line.taken.notify_all();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{each, in_turn, AHEAD, HELD};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    #[test]
    fn answers_come_in_the_items_order_whichever_thread_made_them_and_the_work_goes_no_further_ahead_than_it_may() {
        let (items, begun): (Vec<usize>, AtomicUsize) = ((0..3 * AHEAD).collect(), AtomicUsize::new(0));
        let mut taken = 0;
        let work = |held: &mut usize, n: &usize| {
            *held += 1;
            begun.fetch_add(1, Relaxed);
            (*n, *held <= items.len())
        };
        let done = in_turn(&items, 7, |_| 0, work, |(n, own)| {
            assert!((n, own) == (taken, true) && begun.load(Relaxed) <= n + AHEAD);
            taken += 1;
            Ok::<(), ()>(())
        });
        assert_eq!((done, taken), (Ok(()), items.len()));
        assert_eq!(each(&[0usize; 0], 7, |_: &mut (), n| *n), []);
    }

    #[test]
    fn a_long_item_holds_none_of_the_rest_back_where_every_answer_is_kept() {
        let (items, begun): (Vec<usize>, AtomicUsize) = ((0..2 * AHEAD).collect(), AtomicUsize::new(0));
        let answers = each(&items, 2, |_: &mut (), n| {
            begun.fetch_add(1, Relaxed);
            while *n == 0 && begun.load(Relaxed) < items.len() {
                std::thread::yield_now();
            }
            *n
        });
        assert_eq!(answers, items);
    }

    #[test]
    fn no_more_is_begun_while_too_many_bytes_wait_but_what_is_taken_next() {
        let (items, begun): (Vec<usize>, AtomicUsize) = ((0..100).collect(), AtomicUsize::new(0));
        let work = |_: &mut (), n: &usize| {
            begun.fetch_add(1, Relaxed);
            *n
        };
        let done = in_turn(&items, 4, |_| HELD, work, |n| {
            assert!(begun.load(Relaxed) <= n + 7, "{n}");
            Ok::<(), ()>(())
        });
        assert_eq!(done, Ok(()));
    }

    #[test]
    fn work_ends_where_an_answer_is_not_taken_or_a_worker_panics() {
        let (items, begun) = (vec![(); 100 * AHEAD], AtomicUsize::new(0));
        let work = |_: &mut (), _: &()| _ = begun.fetch_add(1, Relaxed);
        assert_eq!(in_turn(&items, 0, |()| 0, work, |()| Err("full")), Err("full"));
        assert!(begun.load(Relaxed) <= AHEAD);
        let panics = std::panic::catch_unwind(|| each(&items, 3, |_: &mut (), _| panic!("a worker's own")));
        assert!(panics.is_err());
    }
}
