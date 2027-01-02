use std::cell::RefCell;

use crate::engine::eval::nnue::{inference::permutation, network::L1};

thread_local! {
    static STATS: RefCell<Option<Stats>> = const { RefCell::new(None) };
}

struct Stats {
    order: [usize; L1 / 2],
    activations: Option<[usize; L1 / 2]>,
    source_nnz_blocks: u64,
    reordered_nnz_blocks: u64,
    total_blocks: u64,
}

impl Stats {
    fn collect(order: &[usize; L1 / 2], workload: &impl Fn(), collect_activations: bool) -> Self {
        STATS.set(Some(Self {
            order: *order,
            activations: collect_activations.then_some([0; L1 / 2]),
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
                for (count, value) in activations.iter_mut().zip(reordered) {
                    *count += usize::from(value != 0);
                }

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
    activations: [usize; L1 / 2],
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
    let activations = first.activations.unwrap();
    let new_order = permutation::indices(&activations).map(|i| original[i]);
    let second = Stats::collect(&new_order, &bench, false);
    assert_eq!(first.total_blocks, second.total_blocks);

    Report {
        activations,
        original: first.reordered_nnz_blocks,
        source: first.source_nnz_blocks,
        new: second.reordered_nnz_blocks,
        total: first.total_blocks,
    }
}

pub fn report(workload: impl Fn()) {
    let stats = measure(&permutation::indices(&permutation::L0_ACTIVATIONS), workload);

    println!("No permutation: {:.2}%", nnz_percentage(stats.original, stats.total));
    println!("Current permutation: {:.2}%", nnz_percentage(stats.source, stats.total));
    println!("New permutation: {:.2}%", nnz_percentage(stats.new, stats.total));

    println!("\npub const L0_ACTIVATIONS: [usize; L1 / 2] = [");
    for row in stats.activations.chunks(12) {
        let counts = row.iter().map(usize::to_string).collect::<Vec<_>>();
        println!("    {},", counts.join(", "));
    }
    println!("];");
}

fn nnz_percentage(nnz: u64, total: u64) -> f64 {
    100.0 * nnz as f64 / total as f64
}
