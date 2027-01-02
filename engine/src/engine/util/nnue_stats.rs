use std::{cell::RefCell, cmp::Reverse};

use crate::engine::eval::nnue::{inference::permutation::L0_PERMUTATION, network::L1};

struct CoActivations {
    counts: Vec<[u64; L1 / 2]>,
}

impl CoActivations {
    fn new() -> Self {
        Self {
            counts: vec![[0; L1 / 2]; L1 / 2],
        }
    }

    fn record(&mut self, side: &[u8; L1 / 2]) {
        let mut active = [0; L1 / 2];
        let mut len = 0;
        for (i, &value) in side.iter().enumerate() {
            if value == 0 {
                continue;
            }

            active[len] = i;
            len += 1;
            let row = &mut self.counts[i];
            for &j in &active[..len] {
                row[j] += 1;
            }
        }
    }

    fn permutation(&self) -> [usize; L1 / 2] {
        let mut order = std::array::from_fn(|i| i);

        for dst in 0..order.len() {
            let block = &order[dst / 4 * 4..dst];
            let best = (dst..order.len())
                .max_by_key(|&candidate| {
                    let i = order[candidate];
                    let score = if block.is_empty() {
                        self.counts[i][i]
                    } else {
                        block.iter().map(|&j| self.counts[i.max(j)][i.min(j)]).sum()
                    };
                    (score, Reverse(i))
                })
                .unwrap();

            order.swap(dst, best);
        }

        order
    }
}

thread_local! {
    static STATS: RefCell<Option<Stats>> = const { RefCell::new(None) };
}

struct Stats {
    order: [usize; L1 / 2],
    activations: Option<CoActivations>,
    source_nnz_blocks: u64,
    reordered_nnz_blocks: u64,
    total_blocks: u64,
}

impl Stats {
    fn collect(order: &[usize; L1 / 2], workload: &impl Fn(), collect_activations: bool) -> Self {
        STATS.set(Some(Self {
            order: *order,
            activations: collect_activations.then(CoActivations::new),
            source_nnz_blocks: 0,
            reordered_nnz_blocks: 0,
            total_blocks: 0,
        }));

        workload();

        STATS.take().unwrap()
    }

    fn record(&mut self, output: &[u8; L1]) {
        for side in output.as_chunks::<{ L1 / 2 }>().0 {
            let reordered = self.order.map(|i| side[i]);

            if let Some(activations) = &mut self.activations {
                activations.record(&reordered);
                self.source_nnz_blocks += nnz_blocks(side);
            }

            self.reordered_nnz_blocks += nnz_blocks(&reordered);
            self.total_blocks += (L1 / 2 / 4) as u64;
        }
    }
}

fn nnz_blocks(side: &[u8; L1 / 2]) -> u64 {
    side.as_chunks::<4>().0.iter().filter(|&&block| block != [0; 4]).count() as u64
}

pub fn record(output: &[u8; L1]) {
    STATS.with_borrow_mut(|stats| {
        if let Some(stats) = stats {
            stats.record(output);
        }
    });
}

struct Report {
    permutation: [usize; L1 / 2],
    original: u64,
    source: u64,
    new: u64,
    total: u64,
}

fn measure(source: &[usize; L1 / 2], bench: impl Fn()) -> Report {
    let mut original = [0; L1 / 2];
    for (dst, &src) in source.iter().enumerate() {
        original[src] = dst;
    }

    let first = Stats::collect(&original, &bench, true);
    let permutation = first.activations.unwrap().permutation();
    let new_order = permutation.map(|i| original[i]);
    let second = Stats::collect(&new_order, &bench, false);
    assert_eq!(first.total_blocks, second.total_blocks);

    Report {
        permutation,
        original: first.reordered_nnz_blocks,
        source: first.source_nnz_blocks,
        new: second.reordered_nnz_blocks,
        total: first.total_blocks,
    }
}

pub fn report(workload: impl Fn()) {
    let stats = measure(&L0_PERMUTATION, workload);

    println!("No permutation: {:.2}%", nnz_percentage(stats.original, stats.total));
    println!("Current permutation: {:.2}%", nnz_percentage(stats.source, stats.total));
    println!("New permutation: {:.2}%", nnz_percentage(stats.new, stats.total));

    println!("\npub const L0_PERMUTATION: [usize; L1 / 2] = [");
    for row in stats.permutation.chunks(16) {
        let indices = row.iter().map(usize::to_string).collect::<Vec<_>>();
        println!("    {},", indices.join(", "));
    }
    println!("];");
}

fn nnz_percentage(nnz: u64, total: u64) -> f64 {
    100.0 * nnz as f64 / total as f64
}
