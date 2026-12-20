//! A small consumer. No host files, external packages or network needed.
use soul_runtime::polynomial::Learner;
use soul_runtime::transfer::{Engine, UNKNOWN};

fn main() {
    let mut observations = Learner::default();
    for (x, y) in [(-3, 2), (0, 1), (3, 2), (6, 5)] {
        observations.push(x, y).expect("a valid fixture");
    }
    let law = observations.infer().expect("a consistent quadratic");
    let (numerator, denominator) = law.evaluate(-2).expect("in range");
    assert_eq!((numerator, denominator), (13, 9));
    println!("x = -2 gives {numerator}/{denominator}");

    let mut receiver = Engine::default();
    assert_eq!(receiver.predict(1), UNKNOWN);
    receiver.observe(0, 1).expect("first observation");
    assert_eq!(receiver.predict(0), 1);
    assert_eq!(receiver.predict(1), UNKNOWN);
    assert!(receiver.observe(0, 1).is_err());
    println!("Observed 0 = 1. Unseen 1 withheld. Duplicate rejected.");
}
