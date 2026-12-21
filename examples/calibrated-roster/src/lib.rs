//! Independently authored arithmetic and portability fixture for conditional inquiry.
use soul_runtime::polynomial::{
    find_projective_donor_codebook, infer_projective_calibrations, projective_roster_reflection,
    ProjectiveAffineCalibration, ProjectiveCalibrationStatus, ProjectiveConditionalMatch,
    ProjectiveDonorCodebook, ProjectiveError, ProjectiveLaw, ProjectiveLearner,
    ProjectiveReflectionStatus, ProjectiveRosterError,
};
use std::sync::OnceLock;

type Pair = (i128, i128);
type Matrix = [i128; 4];
// The oracle's representation is h + k/(x-p). The core sees finite pairs only.
const DONORS: [(i128, i128, i128); 4] = [(3, 5, -2), (-1, 3, 2), (5, -2, 1), (7, 1, -1)];
const SOURCE: [i128; 4] = [-4, 0, 3, 5];
const TARGET: [i128; 4] = [-7, 0, 5, 9];
const HELD: [i128; 7] = [-11, -6, -1, 2, 6, 10, 12];
const SURFACES: [(Pair, Pair, usize, [usize; 4]); 2] = [
    ((-3, 2), (4, 1), 2, [1, 3, 0, 2]),
    ((5, 3), (-7, 2), 0, [3, 2, 1, 0]),
];

fn gcd(mut x: i128, mut y: i128) -> i128 {
    while y != 0 { (x, y) = (y, x % y); }
    x.abs()
}
fn reduced(n: i128, d: i128) -> Pair {
    assert_ne!(d, 0);
    let common = gcd(n, d) * d.signum();
    (n / common, d / common)
}
fn plus((n, d): Pair, (a, b): Pair) -> Pair { reduced(n*b+a*d, d*b) }
fn times((n, d): Pair, (a, b): Pair) -> Pair { reduced(n*a, d*b) }
fn neg((n,d): Pair) -> Pair { (-n,d) }
fn affine(m: Pair, b: Pair, x: Pair) -> Pair { plus(times(m, x), b) }
fn inverse(m: Pair, b: Pair, x: Pair) -> Pair { times(plus(x, neg(b)), (m.1,m.0)) }
fn donor((h,k,p): (i128,i128,i128), (x,d): Pair) -> Pair {
    reduced(h*(x-p*d)+k*d, x-p*d)
}
fn expected(arms: (i128,i128,i128), m: Pair, b: Pair, x: Pair) -> Pair {
    affine(m,b,donor(arms,inverse(m,b,x)))
}
fn matrix_at([a,b,c,d]: Matrix,(n,m):Pair) -> Pair { reduced(a*n+b*m,c*n+d*m) }
fn acquired(pairs: [(Pair, Pair); 4]) -> ProjectiveLaw {
    let mut learner = ProjectiveLearner::default();
    for (index,(x,y)) in pairs.into_iter().enumerate() {
        learner.push(x,y).unwrap();
        if index < 3 { assert_eq!(learner.infer(),Err(ProjectiveError::Insufficient)); }
    }
    learner.infer().unwrap()
}
fn words(out: &mut Vec<u32>, value: i128) {
    for bytes in value.to_le_bytes().chunks_exact(4) {
        out.push(u32::from_le_bytes(bytes.try_into().unwrap()));
    }
}
fn pair(out: &mut Vec<u32>, (n,d): Pair) { words(out,n); words(out,d); }
fn matrix(out: &mut Vec<u32>, value: Matrix) { for x in value { words(out,x); } }

pub fn qualify() -> Vec<u32> {
    let roster = DONORS.map(|law| acquired(SOURCE.map(|x| ((x,1),donor(law,(x,1))))));
    let grid = [(-2,1),(-4,2),(1,0),(6,1)];
    let saved = find_projective_donor_codebook(&roster, &grid).unwrap();
    assert_eq!(saved.probe(), (6,1));
    assert_eq!(saved.predicted_values(), &DONORS.map(|law| donor(law,(6,1))));
    let mut out=vec![roster.len() as u32];
    pair(&mut out,saved.probe());
    for law in roster { matrix(&mut out, law.coefficients()); }
    for (m,b,anchor,labels) in SURFACES {
        let observed = TARGET.map(|q| ((q,1),expected(DONORS[anchor],m,b,(q,1))));
        let reference=acquired(observed);
        let result=infer_projective_calibrations(&roster,&reference).unwrap();
        assert_eq!(result.status,ProjectiveCalibrationStatus::Unique);
        assert_eq!((result.matched_positions,result.unresolved_positions),(1<<anchor,0));
        assert_eq!(result.assignments().len(),1);
        let assignment=result.assignments()[0];
        assert_eq!(assignment.source_position as usize, anchor);
        let transform=assignment.transform;
        for x in [-5,0,7] {
            assert_eq!(transform.evaluate_rational(x,1),Ok(affine(m,b,(x,1))));
        }
        let target=saved.transport(transform).unwrap();
        let query=affine(m,b,(6,1));
        assert_eq!(target.probe(), query);
        assert_eq!(target.predicted_values(), &DONORS.map(|law| expected(law,m,b,query)));
        matrix(&mut out, transform.coefficients());
        matrix(&mut out, reference.coefficients());
        pair(&mut out, query);
        for &label in &labels {
            let actual=expected(DONORS[label],m,b,query);
            assert_eq!(target.classify_observation((query.0*2,query.1*2),(actual.0*3,actual.1*3)),
                Ok(ProjectiveConditionalMatch::Candidate{source_position:label as u8}));
            let proposal=target.checked_proposal(query,actual).unwrap().unwrap();
            assert_eq!(proposal.source_position as usize,label);
            matrix(&mut out,proposal.coefficients);
            pair(&mut out,actual);
            for x in HELD {
                let input=(x,1);
                let actual=expected(DONORS[label],m,b,input);
                assert_eq!(matrix_at(proposal.coefficients,input),actual);
                pair(&mut out,actual);
            }
        }
        assert_eq!(target.checked_proposal(query,(999,1)),Ok(None));
        assert_eq!(target.classify_observation((query.0+query.1,query.1),(0,1)),Err(ProjectiveRosterError::WrongCoordinate));
        // An independently authored affine mimic passes the one matching contact.
        // Its actual response at the next contact differs, so support may not persist.
        let answer=expected(DONORS[labels[0]],m,b,query);
        let next=plus(query,(1,1));
        let mimic=plus(answer,(1,1));
        assert!(target.checked_proposal(query,answer).unwrap().is_some());
        assert_ne!(mimic,expected(DONORS[labels[0]],m,b,next));
        pair(&mut out,mimic);
    }
    assert_eq!(projective_roster_reflection(&roster),Ok(ProjectiveReflectionStatus::Trivial));
    let learn_reciprocal=|a|acquired([1,2,3,4].map(|x|((x,1),reduced(a,x))));
    let r=learn_reciprocal(1);
    let negative=learn_reciprocal(-1);
    let eight=learn_reciprocal(8);
    let four=learn_reciprocal(4);
    let square=infer_projective_calibrations(&[r,eight,negative],&four).unwrap();
    assert_eq!((square.status,square.matched_positions,square.unresolved_positions),(ProjectiveCalibrationStatus::Ambiguous,1,0));
    let mut scales:Vec<Pair>=square.assignments().iter().map(|a|a.transform.evaluate_rational(1,1).unwrap()).collect();
    scales.sort_unstable();assert_eq!(scales,vec![(-2,1),(2,1)]);
    let reflected=projective_roster_reflection(&[r,negative]).unwrap();
    let ProjectiveReflectionStatus::Reflection(reflection)=reflected else { panic!("lost reflection") };
    assert_eq!(reflection.evaluate_rational(7,2),Ok((-7,2)));
    let affine_reference=acquired([1,2,3,4].map(|x|((x,1),(2*x,1))));
    assert_eq!(infer_projective_calibrations(&roster,&affine_reference).unwrap().status,ProjectiveCalibrationStatus::UnsupportedReference);
    assert_eq!(infer_projective_calibrations(&[eight],&r).unwrap().status,ProjectiveCalibrationStatus::NoMatch);
    assert_eq!(find_projective_donor_codebook(&[],&grid),Err(ProjectiveRosterError::InvalidRosterSize));
    assert_eq!(find_projective_donor_codebook(&roster,&[(0,0);66]),Err(ProjectiveRosterError::InvalidGridSize));
    assert_eq!(ProjectiveDonorCodebook::at(&[r,r],(6,1)),Err(ProjectiveRosterError::DuplicateLaw));
    assert_eq!(find_projective_donor_codebook(&roster,&[(-2,1),(-4,2),(1,0)]),Err(ProjectiveRosterError::NoVerifiedSeparator));
    let m=ProjectiveAffineCalibration::from_rational_parts((2,1),(0,1)).unwrap();
    assert_eq!(ProjectiveAffineCalibration::from_rational_parts((0,1),(2,1)),Err(ProjectiveRosterError::InvalidCalibration));
    let pair_roster=[r,negative];
    let d=i128::MAX/2;
    let wide=ProjectiveDonorCodebook::at(&pair_roster,(1,d)).unwrap().transport(m).unwrap();
    assert_eq!(wide.probe(),(2,d));
    assert_eq!(wide.predicted_values(), &[(2*d,1),(-2*d,1)]);
    assert_eq!(wide.classify_observation((2,d),(2*d,1)),Ok(ProjectiveConditionalMatch::Candidate {source_position:0}));
    assert_eq!(wide.checked_proposal((2,d),(2*d,1)),Err(ProjectiveRosterError::Mathematical(ProjectiveError::Overflow)));
    let too_wide=ProjectiveDonorCodebook::at(&pair_roster,(d+1,1)).unwrap();
    assert_eq!(too_wide.transport(m),Err(ProjectiveRosterError::Mathematical(ProjectiveError::Overflow)));
    pair(&mut out,wide.probe());
    pair(&mut out,wide.predicted_values()[0]);
    matrix(&mut out,reflection.coefficients());
    out.extend([2,0,24,8,56]);
    out
}

static WORDS:OnceLock<Vec<u32>>=OnceLock::new();
#[no_mangle]
pub extern "C" fn fixture_word_count()->u32 { WORDS.get_or_init(qualify).len() as u32 }
#[no_mangle]
pub extern "C" fn fixture_word(index:u32)->u32 { WORDS.get_or_init(qualify).get(index as usize).copied().unwrap_or(u32::MAX) }
