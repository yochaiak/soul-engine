use soul_runtime::authorized_transfer::{
    portfolio_inquiry, portfolio_observation_effect, Error, FamilyOrigin, InquiryStatus, Instance,
    Permit, PortfolioInquiryError, PortfolioInquiryStatus, PortfolioObservationError,
    PredictionInspection, PredictionStatus, ENVELOPE_BYTES,
};

fn table(mask: u8) -> u128 {
    (0u8..128).fold(0, |bits, input| {
        bits | ((((input & mask).count_ones() & 1) as u128) << input)
    })
}

fn donor() -> Instance {
    let mut e = Instance::new(30, 10, 0).unwrap();
    for mask in [1, 2, 4, 8, 16, 32, 64, 3, 5] {
        e.learn(table(mask)).unwrap();
    }
    assert_eq!(e.local_profile(), Ok([1, 7, 9, 2]));
    e
}

fn current_samples(e: &mut Instance) {
    e.observe(0, 0).unwrap();
    for bit in 0..7 {
        e.observe(1 << bit, u8::from(bit < 3)).unwrap();
    }
}

#[test]
fn real_transfer_of_discovered_profile_is_scoped_and_revocable() {
    let donor = donor();
    let profile = donor.local_profile().unwrap();
    let permit = Permit::new(30, 10, 11, 2, &profile).unwrap();
    let wire = donor.export(permit).unwrap();
    assert_eq!(wire.len(), ENVELOPE_BYTES);
    let mut recipient = Instance::new(30, 11, 0).unwrap();
    let mut cold = Instance::new(30, 11, 0).unwrap();
    recipient.import(permit, &wire).unwrap();
    current_samples(&mut recipient);
    current_samples(&mut cold);
    for x in 0u8..128 {
        assert_eq!(
            recipient.conditional_prediction(x),
            Some(((x & 7).count_ones() & 1) as u8)
        );
    }
    assert_eq!(cold.conditional_prediction(7), None);
    assert_eq!(recipient.active_generation(), Some(2));
    let floor = recipient.revoke(permit).unwrap();
    assert_eq!(floor, 2);
    assert_eq!(recipient.active_generation(), None);
    assert_eq!(recipient.conditional_prediction(7), None);
    assert_eq!(recipient.import(permit, &wire), Err(Error::StaleGeneration));
    let mut restarted = Instance::new(30, 11, floor).unwrap();
    assert_eq!(restarted.import(permit, &wire), Err(Error::StaleGeneration));
    let next = Permit::new(30, 10, 11, 3, &profile).unwrap();
    restarted
        .import(next, &donor.export(next).unwrap())
        .unwrap();
}

#[test]
fn wrong_scope_recipient_tampering_and_ungranted_export_are_atomic() {
    let donor = donor();
    let profile = donor.local_profile().unwrap();
    let permit = Permit::new(30, 10, 11, 1, &profile).unwrap();
    let wire = donor.export(permit).unwrap();
    let mut recipient = Instance::new(30, 11, 0).unwrap();
    for i in 0..wire.len() {
        let mut altered = wire;
        altered[i] ^= 1;
        assert!(recipient.import(permit, &altered).is_err());
        assert_eq!(recipient.active_generation(), None);
        assert_eq!(recipient.generation_floor(), 0);
    }
    // Truncated and extended wire bytes, even with valid prefix, are invalid.
    assert_eq!(
        recipient.import(permit, &wire[..43]),
        Err(Error::MalformedEnvelope)
    );
    let mut extended = wire.to_vec();
    extended.push(0);
    assert_eq!(
        recipient.import(permit, &extended),
        Err(Error::MalformedEnvelope)
    );
    let mut current = Instance::new(30, 11, 0).unwrap();
    current.observe(0, 1).unwrap();
    assert!(matches!(
        current.import(permit, &wire),
        Err(Error::Kernel(_))
    ));
    assert_eq!(current.active_generation(), None);
    assert_eq!(current.generation_floor(), 0);
    assert_eq!(current.conditional_prediction(0), Some(1));
    let mut other = Instance::new(31, 11, 0).unwrap();
    assert_eq!(other.import(permit, &wire), Err(Error::Unauthorized));
    let mut wrong_target = Instance::new(30, 12, 0).unwrap();
    assert_eq!(wrong_target.import(permit, &wire), Err(Error::Unauthorized));
    let wrong_profile = Permit::new(30, 10, 11, 1, &[1, 7, 9, 4]).unwrap();
    assert_eq!(donor.export(wrong_profile), Err(Error::ProfileMismatch));
    recipient.import(permit, &wire).unwrap();
    let onward = Permit::new(30, 11, 12, 2, &profile).unwrap();
    assert!(matches!(recipient.export(onward), Err(Error::Kernel(_))));
    assert_eq!(recipient.revoke(wrong_profile), Err(Error::Unauthorized));
    assert_eq!(recipient.active_generation(), Some(1));
}

#[test]
fn misleading_transfer_can_predict_incorrectly_and_is_not_factual_proof() {
    let source = donor();
    let permit = Permit::new(30, 10, 11, 1, &source.local_profile().unwrap()).unwrap();
    let mut e = Instance::new(30, 11, 0).unwrap();
    e.import(permit, &source.export(permit).unwrap()).unwrap();
    e.observe(0, 0).unwrap();
    for bit in 0..7 {
        e.observe(1 << bit, 0).unwrap();
    }
    // The true unseen target has a two-variable AND. The transferred linear
    // family fits all eight available observations but predicts x=3 wrongly.
    assert_eq!(e.conditional_prediction(3), Some(0));
    e.observe(3, 1).unwrap();
    // A contradiction withdraws the conditional prediction. Revocation
    // wipes target reductions instead of treating the old profile as fact.
    assert_eq!(e.conditional_prediction(3), None);
    e.revoke(permit).unwrap();
    assert_eq!(e.conditional_prediction(3), None);
}

#[test]
fn inspection_distinguishes_current_observations_family_and_contradictions() {
    let source = donor();
    assert_eq!(
        source.inspect_prediction(3).origin,
        FamilyOrigin::LocalExperience
    );
    let permit = Permit::new(30, 10, 11, 1, &source.local_profile().unwrap()).unwrap();
    let wire = source.export(permit).unwrap();
    let mut recipient = Instance::new(30, 11, 0).unwrap();
    let cold = PredictionInspection {
        origin: FamilyOrigin::NoAcquiredProfile,
        observations: 0,
        observed_in_current_task: false,
        consistent_rank: Some(0),
        status: PredictionStatus::Underdetermined,
    };
    assert_eq!(recipient.inspect_prediction(3), cold);
    recipient.import(permit, &wire).unwrap();
    for x in [0, 1, 2, 4, 8, 16, 32, 64] {
        recipient.observe(x, 0).unwrap();
    }
    let inferred = PredictionInspection {
        origin: FamilyOrigin::AuthorizedTransfer { generation: 1 },
        observations: 8,
        observed_in_current_task: false,
        consistent_rank: Some(8),
        status: PredictionStatus::Conditional(0),
    };
    assert_eq!(recipient.inspect_prediction(3), inferred);
    assert_eq!(
        recipient.inspect_prediction(1),
        PredictionInspection {
            observed_in_current_task: true,
            ..inferred
        }
    );
    assert_eq!(
        recipient.inspect_prediction(128).status,
        PredictionStatus::InvalidInput
    );
    assert!(!recipient.inspect_prediction(128).observed_in_current_task);
    assert!(recipient.observe(1, 1).is_err());
    assert_eq!(recipient.inspect_prediction(3), inferred);

    // A new actual row is accepted and contradicts the acquired family. The
    // inspection records the row's presence but does not invent its evidence.
    recipient.observe(3, 1).unwrap();
    let contradicted = PredictionInspection {
        observations: 9,
        observed_in_current_task: true,
        consistent_rank: None,
        status: PredictionStatus::ContradictedFamily,
        ..inferred
    };
    assert_eq!(recipient.inspect_prediction(3), contradicted);
    assert_eq!(recipient.conditional_prediction(3), None);
    assert!(!recipient.inspect_prediction(5).observed_in_current_task);
    assert!(recipient.import(permit, &wire).is_err());
    assert_eq!(recipient.inspect_prediction(3), contradicted);
    recipient.reset_current();
    assert_eq!(
        recipient.inspect_prediction(3),
        PredictionInspection {
            origin: inferred.origin,
            ..cold
        }
    );
    recipient.revoke(permit).unwrap();
    assert_eq!(recipient.inspect_prediction(3), cold);
    assert_eq!(recipient.import(permit, &wire), Err(Error::StaleGeneration));
    assert_eq!(recipient.inspect_prediction(3), cold);
}

#[test]
fn inquiry_partitions_the_unobserved_rows_by_independent_affine_model_enumeration() {
    let source = donor();
    let permit = Permit::new(30, 10, 11, 1, &source.local_profile().unwrap()).unwrap();
    let wire = source.export(permit).unwrap();
    let mut recipient = Instance::new(30, 11, 0).unwrap();
    recipient.import(permit, &wire).unwrap();

    // Independently enumerate the 256 possible affine Boolean functions.
    // Filter by observations, without accessing the engine's elimination state.
    let evaluate = |coefficient: u16, input: u8| {
        (((coefficient & 1) as u32 + ((coefficient >> 1) & u16::from(input)).count_ones()) & 1)
            as u8
    };
    let mut feasible: Vec<u16> = (0..256).collect();
    let mut observed = 0u128;
    for (step, next) in [0u8, 1, 2, 3, 4, 8, 16, 32, 64, 7].into_iter().enumerate() {
        let report = recipient.inquiry_options();
        let mut independent = 0u128;
        let mut zero = 0u128;
        let mut one = 0u128;
        for row in 0u8..128 {
            let bit = 1u128 << row;
            if observed & bit != 0 {
                continue;
            }
            let permits_zero = feasible.iter().any(|&c| evaluate(c, row) == 0);
            let permits_one = feasible.iter().any(|&c| evaluate(c, row) == 1);
            match (permits_zero, permits_one) {
                (true, true) => independent |= bit,
                (true, false) => zero |= bit,
                (false, true) => one |= bit,
                _ => panic!("independent fixture lost every valid model"),
            }
        }
        assert_eq!(report.status, InquiryStatus::Ready);
        assert_eq!(
            report.origin,
            FamilyOrigin::AuthorizedTransfer { generation: 1 }
        );
        assert_eq!(report.remaining_observations, 64 - step as u8);
        assert_eq!(report.rank_increasing_rows, independent);
        assert_eq!(report.predicted_zero_rows, zero);
        assert_eq!(report.predicted_one_rows, one);
        assert_eq!(recipient.inquiry_options(), report);
        let output = evaluate(0b1011, next);
        let old_model_count = feasible.len();
        feasible.retain(|&c| evaluate(c, next) == output);
        let bit = 1u128 << next;
        assert_eq!(
            feasible.len(),
            if independent & bit != 0 {
                old_model_count / 2
            } else {
                old_model_count
            }
        );
        recipient.observe(next, output).unwrap();
        observed |= bit;
    }
    let report = recipient.inquiry_options();
    assert_eq!(report.rank_increasing_rows, 0);
    let row = report.predicted_zero_rows.trailing_zeros() as u8;
    assert!(row < 128);
    recipient.observe(row, 1).unwrap();
    let contradicted = recipient.inquiry_options();
    assert_eq!(contradicted.status, InquiryStatus::ContradictedFamily);
    assert_eq!(
        contradicted.rank_increasing_rows
            | contradicted.predicted_zero_rows
            | contradicted.predicted_one_rows,
        0
    );
    recipient.revoke(permit).unwrap();
    assert_eq!(recipient.inquiry_options().rank_increasing_rows, u128::MAX);
}

#[test]
fn inquiry_respects_partial_training_and_exhausted_observation_admission() {
    let mut instance = Instance::new(30, 11, 0).unwrap();
    assert_eq!(instance.inquiry_options().rank_increasing_rows, u128::MAX);
    instance.learn(table(1)).unwrap();
    let pending = instance.inquiry_options();
    assert_eq!(pending.status, InquiryStatus::IncompleteLocalExperience);
    assert_eq!(pending.remaining_observations, 64);
    assert_eq!(
        pending.rank_increasing_rows | pending.predicted_zero_rows | pending.predicted_one_rows,
        0
    );
    let mut cold = Instance::new(30, 11, 0).unwrap();
    for row in 0..64 {
        cold.observe(row, row & 1).unwrap();
    }
    assert_eq!(cold.conditional_prediction(64), None);
    let full = cold.inquiry_options();
    assert_eq!(full.status, InquiryStatus::BudgetExhausted);
    assert_eq!(full.remaining_observations, 0);
    assert_eq!(
        full.rank_increasing_rows | full.predicted_zero_rows | full.predicted_one_rows,
        0
    );
    assert!(cold.observe(64, 0).is_err());
    assert_eq!(cold.inquiry_options(), full);
}

// Independently construct each allowed monomial coefficient directly by
// subset tests. Never reuse the implementation's bit-parallel feature row.
fn feature_row(input: u8, orders: u8) -> u128 {
    (0u8..128).fold(0, |row, term| {
        if (term == 0 || orders & (1u8 << term.count_ones()) != 0) && input & term == term {
            row | (1u128 << term)
        } else {
            row
        }
    })
}

fn check_observation_certificate(
    instance: &Instance,
    orders: u8,
    observed: u128,
    ones: u128,
    input: u8,
) {
    let evidence = instance.inspect_prediction_evidence(input);
    assert_eq!(evidence.inspection, instance.inspect_prediction(input));
    assert_eq!(evidence, instance.inspect_prediction_evidence(input));
    match evidence.inspection.status {
        PredictionStatus::Conditional(value) => {
            let support = evidence.observed_support.expect("conditional proof");
            assert_eq!(support.count_ones() % 2, 1);
            assert_eq!(support & !observed, 0);
            let combined = (0u8..128)
                .filter(|&row| support & (1u128 << row) != 0)
                .fold(0u128, |acc, row| acc ^ feature_row(row, orders));
            assert_eq!(combined, feature_row(input, orders));
            assert_eq!((support & ones).count_ones() % 2, u32::from(value));
        }
        PredictionStatus::ContradictedFamily => {
            let support = evidence.observed_support.expect("contradiction proof");
            assert_ne!(support, 0);
            assert_eq!(support.count_ones() % 2, 0);
            assert_eq!(support & !observed, 0);
            let combined = (0u8..128)
                .filter(|&row| support & (1u128 << row) != 0)
                .fold(0u128, |acc, row| acc ^ feature_row(row, orders));
            assert_eq!(combined, 0);
            assert_eq!((support & ones).count_ones() % 2, 1);
        }
        _ => assert_eq!(evidence.observed_support, None),
    }
}

#[test]
fn evidence_certificates_cover_all_learnable_orders_and_current_observations() {
    for orders in (2u8..=126).step_by(2) {
        let mut instance = Instance::new(30, 11, 0).unwrap();
        for offset in 0..9usize {
            let terms: Vec<_> = (1u8..=6)
                .filter(|order| orders & (1 << order) != 0)
                .map(|order| {
                    let positions: Vec<_> = (1u8..127)
                        .filter(|term| term.count_ones() == u32::from(order))
                        .collect();
                    positions[offset % positions.len()]
                })
                .collect();
            let lesson = (0u8..128).fold(0u128, |bits, input| {
                let output = terms.iter().filter(|&&term| input & term == term).count() % 2;
                bits | ((output as u128) << input)
            });
            assert_eq!(instance.learn(lesson), Ok(orders));
        }
        assert_eq!(instance.local_profile().unwrap(), [1, 7, 9, orders]);
        let coefficients = feature_row(127, orders) & 0x9367_2233_4488_aa99_5511_66cc_f0f0_aabb;
        let mut observed = 0u128;
        let mut ones = 0u128;
        for step in 0..64u8 {
            let input = step.wrapping_mul(67) % 128;
            let output = ((feature_row(input, orders) & coefficients).count_ones() % 2) as u8;
            instance.observe(input, output).unwrap();
            observed |= 1u128 << input;
            ones |= u128::from(output) << input;
            if [0, 7, 31, 63].contains(&step) {
                for query in 0u8..=128 {
                    check_observation_certificate(&instance, orders, observed, ones, query);
                }
            }
        }
        assert!(instance.observe(127, 1).is_err());
        instance.reset_current();
        for query in 0u8..128 {
            check_observation_certificate(&instance, orders, 0, 0, query);
        }
    }
}

#[test]
fn evidence_certificates_follow_contradiction_and_authorization_lifecycle() {
    let source = donor();
    let permit = Permit::new(30, 10, 11, 1, &source.local_profile().unwrap()).unwrap();
    let wire = source.export(permit).unwrap();
    let mut instance = Instance::new(30, 11, 0).unwrap();
    instance.import(permit, &wire).unwrap();
    let mut observed = 0u128;
    let mut ones = 0u128;
    for (input, output) in [
        (0, 0),
        (1, 1),
        (2, 0),
        (4, 0),
        (8, 0),
        (16, 0),
        (32, 0),
        (64, 0),
    ] {
        instance.observe(input, output).unwrap();
        observed |= 1u128 << input;
        ones |= u128::from(output) << input;
    }
    assert_eq!(
        instance.inspect_prediction_evidence(3).observed_support,
        Some(0b111)
    );
    assert!(instance.observe(1, 0).is_err());
    assert!(instance.observe(128, 1).is_err());
    instance.observe(3, 0).unwrap();
    observed |= 1u128 << 3;
    instance.observe(127, 1).unwrap();
    observed |= 1u128 << 127;
    ones |= 1u128 << 127;
    for query in 0u8..=128 {
        check_observation_certificate(&instance, 2, observed, ones, query);
    }
    let before = instance.inspect_prediction_evidence(3);
    let wrong = Permit::new(30, 10, 11, 2, &source.local_profile().unwrap()).unwrap();
    assert_eq!(instance.revoke(wrong), Err(Error::Unauthorized));
    assert_eq!(instance.inspect_prediction_evidence(3), before);
    instance.reset_current();
    instance.observe(1, 0).unwrap();
    check_observation_certificate(&instance, 2, 1 << 1, 0, 1);
    instance.revoke(permit).unwrap();
    check_observation_certificate(&instance, 0xfe, 0, 0, 1);
    instance.observe(1, 0).unwrap();
    check_observation_certificate(&instance, 0xfe, 1 << 1, 0, 1);
    let mut pending = Instance::new(30, 11, 0).unwrap();
    pending.learn(table(1)).unwrap();
    assert!(pending.observe(0, 1).is_err());
    check_observation_certificate(&pending, 0xfe, 0, 0, 0);
}

fn quadratic_donor() -> Instance {
    let mut instance = Instance::new(30, 12, 0).unwrap();
    for term in [3u8, 5, 6, 9, 10, 12, 17, 18, 20] {
        let lesson = (0u8..128).fold(0u128, |bits, x| bits | (u128::from(x & term == term) << x));
        instance.learn(lesson).unwrap();
    }
    assert_eq!(instance.local_profile(), Ok([1, 7, 9, 4]));
    instance
}

// Independent high-pivot GF(2) feasibility on explicitly enumerated
// monomials, separate from the native low-pivot transfer inference.
fn fit_exists(orders: u8, observations: &[(u8, u8)], additional: Option<(u8, u8)>) -> bool {
    let mut basis = [(0u128, 0u8); 128];
    for &(input, output) in observations.iter().chain(additional.iter()) {
        let mut row = feature_row(input, orders);
        let mut value = output;
        while row != 0 {
            let position = 127 - row.leading_zeros() as usize;
            if basis[position].0 == 0 {
                basis[position] = (row, value);
                break;
            }
            row ^= basis[position].0;
            value ^= basis[position].1;
        }
        if row == 0 && value != 0 {
            return false;
        }
    }
    true
}

#[test]
fn portfolio_inquiry_matches_independent_exact_feasibility_and_updates() {
    let mut linear = donor();
    let mut quadratic = quadratic_donor();
    let mut observations = Vec::new();
    for (input, output) in [(0, 0), (2, 0), (3, 1), (1, 0), (4, 1)] {
        linear.observe(input, output).unwrap();
        quadratic.observe(input, output).unwrap();
        observations.push((input, output));
        let report = portfolio_inquiry(&[&linear, &quadratic]).unwrap();
        let viable = [2u8, 4]
            .into_iter()
            .filter(|&orders| fit_exists(orders, &observations, None))
            .collect::<Vec<_>>();
        assert_eq!(usize::from(report.viable_families), viable.len());
        assert_eq!(report.remaining_observations, 64 - observations.len() as u8);
        assert_eq!(report, portfolio_inquiry(&[&quadratic, &linear]).unwrap());
        let mut masks = [0u128; 7];
        if !viable.is_empty() {
            assert_eq!(report.status, PortfolioInquiryStatus::Ready);
            for row in 0u8..128 {
                if observations.iter().any(|&(seen, _)| row == seen) {
                    continue;
                }
                let choices = viable
                    .iter()
                    .map(|&orders| {
                        (
                            fit_exists(orders, &observations, Some((row, 0))),
                            fit_exists(orders, &observations, Some((row, 1))),
                        )
                    })
                    .collect::<Vec<_>>();
                let conditions = [
                    choices.iter().any(|&(zero, one)| zero && one),
                    choices.iter().all(|&(zero, one)| zero && one),
                    choices.iter().any(|&(zero, _)| !zero),
                    choices.iter().any(|&(_, one)| !one),
                    choices.iter().all(|&(zero, _)| !zero),
                    choices.iter().all(|&(_, one)| !one),
                    choices.iter().any(|&(zero, _)| !zero) && choices.iter().any(|&(_, one)| !one),
                ];
                for (mask, condition) in masks.iter_mut().zip(conditions) {
                    if condition {
                        *mask |= 1u128 << row;
                    }
                }
            }
        } else {
            assert_eq!(report.status, PortfolioInquiryStatus::NoViableFamilies);
        }
        assert_eq!(
            masks,
            [
                report.rank_increasing_for_any,
                report.rank_increasing_for_all,
                report.falsifies_any_if_zero,
                report.falsifies_any_if_one,
                report.falsifies_all_if_zero,
                report.falsifies_all_if_one,
                report.distinguishes_either_answer
            ]
        );
        if input == 3 {
            // The two surviving hypotheses fix opposite values on x=1.
            assert_eq!(report.distinguishes_either_answer & (1 << 1), 1 << 1);
            assert_eq!(report.falsifies_all_if_zero & (1 << 1), 0);
            assert_eq!(report.falsifies_all_if_one & (1 << 1), 0);
        }
    }
}

#[test]
fn portfolio_inquiry_rejects_incompatible_current_instances_and_expired_admission() {
    let mut a = Instance::new(30, 1, 0).unwrap();
    let mut b = Instance::new(30, 2, 0).unwrap();
    let wrong = Instance::new(31, 3, 0).unwrap();
    let duplicate = Instance::new(30, 1, 0).unwrap();
    assert_eq!(
        portfolio_inquiry(&[]),
        Err(PortfolioInquiryError::InvalidSize)
    );
    assert_eq!(
        portfolio_inquiry(&[&a; 9]),
        Err(PortfolioInquiryError::InvalidSize)
    );
    assert_eq!(
        portfolio_inquiry(&[&a, &wrong]),
        Err(PortfolioInquiryError::DifferentScope)
    );
    assert_eq!(
        portfolio_inquiry(&[&a, &duplicate]),
        Err(PortfolioInquiryError::DuplicateIdentity)
    );
    a.observe(7, 1).unwrap();
    assert_eq!(
        portfolio_inquiry(&[&a, &b]),
        Err(PortfolioInquiryError::DifferentCurrentEvidence)
    );
    b.observe(7, 0).unwrap();
    assert_eq!(
        portfolio_inquiry(&[&a, &b]),
        Err(PortfolioInquiryError::DifferentCurrentEvidence)
    );
    a.reset_current();
    b.reset_current();
    let mut unfinished = Instance::new(30, 4, 0).unwrap();
    unfinished.learn(table(1)).unwrap();
    let incomplete = portfolio_inquiry(&[&a, &unfinished]).unwrap();
    assert_eq!(
        incomplete.status,
        PortfolioInquiryStatus::IncompleteLocalExperience
    );
    assert_eq!(incomplete.viable_families, 1);
    assert_eq!(incomplete.rank_increasing_for_any, 0);
    for row in 0u8..64 {
        a.observe(row, row & 1).unwrap();
        b.observe(row, row & 1).unwrap();
    }
    let exhausted = portfolio_inquiry(&[&a, &b]).unwrap();
    assert_eq!(exhausted.status, PortfolioInquiryStatus::BudgetExhausted);
    assert_eq!(exhausted.remaining_observations, 0);
    assert_eq!(exhausted.viable_families, 2);
    assert_eq!(
        exhausted.rank_increasing_for_any
            | exhausted.falsifies_any_if_one
            | exhausted.falsifies_any_if_zero,
        0
    );
}

#[test]
fn one_observation_effect_matches_exact_high_pivot_branches_and_real_updates() {
    let mut linear = donor();
    let mut quadratic = quadratic_donor();
    let mut cold = Instance::new(30, 13, 0).unwrap();
    let mut observations = Vec::new();
    for (input, output) in [(0, 0), (2, 0), (3, 1), (1, 0), (4, 1)] {
        for instance in [&mut linear, &mut quadratic, &mut cold] {
            instance.observe(input, output).unwrap();
        }
        observations.push((input, output));
        let instances = [&linear, &quadratic, &cold];
        for row in 0u8..128 {
            if observations.iter().any(|&(seen, _)| row == seen) {
                assert_eq!(
                    portfolio_observation_effect(&instances, row),
                    Err(PortfolioObservationError::AlreadyObserved)
                );
                continue;
            }
            let expected = [2u8, 4, 0xfe]
                .into_iter()
                .enumerate()
                .map(|(index, orders)| {
                    let bit = 1u8 << index;
                    let zero = fit_exists(orders, &observations, Some((row, 0)));
                    let one = fit_exists(orders, &observations, Some((row, 1)));
                    (bit, zero, one)
                })
                .collect::<Vec<_>>();
            let mut masks = [0u8; 3];
            for (bit, zero, one) in expected {
                match (zero, one) {
                    (true, true) => masks[0] |= bit,
                    (true, false) => masks[1] |= bit,
                    (false, true) => masks[2] |= bit,
                    (false, false) => {}
                }
            }
            let result = portfolio_observation_effect(&instances, row).unwrap();
            assert_eq!(result.status, PortfolioInquiryStatus::Ready);
            assert_eq!(result.input, row);
            assert_eq!(result.remaining_observations, 64 - observations.len() as u8);
            assert_eq!(
                [result.rank_increasing, result.fixed_zero, result.fixed_one],
                masks
            );
            assert_eq!(result.viable_positions, masks[0] | masks[1] | masks[2]);
            assert_eq!(result.survives_if_zero(), masks[0] | masks[1]);
            assert_eq!(result.survives_if_one(), masks[0] | masks[2]);
            let reversed =
                portfolio_observation_effect(&[&cold, &quadratic, &linear], row).unwrap();
            let reverse = |mask: u8| mask.reverse_bits() >> 5;
            assert_eq!(reversed.rank_increasing, reverse(result.rank_increasing));
            assert_eq!(reversed.fixed_zero, reverse(result.fixed_zero));
            assert_eq!(reversed.fixed_one, reverse(result.fixed_one));
        }
    }
    // Recreate the discriminating prefix and actually obtain each alternative.
    // The cold full family has one additional independent equation either way.
    for answer in 0..=1 {
        let mut instances = [
            donor(),
            quadratic_donor(),
            Instance::new(30, 13, 0).unwrap(),
        ];
        for instance in &mut instances {
            for (input, output) in [(0, 0), (2, 0), (3, 1)] {
                instance.observe(input, output).unwrap();
            }
        }
        let references = [&instances[0], &instances[1], &instances[2]];
        let before = portfolio_observation_effect(&references, 1).unwrap();
        assert_eq!(
            (before.rank_increasing, before.fixed_zero, before.fixed_one),
            (4, 2, 1)
        );
        let ranks =
            references.map(|instance| instance.inspect_prediction(1).consistent_rank.unwrap());
        let expected_survivors = if answer == 0 {
            before.survives_if_zero()
        } else {
            before.survives_if_one()
        };
        for (index, instance) in instances.iter_mut().enumerate() {
            instance.observe(1, answer).unwrap();
            let position = 1u8 << index;
            let rank = instance.inspect_prediction(2).consistent_rank;
            assert_eq!(
                rank,
                if expected_survivors & position == 0 {
                    None
                } else {
                    Some(ranks[index] + u8::from(before.rank_increasing & position != 0))
                }
            );
        }
    }
}

#[test]
fn one_observation_effect_rejects_incompatible_or_unavailable_evidence() {
    use PortfolioObservationError::{AlreadyObserved, InvalidInput, Portfolio};
    let mut a = Instance::new(30, 1, 0).unwrap();
    let mut b = Instance::new(30, 2, 0).unwrap();
    let different = Instance::new(31, 3, 0).unwrap();
    assert_eq!(
        portfolio_observation_effect(&[], 1),
        Err(Portfolio(PortfolioInquiryError::InvalidSize))
    );
    assert_eq!(
        portfolio_observation_effect(&[&a; 9], 1),
        Err(Portfolio(PortfolioInquiryError::InvalidSize))
    );
    assert_eq!(
        portfolio_observation_effect(&[&a, &a], 1),
        Err(Portfolio(PortfolioInquiryError::DuplicateIdentity))
    );
    assert_eq!(
        portfolio_observation_effect(&[&a, &different], 1),
        Err(Portfolio(PortfolioInquiryError::DifferentScope))
    );
    assert_eq!(
        portfolio_observation_effect(&[&a, &b], 128),
        Err(InvalidInput)
    );
    a.observe(127, 1).unwrap();
    assert_eq!(
        portfolio_observation_effect(&[&a, &b], 1),
        Err(Portfolio(PortfolioInquiryError::DifferentCurrentEvidence))
    );
    b.observe(127, 0).unwrap();
    assert_eq!(
        portfolio_observation_effect(&[&a, &b], 1),
        Err(Portfolio(PortfolioInquiryError::DifferentCurrentEvidence))
    );
    a.reset_current();
    b.reset_current();
    let mut unfinished = Instance::new(30, 4, 0).unwrap();
    unfinished.learn(table(1)).unwrap();
    let unavailable = portfolio_observation_effect(&[&a, &unfinished], 1).unwrap();
    assert_eq!(
        unavailable.status,
        PortfolioInquiryStatus::IncompleteLocalExperience
    );
    assert_eq!(unavailable.viable_positions, 1);
    assert_eq!(
        (
            unavailable.survives_if_zero(),
            unavailable.survives_if_one()
        ),
        (0, 0)
    );
    for row in 0..64 {
        a.observe(row, row & 1).unwrap();
        b.observe(row, row & 1).unwrap();
    }
    assert_eq!(
        portfolio_observation_effect(&[&a, &b], 0),
        Err(AlreadyObserved)
    );
    let unavailable = portfolio_observation_effect(&[&a, &b], 127).unwrap();
    assert_eq!(unavailable.status, PortfolioInquiryStatus::BudgetExhausted);
    assert_eq!(unavailable.remaining_observations, 0);
    assert_eq!(unavailable.viable_positions, 3);
    assert_eq!(
        (
            unavailable.survives_if_zero(),
            unavailable.survives_if_one()
        ),
        (0, 0)
    );
    let mut linear = donor();
    let mut quadratic = quadratic_donor();
    for row in 0..8 {
        let output = u8::from(row == 7);
        linear.observe(row, output).unwrap();
        quadratic.observe(row, output).unwrap();
    }
    let unavailable = portfolio_observation_effect(&[&linear, &quadratic], 8).unwrap();
    assert_eq!(unavailable.status, PortfolioInquiryStatus::NoViableFamilies);
    assert_eq!(unavailable.viable_positions, 0);
    assert_eq!(
        (
            unavailable.survives_if_zero(),
            unavailable.survives_if_one()
        ),
        (0, 0)
    );
    // Maximum admission uses all eight distinct identity bits, including bit seven.
    // The same mathematical profile does not imply independent evidence or weights.
    let instances = (0..8)
        .map(|index| Instance::new(30, index + 100, 0).unwrap())
        .collect::<Vec<_>>();
    let refs = instances.iter().collect::<Vec<_>>();
    let effect = portfolio_observation_effect(&refs, 127).unwrap();
    assert_eq!(effect.viable_positions, 255);
    assert_eq!(effect.rank_increasing, 255);
    assert_eq!((effect.fixed_zero, effect.fixed_one), (0, 0));
}
