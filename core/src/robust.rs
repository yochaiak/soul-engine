//! Exact laws with certified exceptions.
//!
//! The family is supplied: a polynomial of degree at most two in one input,
//! or an affine relation in at most three inputs. Coefficients are acquired
//! from integer rows of which at most a supplied number may disagree. Every
//! reported law is checked on every row, so its exceptions are named exactly
//! rather than estimated.
//!
//! A unique answer needs a proof. Either enough disjoint blocks of rows were
//! examined that every law with as few exceptions must have appeared, or an
//! algebraic bound shows that no other law can agree with as many rows.
//! Otherwise the outcome is two tied laws, a withheld candidate, a proven
//! absence, an unsupported law or an incomplete search. There is no floating
//! point, tolerance, randomness or allocation. Statements, proofs, measured
//! results and limits are in docs/EXCEPTIONS.md.
//!
//! An exception is a row that disagrees with the law. Whether that row is
//! wrong is a question about its source, which this module does not observe.

pub const MAX_INPUTS: usize = 3;
pub const MAX_FEATURES: usize = MAX_INPUTS + 1;
/// Largest exception set whose best common law is enumerated.
pub const MAX_ENUMERATED_EXCEPTIONS: usize = 64;
/// Partial laws that are extended further at each step.
const MAX_FLATS: usize = 4;
/// Groups and rows sampled to find many rows that depend on few.
const FLAT_SAMPLES: usize = 16;
const FLAT_WITNESSES: usize = 64;
/// Minors of the first lines of a matrix, indexed by their columns as bits.
type Minors = [i128; 1 << MAX_FEATURES];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    /// A family, budget, coefficient or row index is outside its bounds.
    Invalid,
    /// Fewer rows than a determining group and one further witness.
    Insufficient,
    /// No determining group of rows was found. The inputs are dependent, or
    /// all their determinants vanish modulo 2^128.
    Unidentifiable,
    /// An exact value exceeds i128. This is not a disagreement.
    Overflow,
}

/// The same integer formulas are evaluated in two rings. `Integers` refuses
/// when i128 is exceeded. `Residues` works modulo 2^128 and never refuses.
/// Reduction is a ring homomorphism, so unequal residues prove unequal
/// integers at any magnitude. Equal residues alone prove nothing.
pub(crate) trait Ring {
    fn add(a: i128, b: i128) -> Result<i128, Refusal>;
    fn sub(a: i128, b: i128) -> Result<i128, Refusal>;
    fn mul(a: i128, b: i128) -> Result<i128, Refusal>;
    /// Divide an equation by its common factor where division exists. Rows
    /// (x, x^2, y) of a small law then stay near the size of x.
    fn primitive(_equation: &mut [i128]) {}
}
pub(crate) enum Integers {}
enum Residues {}

impl Ring for Integers {
    fn add(a: i128, b: i128) -> Result<i128, Refusal> {
        a.checked_add(b).ok_or(Refusal::Overflow)
    }
    fn sub(a: i128, b: i128) -> Result<i128, Refusal> {
        a.checked_sub(b).ok_or(Refusal::Overflow)
    }
    fn mul(a: i128, b: i128) -> Result<i128, Refusal> {
        a.checked_mul(b).ok_or(Refusal::Overflow)
    }
    fn primitive(equation: &mut [i128]) {
        let common = equation.iter().fold(0, |g, v| gcd(g, v.unsigned_abs()));
        if let Ok(divisor @ 2..) = i128::try_from(common) {
            for value in equation {
                *value /= divisor;
            }
        }
    }
}
impl Ring for Residues {
    fn add(a: i128, b: i128) -> Result<i128, Refusal> {
        Ok(a.wrapping_add(b))
    }
    fn sub(a: i128, b: i128) -> Result<i128, Refusal> {
        Ok(a.wrapping_sub(b))
    }
    fn mul(a: i128, b: i128) -> Result<i128, Refusal> {
        Ok(a.wrapping_mul(b))
    }
}

/// Only the first `inputs` values used by the family are read.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Row {
    pub inputs: [i128; MAX_INPUTS],
    pub output: i128,
}

impl Row {
    pub const fn single(input: i128, output: i128) -> Self {
        Self {
            inputs: [input, 0, 0],
            output,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Family {
    /// y = c0 + c1*x + ... + cd*x^d with d <= 2.
    Polynomial { degree: u8 },
    /// y = c0 + c1*x1 + ... + ck*xk with 1 <= k <= 3.
    Affine { inputs: u8 },
}

impl Family {
    /// Number of coefficients and size of a determining group, called p.
    pub const fn features(self) -> usize {
        match self {
            Self::Polynomial { degree } => degree as usize + 1,
            Self::Affine { inputs } => inputs as usize + 1,
        }
    }
    const fn inputs(self) -> usize {
        match self {
            Self::Polynomial { .. } => 1,
            Self::Affine { inputs } => inputs as usize,
        }
    }
    const fn valid(self) -> bool {
        match self {
            Self::Polynomial { degree } => degree <= 2,
            Self::Affine { inputs } => inputs >= 1 && inputs as usize <= MAX_INPUTS,
        }
    }

    /// All minors of the rows after `first`, in its frame. Bits below p-1
    /// select nonconstant features and bit p-1 selects the target.
    fn minors<R: Ring>(
        self,
        rows: &[Row],
        first: usize,
        others: impl Iterator<Item = usize>,
    ) -> Result<Minors, Refusal> {
        let frame = Frame::new(self, &rows[first]);
        let mut minors = [0; 1 << MAX_FEATURES];
        minors[0] = 1;
        for (above, i) in others.enumerate() {
            let line = frame.line::<R>(&rows[i])?;
            expand::<R>(&mut minors, &line[..self.features()], above)?;
        }
        Ok(minors)
    }

    /// Whether every choice of at most p rows from the block and row i stays
    /// independent. The block already has this property and at most p rows.
    fn general(self, rows: &[Row], block: &[usize], i: usize) -> bool {
        if block.len() < self.features() {
            return Span::of(self, rows, block).independent(i);
        }
        (0..block.len()).all(|omitted| {
            let group = without(block, omitted);
            Span::of(self, rows, &group[..block.len() - 1]).independent(i)
        })
    }

    /// The law through a determining group, unreduced and in the frame of the
    /// group's first row, where its constant is zero. `None` means that the
    /// determinant is zero in the chosen ring.
    fn through<R: Ring>(self, rows: &[Row], group: &[usize]) -> Result<Option<Law>, Refusal> {
        let minors = self.minors::<R>(rows, group[0], group[1..].iter().copied())?;
        let size = group.len() - 1;
        let all = (1 << size) - 1;
        let denominator = minors[all];
        if denominator == 0 {
            return Ok(None);
        }
        // Cramer's rule. The target replaces column j and is then moved last,
        // which changes the sign once per column passed.
        let mut numerators = [0; MAX_FEATURES];
        for j in 0..size {
            let minor = minors[(all | 1 << size) & !(1 << j)];
            numerators[j + 1] = if (size - j) % 2 == 1 {
                minor
            } else {
                R::sub(0, minor)?
            };
        }
        Ok(Some(Law {
            frame: Frame::new(self, &rows[group[0]]),
            numerators,
            denominator,
        }))
    }

    /// The law through a group whose determinants exceed i128. Write D as
    /// 2^t * u with u odd. Modulo 2^(128-t), a residue N * u^-1 is 2^t * N/D,
    /// and Euclid's algorithm recovers that fraction if it is small. The law
    /// is accepted only if exact integers confirm every row of the group. The
    /// nonzero residue of D then makes it the only law through the group.
    fn lifted(self, rows: &[Row], group: &[usize]) -> Result<Law, Refusal> {
        type Z = Integers;
        let mut law = self
            .through::<Residues>(rows, group)?
            .ok_or(Refusal::Unidentifiable)?;
        let twos = law.denominator.trailing_zeros();
        let inverse = inverse(law.denominator as u128 >> twos);
        // Unused numerators are zero, which gives the fraction 0/1.
        let fraction = |n| small_fraction((n as u128).wrapping_mul(inverse), twos);
        let fractions = law.numerators.map(fraction);
        let mut common = 1;
        for (_, b) in fractions {
            common = Z::mul(common, b / gcd(common as u128, b as u128) as i128)?;
        }
        for (numerator, (a, b)) in law.numerators.iter_mut().zip(fractions) {
            *numerator = Z::mul(a, common / b)?;
        }
        law.denominator = Z::mul(common, 1 << twos)?;
        let law = law.reduced()?;
        if group.iter().all(|&i| law.matches(&rows[i]) == Ok(true)) {
            Ok(law)
        } else {
            Err(Refusal::Overflow)
        }
    }

    /// Upper bound on the members that two distinct laws can both satisfy.
    /// Two distinct polynomials of degree d share at most d inputs, so one
    /// input gives the sum of the d largest input multiplicities. Otherwise
    /// each disjoint determining group separates the laws at least once.
    fn shared(
        self,
        rows: &[Row],
        member: impl Fn(usize) -> bool,
        size: usize,
        scratch: &mut [u32],
    ) -> usize {
        let members = || spread(rows.len()).filter(|&i| member(i));
        let roots = self.features() - 1;
        if roots == 0 {
            return 0;
        }
        if self.inputs() == 1 {
            if strictly_monotone(rows) {
                return roots.min(size);
            }
            if let Some(indices) = scratch.get_mut(..size) {
                for (slot, i) in indices.iter_mut().zip(members()) {
                    *slot = i as u32;
                }
                return largest_multiplicities(rows, indices, roots);
            }
        }
        size - Span::of(self, rows, &[]).packed(self.features(), members())
    }

    /// Upper bound on the rows of a small set that any single law satisfies.
    /// A law determined inside the set is enumerated. Any other law satisfies
    /// only rows whose features are dependent. Equal residues may overcount.
    fn within(self, rows: &[Row], exceptional: &[u32]) -> usize {
        let p = self.features();
        let total = exceptional.len();
        let limit = match p {
            1 | 2 => MAX_ENUMERATED_EXCEPTIONS,
            3 => 48,
            _ => 24,
        };
        if total < p || total > limit {
            return total;
        }
        let mut best = if self.inputs() == 1 {
            let mut order = [0; MAX_ENUMERATED_EXCEPTIONS];
            order[..total].copy_from_slice(exceptional);
            largest_multiplicities(rows, &mut order[..total], p - 1)
        } else {
            let members = exceptional.iter().map(|&i| i as usize);
            total - Span::of(self, rows, &[]).packed(p, members)
        };
        let mut positions: [usize; MAX_FEATURES] = core::array::from_fn(|k| k);
        loop {
            let mut group = [0; MAX_FEATURES];
            for (slot, &k) in group.iter_mut().zip(&positions[..p]) {
                *slot = exceptional[k] as usize;
            }
            let group = &group[..p];
            if let Ok(Some(law)) = self.through::<Residues>(rows, group) {
                let count = exceptional
                    .iter()
                    .filter(|&&i| law.agrees::<Residues>(&rows[i as usize]) == Ok(true))
                    .count();
                best = best.max(count);
            } else if self.through::<Integers>(rows, group) != Ok(None) {
                // A zero residue without an exact zero hides a possible law.
                return total;
            }
            if !next_combination(&mut positions[..p], total) {
                return best;
            }
        }
    }
}

/// Coordinates translated by one row. The families are closed under
/// translation, which keeps clustered large values small.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Frame {
    family: Family,
    inputs: [i128; MAX_INPUTS],
    output: i128,
}

impl Frame {
    fn new(family: Family, origin: &Row) -> Self {
        let mut inputs = [0; MAX_INPUTS];
        let used = family.inputs();
        inputs[..used].copy_from_slice(&origin.inputs[..used]);
        Self {
            family,
            inputs,
            output: origin.output,
        }
    }

    /// (1, x, x^2) or (1, x1, .., xk) in translated inputs.
    fn features<R: Ring>(
        &self,
        inputs: &[i128; MAX_INPUTS],
    ) -> Result<[i128; MAX_FEATURES], Refusal> {
        let mut features = [1, 0, 0, 0];
        match self.family {
            Family::Polynomial { degree: 0 } => {}
            Family::Polynomial { degree } => {
                features[1] = R::sub(inputs[0], self.inputs[0])?;
                if degree == 2 {
                    features[2] = R::mul(features[1], features[1])?;
                }
            }
            Family::Affine { inputs: used } => {
                for j in 0..used as usize {
                    features[j + 1] = R::sub(inputs[j], self.inputs[j])?;
                }
            }
        }
        Ok(features)
    }

    fn target<R: Ring>(&self, row: &Row) -> Result<i128, Refusal> {
        R::sub(row.output, self.output)
    }

    /// Nonconstant features followed by the target.
    fn equation<R: Ring>(&self, row: &Row) -> Result<[i128; MAX_FEATURES], Refusal> {
        let target = self.family.features() - 1;
        let features = self.features::<R>(&row.inputs)?;
        let mut line = [0; MAX_FEATURES];
        line[..target].copy_from_slice(&features[1..=target]);
        line[target] = self.target::<R>(row)?;
        Ok(line)
    }

    fn line<R: Ring>(&self, row: &Row) -> Result<[i128; MAX_FEATURES], Refusal> {
        let mut line = self.equation::<R>(row)?;
        R::primitive(&mut line);
        Ok(line)
    }
}

/// Independent rows, at most p of them, and the minors that relate another row
/// to them. The minors are kept, so another row costs one expansion. Minors of
/// fewer rows stay valid when later rows are dropped.
#[derive(Clone, Copy)]
struct Span<'a> {
    family: Family,
    rows: &'a [Row],
    group: [usize; MAX_FEATURES],
    length: usize,
    frame: Frame,
    residues: Minors,
    integers: Minors,
    /// Number of rows for which exact minors are known.
    exact: usize,
}

impl<'a> Span<'a> {
    fn of(family: Family, rows: &'a [Row], group: &[usize]) -> Self {
        let mut span = Self {
            family,
            rows,
            group: [0; MAX_FEATURES],
            length: 0,
            frame: Frame::new(family, &Row::default()),
            residues: [0; 1 << MAX_FEATURES],
            integers: [0; 1 << MAX_FEATURES],
            exact: 0,
        };
        for &i in group {
            span.push(i);
        }
        span
    }

    fn group(&self) -> &[usize] {
        &self.group[..self.length]
    }

    /// Add a row that is independent of the others.
    fn push(&mut self, i: usize) {
        let mut exact = self.exact == self.length;
        if self.length == 0 {
            self.frame = Frame::new(self.family, &self.rows[i]);
            (self.residues[0], self.integers[0]) = (1, 1);
        } else {
            let (above, width) = (self.length - 1, self.family.features());
            if let Ok(line) = self.frame.line::<Residues>(&self.rows[i]) {
                let _ = expand::<Residues>(&mut self.residues, &line[..width], above);
            }
            exact &= self
                .frame
                .line::<Integers>(&self.rows[i])
                .is_ok_and(|line| {
                    expand::<Integers>(&mut self.integers, &line[..width], above).is_ok()
                });
        }
        self.group[self.length] = i;
        self.length += 1;
        self.exact += usize::from(exact);
    }

    /// Keep only the first rows.
    fn truncate(&mut self, length: usize) {
        self.length = length;
        self.exact = self.exact.min(length);
    }

    /// Whether every minor of the rows and row i vanishes in the first
    /// `width` columns. With the target last, p columns include it.
    fn vanish<R: Ring>(&self, minors: &Minors, line: &[i128; MAX_FEATURES], width: usize) -> bool {
        selections(self.length, width).all(|columns| minor::<R>(minors, line, columns) == Ok(0))
    }

    /// The same statement about integers. An overflow does not prove it.
    fn vanish_exactly(&self, i: usize, width: usize) -> bool {
        self.exact == self.length
            && self
                .frame
                .equation::<Integers>(&self.rows[i])
                .is_ok_and(|line| {
                    let vanish = |line| self.vanish::<Integers>(&self.integers, line, width);
                    vanish(&line) || {
                        let mut line = line;
                        Integers::primitive(&mut line);
                        vanish(&line)
                    }
                })
    }

    /// Outputs of the rows with the same single input.
    fn repeated(&self, i: usize) -> impl Iterator<Item = i128> + '_ {
        let same = move |&&g: &&usize| self.rows[g].inputs[0] == self.rows[i].inputs[0];
        self.group()
            .iter()
            .filter(same)
            .map(|&g| self.rows[g].output)
    }

    /// Whether row i is independent of the rows. A nonzero residue proves it.
    /// A zero residue only skips the row. Distinct single inputs always give
    /// independent Vandermonde rows.
    fn independent(&self, i: usize) -> bool {
        if self.length == 0 || self.family.inputs() == 1 {
            return self.repeated(i).next().is_none();
        }
        self.frame
            .equation::<Residues>(&self.rows[i])
            .is_ok_and(|line| {
                !self.vanish::<Residues>(&self.residues, &line, self.family.features() - 1)
            })
    }

    /// Whether no law satisfies the rows together with row i: its features
    /// depend on theirs exactly and its target does not.
    fn contradicts(&self, i: usize) -> bool {
        if self.length == 0 || self.family.inputs() == 1 {
            return self.repeated(i).any(|output| output != self.rows[i].output);
        }
        let target = self.family.features() - 1;
        self.frame
            .equation::<Residues>(&self.rows[i])
            .is_ok_and(|line| {
                let vanish = |width| self.vanish::<Residues>(&self.residues, &line, width);
                vanish(target) && !vanish(target + 1)
            })
            && self.vanish_exactly(i, target)
    }

    /// Whether every law that satisfies the rows also satisfies row i.
    fn implies(&self, i: usize) -> bool {
        if self.length == 0 || self.family.inputs() == 1 {
            return self.repeated(i).any(|output| output == self.rows[i].output);
        }
        self.vanish_exactly(i, self.family.features())
    }

    /// Restart an exact learner whenever a member contradicts it. The rows of
    /// each restart are disjoint, and no law through the group satisfies them
    /// all, so each such law has at least this many exceptions among the
    /// members. Counting stops above the limit.
    fn contradictions(mut self, members: impl Iterator<Item = usize>, limit: usize) -> usize {
        let base = self.length;
        let mut law: Option<Law> = None;
        let mut count = 0;
        for i in members {
            let contradicted = match law {
                Some(law) => law.agrees::<Residues>(&self.rows[i]) == Ok(false),
                None if self.independent(i) => {
                    self.push(i);
                    if self.length == self.family.features() {
                        law = self
                            .family
                            .through::<Residues>(self.rows, self.group())
                            .unwrap_or(None);
                        if law.is_none() {
                            self.truncate(base);
                        }
                    }
                    false
                }
                None => self.contradicts(i),
            };
            if contradicted {
                count += 1;
                if count > limit {
                    break;
                }
                law = None;
                self.truncate(base);
            }
        }
        count
    }

    /// Greedy disjoint sets of members that extend the group to `size`
    /// independent rows, in the order of the members.
    fn packed(mut self, size: usize, members: impl Iterator<Item = usize>) -> usize {
        let base = self.length;
        let mut count = 0;
        for i in members {
            if self.independent(i) {
                self.push(i);
                if self.length == size {
                    count += 1;
                    self.truncate(base);
                }
            }
        }
        count
    }

    /// Extend the group to `size` independent rows on which many of the free
    /// rows depend. The first number counts disjoint such extensions among a
    /// sample of free rows. Samples only decide the order of the work.
    fn crowded(&self, size: usize, free: &[u32]) -> (usize, Self) {
        let mut best = (0, *self);
        for sample in 0..FLAT_SAMPLES {
            let mut flat = *self;
            let start = sample * free.len() / FLAT_SAMPLES;
            for &i in free[start..].iter().take(FLAT_WITNESSES) {
                if flat.length < size && flat.independent(i as usize) {
                    flat.push(i as usize);
                }
            }
            if flat.length == size {
                let witnesses = free.iter().step_by(free.len().div_ceil(FLAT_WITNESSES));
                let members = witnesses.map(|&i| i as usize);
                let complete = size == self.family.features();
                let count =
                    self.packed(size, members.filter(|&i| complete || !flat.independent(i)));
                if count > best.0 {
                    best = (count, flat);
                }
                if complete {
                    break;
                }
            }
        }
        best
    }
}

/// `denominator * (y - origin_y) = sum(numerator[j] * feature[j])`, where the
/// features (1, x, x^2) or (1, x1, .., xk) use inputs less the origin. The
/// origin of an acquired law is a row that determined it, never a row that
/// contradicts it. The denominator is positive and shares no common factor
/// with all numerators. Compare functions by `coefficients`, because equal
/// functions can have different origins.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Law {
    frame: Frame,
    numerators: [i128; MAX_FEATURES],
    denominator: i128,
}

impl Law {
    /// A supplied law in original coordinates, constant numerator first.
    pub fn given(
        family: Family,
        numerators: [i128; MAX_FEATURES],
        denominator: i128,
    ) -> Result<Self, Refusal> {
        if !family.valid()
            || denominator == 0
            || numerators[family.features()..].iter().any(|&n| n != 0)
        {
            return Err(Refusal::Invalid);
        }
        Self {
            frame: Frame::new(family, &Row::default()),
            numerators,
            denominator,
        }
        .reduced()
    }

    pub const fn family(&self) -> Family {
        self.frame.family
    }
    pub const fn origin(&self) -> ([i128; MAX_INPUTS], i128) {
        (self.frame.inputs, self.frame.output)
    }
    /// Numerators relative to the origin, constant first, and their positive
    /// denominator.
    pub const fn relative_coefficients(&self) -> ([i128; MAX_FEATURES], i128) {
        (self.numerators, self.denominator)
    }

    /// Numerators in original coordinates, constant first, and their positive
    /// denominator. Integer translation keeps them in lowest terms, so equal
    /// functions have equal coefficients. They can exceed i128 although the
    /// relative form is exact.
    pub fn coefficients(&self) -> Result<([i128; MAX_FEATURES], i128), Refusal> {
        type Z = Integers;
        let origin = Frame::new(self.frame.family, &Row::default());
        let shift = origin.features::<Z>(&self.frame.inputs)?;
        let mut numerators = self.numerators;
        let raised = Z::mul(self.denominator, self.frame.output)?;
        numerators[0] = Z::add(numerators[0], raised)?;
        for j in 1..self.frame.family.features() {
            let term = Z::mul(self.numerators[j], shift[j])?;
            if j == 2 && self.frame.family.inputs() == 1 {
                // c*(x - s)^2 = c*x^2 - 2*c*s*x + c*s^2
                let twice = Z::mul(2, Z::mul(self.numerators[2], shift[1])?)?;
                numerators[1] = Z::sub(numerators[1], twice)?;
                numerators[0] = Z::add(numerators[0], term)?;
            } else {
                numerators[0] = Z::sub(numerators[0], term)?;
            }
        }
        Ok((numerators, self.denominator))
    }

    fn reduced(mut self) -> Result<Self, Refusal> {
        let mut divisor = self.denominator.unsigned_abs();
        for numerator in self.numerators {
            divisor = gcd(divisor, numerator.unsigned_abs());
        }
        let mut divisor = i128::try_from(divisor).map_err(|_| Refusal::Overflow)?;
        if self.denominator < 0 {
            divisor = -divisor;
        }
        for value in self.numerators.iter_mut().chain([&mut self.denominator]) {
            *value = value.checked_div(divisor).ok_or(Refusal::Overflow)?;
        }
        Ok(self)
    }

    fn agrees<R: Ring>(&self, row: &Row) -> Result<bool, Refusal> {
        let features = self.frame.features::<R>(&row.inputs)?;
        let used = self.frame.family.features();
        let mut value = self.numerators[0];
        for (&numerator, &feature) in self.numerators[1..used].iter().zip(&features[1..]) {
            value = R::add(value, R::mul(numerator, feature)?)?;
        }
        Ok(value == R::mul(self.denominator, self.frame.target::<R>(row)?)?)
    }

    /// Exact agreement of one row. Unequal residues already decide a
    /// disagreement. Agreement is accepted only from exact integers.
    pub fn matches(&self, row: &Row) -> Result<bool, Refusal> {
        Ok(self.agrees::<Residues>(row)? && self.agrees::<Integers>(row)?)
    }

    /// Conditional evaluation in original coordinates, as a reduced rational.
    pub fn evaluate(&self, inputs: [i128; MAX_INPUTS]) -> Result<(i128, i128), Refusal> {
        type Z = Integers;
        let features = self.frame.features::<Z>(&inputs)?;
        let mut value = Z::mul(self.frame.output, self.denominator)?;
        for (&numerator, &feature) in self.numerators.iter().zip(&features) {
            value = Z::add(value, Z::mul(numerator, feature)?)?;
        }
        // The divisor is at most the positive denominator.
        let divisor = gcd(value.unsigned_abs(), self.denominator.unsigned_abs()) as i128;
        Ok((value / divisor, self.denominator / divisor))
    }

    /// Indices of disagreeing rows in order, evaluated one row at a time.
    pub fn exceptions<'a>(&'a self, rows: &'a [Row]) -> Exceptions<'a> {
        Exceptions {
            law: self,
            rows,
            next: 0,
        }
    }
}

pub struct Exceptions<'a> {
    law: &'a Law,
    rows: &'a [Row],
    next: usize,
}

impl Iterator for Exceptions<'_> {
    type Item = Result<usize, Refusal>;
    fn next(&mut self) -> Option<Self::Item> {
        while let Some(row) = self.rows.get(self.next) {
            let index = self.next;
            self.next += 1;
            match self.law.matches(row) {
                Ok(true) => {}
                Ok(false) => return Some(Ok(index)),
                Err(refusal) => return Some(Err(refusal)),
            }
        }
        None
    }
}

/// Algebraic certificate for one law on one set of rows, however the law was
/// found. Every other law in the family agrees with at most `rival_bound`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Certificate {
    pub agreement: usize,
    pub exceptions: usize,
    /// Most agreeing rows that another law can also satisfy.
    pub shared_bound: usize,
    /// Most exceptions that another law can satisfy. They are inspected only
    /// when their number alone does not decide uniqueness.
    pub exception_bound: usize,
    pub rival_bound: usize,
    /// Agreeing inputs include more distinct values than coefficients.
    pub supported: bool,
}

impl Certificate {
    pub const fn unique(&self) -> bool {
        self.rival_bound < self.agreement
    }
}

/// `scratch` holds agreeing row indices while repeated inputs are counted. A
/// shorter slice stays sound and may give a weaker bound.
pub fn certify(law: &Law, rows: &[Row], scratch: &mut [u32]) -> Result<Certificate, Refusal> {
    if rows.len() > u32::MAX as usize {
        return Err(Refusal::Invalid);
    }
    let family = law.frame.family;
    let mut stored = [0; MAX_ENUMERATED_EXCEPTIONS];
    let mut exceptions = 0;
    for i in law.exceptions(rows) {
        let i = i?;
        if let Some(slot) = stored.get_mut(exceptions) {
            *slot = i as u32;
        }
        exceptions += 1;
    }
    let agreement = rows.len() - exceptions;
    let member = |i: usize| law.matches(&rows[i]) == Ok(true);
    let shared_bound = family.shared(rows, member, agreement, scratch);
    let mut exception_bound = exceptions;
    if shared_bound + exceptions >= agreement {
        let outside = spread(rows.len()).filter(|&i| !member(i));
        exception_bound -= Span::of(family, rows, &[]).contradictions(outside, exceptions);
        if let Some(stored) = stored.get(..exceptions) {
            exception_bound = exception_bound.min(family.within(rows, stored));
        }
    }
    Ok(Certificate {
        agreement,
        exceptions,
        shared_bound,
        exception_bound,
        rival_bound: shared_bound + exception_bound,
        supported: supported(rows, family.inputs(), family.features() + 1, |row| {
            law.matches(row)
        })?,
    })
}

/// `L` is the kind of law: [`Law`] here, or [`crate::rounded::Law`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Fit<L = Law> {
    pub law: L,
    pub agreement: usize,
    pub exceptions: usize,
    /// Proven upper bound on the agreement of every other law in the family.
    pub rival_bound: usize,
    /// Every law with as few exceptions was examined.
    pub exhaustive: bool,
    /// The algebraic certificate alone proves uniqueness.
    pub algebraic: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome<L = Law> {
    /// The only law in the family with the largest agreement.
    Unique(Fit<L>),
    /// Two laws agree with equally many rows, so neither is the unique best.
    /// `maximal` states whether a better law is proven impossible.
    Ambiguous {
        first: L,
        second: L,
        agreement: usize,
        maximal: bool,
    },
    /// A law within the budget whose uniqueness is not proven.
    Withheld {
        law: L,
        agreement: usize,
        rival_bound: usize,
    },
    /// The unique best law, but its agreeing inputs only determine it.
    Unsupported { law: L, agreement: usize },
    /// Proven: every law in the family has more exceptions than the budget.
    NoLaw,
    /// Nothing was found, and absence is not proven.
    Incomplete,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Evidence {
    pub rows: usize,
    pub budget: usize,
    /// Disjoint row sets that satisfy no common law. Every law has at least
    /// this many exceptions. Counting stops above the budget.
    pub contradictions: usize,
    pub blocks: usize,
    pub candidates: usize,
    /// Candidates that exact arithmetic could not decide.
    pub unresolved: usize,
    pub row_checks: u64,
    /// Every law that was not examined has at least this many exceptions.
    pub coverage: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Inference<L = Law> {
    pub outcome: Outcome<L>,
    pub evidence: Evidence,
}

/// Acquire the law with the fewest exceptions, at most `budget`, and decide
/// whether it is unique. Row order affects work and completeness, never the
/// soundness of an outcome. `scratch` is used as in [`certify`], and with one
/// entry per row also to decide tables where many rows share an input value.
/// A shorter slice stays sound and leaves more answers undecided.
pub fn infer(
    family: Family,
    rows: &[Row],
    budget: usize,
    scratch: &mut [u32],
) -> Result<Inference, Refusal> {
    if !family.valid() || rows.len() > u32::MAX as usize {
        return Err(Refusal::Invalid);
    }
    let p = family.features();
    // An accepted law keeps a witness beyond the rows that determine it.
    let most = rows.len().checked_sub(p + 1).ok_or(Refusal::Insufficient)?;
    if budget > most {
        return Err(Refusal::Invalid);
    }
    let mut search = Search {
        family,
        rows,
        best: None,
        rival: None,
        evidence: Evidence {
            rows: rows.len(),
            budget,
            contradictions: Span::of(family, rows, &[]).contradictions(spread(rows.len()), budget),
            ..Evidence::default()
        },
    };
    if search.evidence.contradictions > budget {
        return Ok(Inference {
            outcome: Outcome::NoLaw,
            evidence: search.evidence,
        });
    }
    for width in [p, p + 1] {
        search.sweep(width);
        if search.exhausted() {
            break;
        }
    }
    if search.evidence.blocks == 0 {
        return Err(Refusal::Unidentifiable);
    }
    if !search.exhausted() && scratch.len() >= rows.len() && !search.certified(scratch)? {
        let free = &mut scratch[..rows.len()];
        for (slot, i) in free.iter_mut().zip(spread(rows.len())) {
            *slot = i as u32;
        }
        let coverage = search.extend(&Span::of(family, rows, &[]), free, 0);
        search.evidence.coverage = search.evidence.coverage.max(coverage);
    }
    let evidence = search.evidence;
    let exhaustive = search.exhausted();
    let outcome = match search.best {
        None if exhaustive => Outcome::NoLaw,
        None => Outcome::Incomplete,
        Some((law, exceptions)) => {
            let certificate = certify(&law, rows, scratch)?;
            let agreement = certificate.agreement;
            let algebraic = certificate.unique();
            if let Some(second) = search.rival {
                Outcome::Ambiguous {
                    first: law,
                    second,
                    agreement,
                    maximal: exhaustive || certificate.rival_bound <= agreement,
                }
            } else if !(exhaustive || algebraic) {
                Outcome::Withheld {
                    law,
                    agreement,
                    rival_bound: certificate.rival_bound,
                }
            } else if !certificate.supported {
                Outcome::Unsupported { law, agreement }
            } else {
                Outcome::Unique(Fit {
                    law,
                    agreement,
                    exceptions,
                    rival_bound: certificate.rival_bound.min(agreement - 1),
                    exhaustive,
                    algebraic,
                })
            }
        }
    };
    Ok(Inference { outcome, evidence })
}

struct Search<'a> {
    family: Family,
    rows: &'a [Row],
    best: Option<(Law, usize)>,
    /// A different law with exactly as many exceptions as the best.
    rival: Option<Law>,
    evidence: Evidence,
}

impl Search<'_> {
    /// Most exceptions of a law that can still change the outcome.
    fn limit(&self) -> usize {
        self.best
            .map_or(self.evidence.budget, |(_, exceptions)| exceptions)
    }
    fn exhausted(&self) -> bool {
        self.evidence.coverage > self.limit()
    }

    /// Cut the rows into disjoint blocks in general position and examine
    /// every law through p rows of a block. Any other law satisfies at most
    /// p-1 rows of each block, so uncovered laws accumulate exceptions.
    fn sweep(&mut self, width: usize) {
        let mut block = [0; MAX_FEATURES + 1];
        let (mut length, mut coverage) = (0, 0);
        for i in spread(self.rows.len()) {
            if coverage > self.limit() {
                break;
            }
            if self.family.general(self.rows, &block[..length], i) {
                block[length] = i;
                length += 1;
                if length == width {
                    coverage += self.cover(&block[..length]);
                    length = 0;
                }
            }
        }
        if length >= self.family.features() && coverage <= self.limit() {
            coverage += self.cover(&block[..length]);
        }
        self.evidence.coverage = self.evidence.coverage.max(coverage);
    }

    /// Exceptions in this block of every law that remains unexamined.
    fn cover(&mut self, block: &[usize]) -> usize {
        let p = self.family.features();
        self.evidence.blocks += 1;
        let resolved = if block.len() == p {
            self.examine(block)
        } else {
            // Every law of the block is examined, also after an undecided one.
            let mut resolved = true;
            for omitted in 0..block.len() {
                resolved &= self.examine(&without(block, omitted)[..p]);
            }
            resolved
        };
        if resolved {
            block.len() + 1 - p
        } else {
            0
        }
    }

    /// Whether the algebraic bound already settles the best law.
    fn certified(&self, scratch: &mut [u32]) -> Result<bool, Refusal> {
        match self.best {
            Some((law, _)) if self.rival.is_none() => {
                Ok(certify(&law, self.rows, scratch)?.unique())
            }
            _ => Ok(false),
        }
    }

    /// Examine laws that satisfy an independent group. Any other law through
    /// the group has at least the returned number of exceptions. `fixed` rows
    /// contradict the group itself and `free` holds the rows independent of
    /// it. Where nearly all rows share an input value, few groups determine a
    /// law, but many smaller blocks fix all laws on the shared rows at once.
    fn extend(&mut self, group: &Span, free: &mut [u32], fixed: usize) -> usize {
        let p = self.family.features();
        let members = free.iter().map(|&i| i as usize);
        let mut bound = fixed + group.contradictions(members, self.limit() - fixed);
        // Whole groups were already tried without a common part.
        let sizes = group.length + 1..p + usize::from(group.length > 0);
        let mut plans = [(0, *group); MAX_FEATURES];
        for (plan, size) in plans.iter_mut().zip(sizes) {
            *plan = group.crowded(size, free);
        }
        plans.sort_unstable_by_key(|(count, _)| core::cmp::Reverse(*count));
        for (count, flat) in plans {
            if count == 0 || bound > self.limit() {
                break;
            }
            bound = bound.max(self.cut(group, &flat, free, fixed));
        }
        bound
    }

    /// Cut free rows into disjoint blocks that extend the group to as many
    /// independent rows as the flat has. A law through the group satisfies a
    /// whole block, and is then bounded by that block, or contradicts a row in
    /// every block.
    fn cut(&mut self, group: &Span, flat: &Span, free: &mut [u32], fixed: usize) -> usize {
        let size = flat.length;
        let complete = size == self.family.features();
        let mut block = *group;
        // Blocks whose laws were extended further, and the least bound.
        let mut known: [Option<Span>; MAX_FLATS] = [None; MAX_FLATS];
        let (mut least, mut resolved, mut separated) = (usize::MAX, 0, false);
        for i in spread(self.rows.len()) {
            if fixed + resolved > self.limit() || least <= self.limit() {
                break;
            }
            if !block.independent(i) || !complete && flat.independent(i) {
                continue;
            }
            block.push(i);
            if block.length < size {
                continue;
            }
            let full = block;
            block.truncate(group.length);
            let added = &full.group()[group.length..];
            if complete {
                resolved += usize::from(self.examine_free(full.group(), free, fixed));
                let rows = self.rows;
                let holds =
                    |&i: &usize| self.best.map(|(law, _)| law.matches(&rows[i])) == Some(Ok(true));
                if let Some((law, _)) = self
                    .best
                    .filter(|_| !separated && full.group().iter().all(holds))
                {
                    // The law satisfies the group. Any other law through the
                    // group fails in each of these sets.
                    separated = true;
                    let agrees = |i: &usize| law.matches(&rows[*i]) == Ok(true);
                    let members = free.iter().map(|&i| i as usize).filter(agrees);
                    let apart = fixed + group.packed(size, members);
                    if apart > self.limit() {
                        return apart;
                    }
                }
                continue;
            }
            if known
                .iter()
                .flatten()
                .any(|k| added.iter().all(|&i| k.implies(i)))
            {
                resolved += 1;
                continue;
            }
            let mut exceptions = fixed;
            for &i in free.iter() {
                self.evidence.row_checks += 1;
                exceptions += usize::from(full.contradicts(i as usize));
                if exceptions > self.limit() {
                    break;
                }
            }
            if exceptions <= self.limit() {
                let Some(slot) = known.iter_mut().find(|slot| slot.is_none()) else {
                    break;
                };
                *slot = Some(full);
                let members = free
                    .iter()
                    .map(|&i| i as usize)
                    .filter(|&i| full.implies(i));
                let apart = fixed + group.packed(size, members);
                let mut count = 0;
                for k in 0..free.len() {
                    if full.independent(free[k] as usize) {
                        free.swap(count, k);
                        count += 1;
                    }
                }
                exceptions = self.extend(&full, &mut free[..count], exceptions);
                if apart > self.limit() {
                    return exceptions.min(apart);
                }
            }
            least = least.min(exceptions);
            resolved += 1;
        }
        least.min(fixed + resolved)
    }

    /// Examine the law through a determining group that contains a common
    /// part with `fixed` exceptions. Free rows alone reject most laws.
    fn examine_free(&mut self, group: &[usize], free: &[u32], fixed: usize) -> bool {
        let limit = self.limit();
        if let Ok(Some(law)) = self.family.through::<Residues>(self.rows, group) {
            let mut exceptions = fixed;
            for &i in free {
                self.evidence.row_checks += 1;
                let agrees = law.agrees::<Residues>(&self.rows[i as usize]);
                exceptions += usize::from(agrees == Ok(false));
                if exceptions > limit {
                    return true;
                }
            }
        }
        self.examine(group)
    }

    /// Examine the law through a determining group. False means that exact
    /// arithmetic could not decide whether it is within the limit.
    fn examine(&mut self, group: &[usize]) -> bool {
        let (family, rows, limit) = (self.family, self.rows, self.limit());
        let explains = |law: &Law| group.iter().all(|&i| law.matches(&rows[i]) == Ok(true));
        if self.best.is_some_and(|(law, _)| explains(&law))
            || self.rival.is_some_and(|law| explains(&law))
        {
            return true;
        }
        self.evidence.candidates += 1;
        let checks = &mut self.evidence.row_checks;
        let mut count = |agrees: &dyn Fn(&Row) -> Result<bool, Refusal>| {
            let mut exceptions = 0;
            for i in spread(rows.len()) {
                *checks += 1;
                exceptions += usize::from(!agrees(&rows[i])?);
                if exceptions > limit {
                    return Ok(None);
                }
            }
            Ok(Some(exceptions))
        };
        // Residues reject a failing law at any magnitude.
        if let Ok(Some(law)) = family.through::<Residues>(rows, group) {
            if count(&|row| law.agrees::<Residues>(row)) == Ok(None) {
                return true;
            }
        }
        let law = match family.through::<Integers>(rows, group) {
            Ok(Some(law)) => law.reduced(),
            Ok(None) => Err(Refusal::Unidentifiable),
            Err(_) => family.lifted(rows, group),
        };
        match law.and_then(|law| Ok((law, count(&|row| law.matches(row))?))) {
            Ok((_, None)) => true,
            Ok((law, Some(exceptions))) => {
                if self.best.is_some_and(|(_, least)| least == exceptions) {
                    self.rival.get_or_insert(law);
                } else {
                    (self.best, self.rival) = (Some((law, exceptions)), None);
                }
                true
            }
            Err(_) => {
                self.evidence.unresolved += 1;
                false
            }
        }
    }
}

/// The law determined by the given rows. Any other candidate generator can
/// use the same arithmetic and the same certificate.
pub fn interpolate(family: Family, rows: &[Row], group: &[usize]) -> Result<Option<Law>, Refusal> {
    if !family.valid() || group.len() != family.features() || group.iter().any(|&i| i >= rows.len())
    {
        return Err(Refusal::Invalid);
    }
    match family.through::<Integers>(rows, group)? {
        Some(law) => law.reduced().map(Some),
        None => Ok(None),
    }
}

/// Whether agreeing rows contain at least `needed` distinct inputs.
pub(crate) fn supported(
    rows: &[Row],
    used: usize,
    needed: usize,
    agrees: impl Fn(&Row) -> Result<bool, Refusal>,
) -> Result<bool, Refusal> {
    let mut seen = [[0; MAX_INPUTS]; MAX_FEATURES + 1];
    let mut count = 0;
    for row in rows {
        let known = seen[..count]
            .iter()
            .any(|s| s[..used] == row.inputs[..used]);
        if !known && agrees(row)? {
            seen[count] = row.inputs;
            count += 1;
            if count == needed {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Every index below n once, in steps close to the golden section of n.
/// Tables are often sorted or repeat a value for long runs. Consecutive steps
/// land far apart, so blocks waste fewer rows and wrong laws fail earlier.
pub(crate) fn spread(n: usize) -> impl Iterator<Item = usize> {
    let mut step = (n as u64 * 618_033_989 / 1_000_000_000).max(1);
    while gcd(step.into(), n as u128) > 1 {
        step -= 1;
    }
    (0..n).scan(0, move |next, _| {
        let index = *next as usize;
        *next = (*next + step) % n as u64;
        Some(index)
    })
}

fn without(block: &[usize], omitted: usize) -> [usize; MAX_FEATURES] {
    let mut rest = [0; MAX_FEATURES];
    let kept = block[..omitted].iter().chain(&block[omitted + 1..]);
    for (slot, &i) in rest.iter_mut().zip(kept) {
        *slot = i;
    }
    rest
}

fn strictly_monotone(rows: &[Row]) -> bool {
    let mut pairs = rows.windows(2);
    let mut reversed = pairs.clone();
    pairs.all(|w| w[0].inputs[0] < w[1].inputs[0])
        || reversed.all(|w| w[0].inputs[0] > w[1].inputs[0])
}

/// Sum of the `count` largest multiplicities of the first input. Sorts the
/// supplied indices in place.
fn largest_multiplicities(rows: &[Row], indices: &mut [u32], count: usize) -> usize {
    if count == 0 {
        return 0;
    }
    let input = |i: u32| rows[i as usize].inputs[0];
    indices.sort_unstable_by_key(|&i| input(i));
    let mut largest = [0; MAX_FEATURES - 1];
    for run in indices.chunk_by(|&a, &b| input(a) == input(b)) {
        // Replace the smallest kept run, then restore descending order.
        if run.len() > largest[count - 1] {
            largest[count - 1] = run.len();
            largest[..count].sort_unstable_by(|a, b| b.cmp(a));
        }
    }
    largest[..count].iter().sum()
}

/// Advance strictly increasing positions below n in lexicographic order.
fn next_combination(positions: &mut [usize], n: usize) -> bool {
    let k = positions.len();
    let Some(j) = (0..k).rev().find(|&j| positions[j] < n - (k - j)) else {
        return false;
    };
    positions[j] += 1;
    for next in j + 1..k {
        positions[next] = positions[next - 1] + 1;
    }
    true
}

/// Column sets of the given size, as bits below `width`.
fn selections(size: usize, width: usize) -> impl Iterator<Item = usize> {
    (1usize..1 << width).filter(move |columns| columns.count_ones() as usize == size)
}

/// The minor of the lines above and one further line in the given columns,
/// expanded along the further line. It needs no division, so the same steps
/// are valid in both rings.
fn minor<R: Ring>(minors: &Minors, line: &[i128], columns: usize) -> Result<i128, Refusal> {
    let mut sum = 0;
    for j in (0..line.len()).filter(|j| columns >> j & 1 == 1) {
        let term = R::mul(line[j], minors[columns & !(1 << j)])?;
        let later = (columns >> (j + 1)).count_ones();
        sum = if later % 2 == 0 {
            R::add(sum, term)?
        } else {
            R::sub(sum, term)?
        };
    }
    Ok(sum)
}

/// Extend the minors of the lines above by one line.
fn expand<R: Ring>(minors: &mut Minors, line: &[i128], above: usize) -> Result<(), Refusal> {
    for columns in selections(above + 1, line.len()) {
        minors[columns] = minor::<R>(minors, line, columns)?;
    }
    Ok(())
}

/// Inverse of an odd number modulo 2^128. Each step doubles the correct bits.
fn inverse(odd: u128) -> u128 {
    let mut x = odd;
    for _ in 0..6 {
        x = x.wrapping_mul(2u128.wrapping_sub(odd.wrapping_mul(x)));
    }
    x
}

/// Integers a and b > 0 with a = b * residue modulo 2^(128-t). If some exist
/// that do not exceed 2^((127-t)/2), the exponent rounded down, the quotient is
/// theirs. It comes from the remainders of Euclid's algorithm.
fn small_fraction(residue: u128, t: u32) -> (i128, i128) {
    let last = u128::MAX >> t;
    let small = 1 << ((127 - t) / 2);
    let residue = residue & last;
    if residue <= small {
        return (residue as i128, 1);
    }
    let (mut high, mut low) = (residue, last % residue + 1);
    let (mut before, mut factor) = (1, -((last / residue) as i128));
    while low > small {
        let quotient = (high / low) as i128;
        (high, low) = (low, high % low);
        (before, factor) = (factor, before - quotient * factor);
    }
    if factor < 0 {
        (-(low as i128), -factor)
    } else {
        (low as i128, factor)
    }
}

pub(crate) fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

#[cfg(test)]
mod tests;
