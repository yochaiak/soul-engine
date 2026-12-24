//! Exact laws behind rounded values.
//!
//! A published percentage, tax or average is often an exact value after
//! rounding. A row agrees with a law when the stated rounding turns the exact
//! value into the published one. Many nearby real weights then fit the same
//! rows, so the caller also states a step: every weight is a whole multiple of
//! it. Among those laws the module finds the one with the fewest exceptions
//! and decides whether it is the only one.
//!
//! While one number is unknown, each row allows a range of its values, and
//! counting how many ranges overlap compares all laws at once. While more are
//! unknown, disjoint groups of rows first confine one weight, because a law
//! with e exceptions satisfies all but at most e groups completely. Every value
//! that is left becomes a problem with one unknown less. Decisions use exact
//! integers. There is no floating point, randomness or allocation. Statements,
//! proofs, measured results and limits are in docs/ROUNDING.md.

use crate::robust::{
    gcd, spread, supported, Evidence, Fit, Inference, Integers, Outcome, Refusal, Ring, Row,
    MAX_INPUTS,
};
type Z = Integers;

/// Most values of one weight that are followed further.
pub const MAX_VALUES: usize = 64;
/// Most problems with one unknown that are solved for one answer.
pub const MAX_PASSES: usize = 512;
/// The constant follows the weights among the unknowns.
const CONSTANT: usize = MAX_INPUTS;
const UNKNOWNS: usize = MAX_INPUTS + 1;
/// Values fixed so far. The others are open.
type Known = [Option<i128>; UNKNOWNS];

/// How published values came from exact ones. One unit is one step of the last
/// published digit, so 12.5 with one decimal is the integer 125.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Rounding {
    /// The output was rounded to the nearest unit. A tie may go either way.
    Nearest,
    /// The output was rounded down.
    Down,
    /// The output was rounded up.
    Up,
    /// The digits of the output after the last published one were dropped.
    TowardZero,
    /// The output and all inputs were rounded to the nearest unit. A row
    /// agrees when some values that round to it satisfy the law exactly.
    Everywhere,
}

/// The laws under consideration. The value before rounding is
/// `(a1*x1 + .. + ak*xk) / divisor + constant`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Family {
    /// Weighted inputs, 1 to 3. Products of columns can be supplied as inputs.
    pub inputs: u8,
    /// The next input after them divides the sum. It must not be zero.
    pub divided: bool,
    /// Whether a constant is added. It is a whole number of output units.
    pub constant: bool,
    /// Every weight is a whole multiple of this positive fraction.
    pub step: (i128, i128),
    pub rounding: Rounding,
}

/// Each weight is `multiples[j]` times the step of the family.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Law {
    pub family: Family,
    pub multiples: [i128; MAX_INPUTS],
    pub constant: i128,
}

/// A row as bounds on its open unknowns. With step n/d,
///   low <= sum of 4n*z*x over open weights + 4d*c*divisor <= high,
/// where both ends move outward by 2n*|z| per open weight if inputs were
/// rounded too. Every quantity is an integer, so strict bounds become closed.
#[derive(Clone, Copy, Default)]
struct Bounds {
    inputs: [i128; MAX_INPUTS],
    divisor: i128,
    low: i128,
    high: i128,
}

/// Values of one unknown that a row or a group of rows allows.
#[derive(Clone, Copy)]
enum Range {
    All,
    /// Between two values, or nowhere if they are out of order.
    Within(i128, i128),
    /// At most the first value or at least the second.
    Outside(i128, i128),
}

impl Family {
    fn valid(&self) -> bool {
        let used = self.inputs as usize + usize::from(self.divided);
        self.inputs >= 1
            && used <= MAX_INPUTS
            && self.step.0 > 0
            && self.step.1 > 0
            && !(self.blurred() == 1 && self.divided && self.constant)
    }
    /// One if inputs were rounded too, otherwise zero.
    const fn blurred(&self) -> i128 {
        matches!(self.rounding, Rounding::Everywhere) as i128
    }
    /// Number of weights and constants, called p.
    pub const fn unknowns(&self) -> usize {
        self.inputs as usize + self.constant as usize
    }

    fn bounds(&self, row: &Row, known: &Known) -> Result<Bounds, Refusal> {
        let used = self.inputs as usize;
        let mut inputs = row.inputs;
        let mut divisor = if self.divided { inputs[used] } else { 1 };
        if divisor < 0 {
            // The same value with a positive divisor.
            divisor = Z::sub(0, divisor)?;
            for x in &mut inputs[..used] {
                *x = Z::sub(0, *x)?;
            }
        }
        // Ends of twice the exact value, and which of them are excluded.
        let y = Z::mul(2, row.output)?;
        let (down, up) = ((0, 2, 0, 1), (-2, 0, 1, 0));
        let (below, above, open_low, open_high) = match self.rounding {
            Rounding::Nearest | Rounding::Everywhere => (-1, 1, 0, 0),
            Rounding::Down => down,
            Rounding::Up => up,
            Rounding::TowardZero if y > 0 => down,
            Rounding::TowardZero if y < 0 => up,
            Rounding::TowardZero => (-2, 2, 1, 1),
        };
        let (low, high) = (Z::add(y, below)?, Z::add(y, above)?);
        // A rounded divisor lies within half a unit as well.
        let blur = self.blurred();
        let half = if self.divided { blur } else { 0 };
        let double = Z::mul(2, divisor)?;
        let end = |value: i128, outward: i128| {
            let factor = Z::add(double, outward * half * value.signum())?;
            Z::mul(Z::mul(value, factor)?, self.step.1)
        };
        let mut low = Z::add(end(low, -1)?, open_low)?;
        let mut high = Z::sub(end(high, 1)?, open_high)?;
        for j in 0..used {
            let Some(z) = known[j] else { continue };
            let weight = Z::mul(Z::mul(2, self.step.0)?, z)?;
            let term = Z::mul(Z::mul(2, inputs[j])?, weight)?;
            let slack = blur * weight.checked_abs().ok_or(Refusal::Overflow)?;
            low = Z::sub(Z::sub(low, term)?, slack)?;
            high = Z::add(Z::sub(high, term)?, slack)?;
        }
        if let Some(c) = known[CONSTANT] {
            let term = Z::mul(Z::mul(Z::mul(4, self.step.1)?, c)?, divisor)?;
            low = Z::sub(low, term)?;
            high = Z::sub(high, term)?;
        }
        Ok(Bounds {
            inputs,
            divisor,
            low,
            high,
        })
    }

    /// Values of the only open unknown with which the row agrees. Exact.
    fn range(&self, row: &Bounds, unknown: usize) -> Result<Range, Refusal> {
        if unknown == CONSTANT {
            let unit = Z::mul(Z::mul(4, self.step.1)?, row.divisor)?;
            return Ok(Range::Within(ceil(row.low, unit), floor(row.high, unit)));
        }
        let blur = self.blurred();
        let unit = Z::mul(2, self.step.0)?;
        let x = row.inputs[unknown];
        if x == 0 {
            // Only the rounding of this input can still move the value.
            let least = ceil(row.low, unit).max(ceil(Z::sub(0, row.high)?, unit));
            return Ok(match least {
                ..=0 => Range::All,
                _ if blur == 1 => Range::Outside(-least, least),
                _ => Range::Within(1, 0),
            });
        }
        // The exact input lies between |x| - 1/2 and |x| + 1/2 if blurred.
        let size = Z::mul(2, x.checked_abs().ok_or(Refusal::Overflow)?)?;
        let near = Z::mul(unit, size - blur)?;
        let far = Z::mul(unit, Z::add(size, blur)?)?;
        let first = ceil(row.low, if row.low > 0 { far } else { near });
        let last = floor(row.high, if row.high < 0 { far } else { near });
        Ok(if x > 0 {
            Range::Within(first, last)
        } else {
            Range::Within(-last, -first)
        })
    }

    /// Values of one weight for which some law may satisfy the whole group,
    /// by Cramer's rule. `None` means that the group does not bound it.
    fn confine(&self, group: &[Bounds], open: &[usize], target: usize) -> Option<Range> {
        let lines = matrix(group, open);
        let all = (1 << group.len()) - 1;
        let determinant = determinant(&lines, all, all)?;
        let size = determinant.checked_abs().filter(|&size| size > 0)?;
        let blur = self.blurred();
        let (mut reach, mut spill) = (0i128, 0i128);
        let mut bounds = None;
        for (column, &unknown) in open.iter().enumerate() {
            if unknown == CONSTANT || (blur == 0 && unknown != target) {
                continue;
            }
            let (mut low, mut high, mut weight) = (0i128, 0i128, 0i128);
            for (i, row) in group.iter().enumerate() {
                let minor = minor(&lines, all, i, column)?;
                let ends = [row.low, row.high].map(|end| minor.checked_mul(end));
                let (a, b) = (ends[0]?, ends[1]?);
                low = low.checked_add(a.min(b))?;
                high = high.checked_add(a.max(b))?;
                weight = weight.checked_add(minor.checked_abs()?)?;
            }
            reach = reach.checked_add(low.checked_abs()?.max(high.checked_abs()?))?;
            spill = spill.checked_add(weight)?;
            if unknown == target {
                bounds = Some((low, high, weight));
            }
        }
        let (mut low, mut high, weight) = bounds?;
        if blur == 1 {
            // Large weights amplify the rounding of the inputs. The sum of
            // their sizes is bounded before it is used.
            let margin = size.checked_mul(2)?.checked_sub(spill)?;
            let slack = reach.checked_div(margin).filter(|_| margin > 0)?;
            let slack = slack.checked_mul(weight)?;
            low = low.checked_sub(slack)?;
            high = high.checked_add(slack)?;
        }
        let unit = self.step.0.checked_mul(4)?.checked_mul(size)?;
        let (first, last) = (ceil(low, unit), floor(high, unit));
        Some(if determinant > 0 {
            Range::Within(first, last)
        } else {
            Range::Within(-floor(high, unit), -ceil(low, unit))
        })
    }
}

impl Law {
    fn known(&self) -> Known {
        let [a, b, c] = self.multiples;
        [a, b, c, self.offset()].map(Some)
    }

    /// The constant if the family has one, otherwise zero.
    const fn offset(&self) -> i128 {
        if self.family.constant {
            self.constant
        } else {
            0
        }
    }

    /// Weight of input j as a reduced fraction.
    pub fn weight(&self, j: usize) -> Result<(i128, i128), Refusal> {
        let multiple = *self.multiples.get(j).ok_or(Refusal::Invalid)?;
        reduced(Z::mul(multiple, self.family.step.0)?, self.family.step.1)
    }

    /// The exact value before rounding, as a reduced fraction.
    pub fn evaluate(&self, inputs: [i128; MAX_INPUTS]) -> Result<(i128, i128), Refusal> {
        if !self.family.valid() {
            return Err(Refusal::Invalid);
        }
        let used = self.family.inputs as usize;
        let divisor = if self.family.divided { inputs[used] } else { 1 };
        let mut sum = 0;
        for (&multiple, &x) in self.multiples[..used].iter().zip(&inputs) {
            sum = Z::add(sum, Z::mul(multiple, x)?)?;
        }
        let denominator = Z::mul(self.family.step.1, divisor)?;
        let constant = Z::mul(self.offset(), denominator)?;
        let numerator = Z::add(Z::mul(sum, self.family.step.0)?, constant)?;
        reduced(numerator, denominator)
    }

    /// Whether the rounding turns the exact value into the published one.
    pub fn matches(&self, row: &Row) -> Result<bool, Refusal> {
        if !self.family.valid()
            || (self.family.divided && row.inputs[self.family.inputs as usize] == 0)
        {
            return Err(Refusal::Invalid);
        }
        let bounds = self.family.bounds(row, &self.known())?;
        Ok(bounds.low <= 0 && bounds.high >= 0)
    }

    /// Indices of disagreeing rows in order, evaluated one row at a time. A row
    /// whose products exceed 128 bits is an error instead of an index, even if
    /// [`infer`] could count it.
    pub fn exceptions<'a>(
        &'a self,
        rows: &'a [Row],
    ) -> impl Iterator<Item = Result<usize, Refusal>> + 'a {
        rows.iter()
            .enumerate()
            .filter_map(|(i, row)| match self.matches(row) {
                Ok(true) => None,
                Ok(false) => Some(Ok(i)),
                Err(refusal) => Some(Err(refusal)),
            })
    }
}

/// Ranges of one unknown, kept as separately sorted first and last values.
struct Overlaps<'a> {
    firsts: &'a mut [i128],
    lasts: &'a mut [i128],
    stored: usize,
    /// Ranges that include every value below all stored ones.
    below: usize,
    total: usize,
    common: (i128, i128),
    /// Disjoint sets of ranges that share no value.
    contradictions: usize,
}

/// A run of values that the same ranges include. An absent end is infinite.
struct Segment {
    first: Option<i128>,
    last: Option<i128>,
    depth: usize,
}

const EVERYTHING: (i128, i128) = (i128::MIN, i128::MAX);

impl<'a> Overlaps<'a> {
    fn new(scratch: &'a mut [i128]) -> Self {
        let (firsts, lasts) = scratch.split_at_mut(scratch.len() / 2);
        Self {
            firsts,
            lasts,
            stored: 0,
            below: 0,
            total: 0,
            common: EVERYTHING,
            contradictions: 0,
        }
    }

    fn add(&mut self, range: Range) {
        self.total += 1;
        let (first, last) = match range {
            Range::All => {
                self.below += 1;
                return;
            }
            Range::Within(first, last) if first > last => {
                self.contradictions += 1;
                return;
            }
            Range::Within(first, last) => {
                self.common = (self.common.0.max(first), self.common.1.min(last));
                if self.common.0 > self.common.1 {
                    self.contradictions += 1;
                    self.common = EVERYTHING;
                }
                (first, last)
            }
            Range::Outside(last, first) => {
                self.below += 1;
                (first, last)
            }
        };
        self.firsts[self.stored] = first;
        self.lasts[self.stored] = last;
        self.stored += 1;
    }

    fn sort(&mut self) {
        self.firsts[..self.stored].sort_unstable();
        self.lasts[..self.stored].sort_unstable();
    }

    /// All runs of values from the smallest to the largest, after sorting.
    fn segments(&self) -> impl Iterator<Item = Segment> + '_ {
        let (firsts, lasts) = (&self.firsts[..self.stored], &self.lasts[..self.stored]);
        let (mut i, mut j, mut depth) = (0, 0, self.below);
        let mut start = Some(None);
        core::iter::from_fn(move || {
            let first = start?;
            let segment_depth = depth;
            // Depth changes at a first value and just after a last value.
            let opens = firsts.get(i).copied();
            let closes = lasts.get(j).map(|&last| last + 1);
            let change = match (opens, closes) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            while i < firsts.len() && change == Some(firsts[i]) {
                (i, depth) = (i + 1, depth + 1);
            }
            while j < lasts.len() && change == Some(lasts[j] + 1) {
                (j, depth) = (j + 1, depth - 1);
            }
            start = change.map(Some);
            Some(Segment {
                first,
                last: change.map(|at| at - 1),
                depth: segment_depth,
            })
        })
    }

    /// The deepest values: their depth, the outermost two, and the largest
    /// depth of any value other than the first.
    fn peak(&self) -> (usize, i128, i128, usize) {
        let (mut depth, mut first, mut last, mut next) = (0, 0, 0, 0);
        for (k, segment) in self.segments().enumerate() {
            let (a, b) = match (segment.first, segment.last) {
                (Some(a), Some(b)) => (a, b),
                (Some(a), None) => (a, a + 1),
                (None, Some(b)) => (b - 1, b),
                (None, None) => (0, 1),
            };
            if k == 0 || segment.depth > depth {
                next = depth;
                (depth, first, last) = (segment.depth, a, b);
            } else if segment.depth == depth {
                last = b;
            } else {
                next = next.max(segment.depth);
            }
        }
        (depth, first, last, if first == last { next } else { depth })
    }

    /// Number of values that at least `depth` ranges include.
    fn count(&self, depth: usize) -> usize {
        self.segments()
            .filter(|segment| segment.depth >= depth)
            .fold(0, |sum, segment| {
                let size = match (segment.first, segment.last) {
                    (Some(a), Some(b)) => usize::try_from(b - a).unwrap_or(usize::MAX),
                    _ => usize::MAX,
                };
                sum.saturating_add(size).saturating_add(1)
            })
    }
}

/// Values of one weight to follow, each with the number of groups that every
/// law with this value breaks.
#[derive(Clone, Copy)]
struct Branches {
    weight: usize,
    values: [(usize, i128); MAX_VALUES],
    length: usize,
    /// The same number for all values that are not listed.
    rest: usize,
}

struct Search<'a> {
    family: Family,
    rows: &'a [Row],
    scratch: &'a mut [i128],
    best: Option<(Law, usize)>,
    /// A different law with exactly as many exceptions as the best.
    rival: Option<Law>,
    /// Every law other than the best has at least this many exceptions.
    others: usize,
    evidence: Evidence,
}

/// Find the law with the fewest exceptions, at most `budget`, and decide
/// whether it is the only one. `scratch` needs two values per row. Rows whose
/// divisor is zero have no exact value and must be left out. Row order affects
/// work and completeness, never the soundness of an outcome.
///
/// With one unknown the answer is always decided unless a number exceeds 128
/// bits. Two tied laws are then the outermost ones, and every tied law lies
/// between them. The exception is [`Rounding::Everywhere`] with an input of
/// zero: ties can have no end there, and all laws beyond the two tie as well.
pub fn infer(
    family: Family,
    rows: &[Row],
    budget: usize,
    scratch: &mut [i128],
) -> Result<Inference<Law>, Refusal> {
    let undefined = |row: &Row| family.divided && row.inputs[family.inputs as usize] == 0;
    if !family.valid()
        || rows.len() > u32::MAX as usize
        || scratch.len() / 2 < rows.len()
        || rows.iter().any(undefined)
    {
        return Err(Refusal::Invalid);
    }
    let p = family.unknowns();
    let most = rows.len().checked_sub(p + 1).ok_or(Refusal::Insufficient)?;
    if budget > most {
        return Err(Refusal::Invalid);
    }
    let mut search = Search {
        family,
        rows,
        scratch,
        best: None,
        rival: None,
        others: rows.len(),
        evidence: Evidence {
            rows: rows.len(),
            budget,
            coverage: rows.len(),
            ..Evidence::default()
        },
    };
    search.solve(&mut [None; UNKNOWNS])?;
    let (others, evidence) = (search.others, search.evidence);
    let rival_bound = rows.len() - others;
    let outcome = match search.best {
        None if others > budget => Outcome::NoLaw,
        None => Outcome::Incomplete,
        Some((law, exceptions)) => {
            let agreement = rows.len() - exceptions;
            if let Some(second) = search.rival {
                Outcome::Ambiguous {
                    first: law,
                    second,
                    agreement,
                    maximal: others >= exceptions,
                }
            } else if others <= exceptions {
                Outcome::Withheld {
                    law,
                    agreement,
                    rival_bound,
                }
            } else if !supported(
                rows,
                family.inputs as usize + usize::from(family.divided),
                p + 1,
                |row| law.matches(row),
            )? {
                Outcome::Unsupported { law, agreement }
            } else {
                Outcome::Unique(Fit {
                    law,
                    agreement,
                    exceptions,
                    rival_bound,
                    exhaustive: true,
                    algebraic: false,
                })
            }
        }
    };
    Ok(Inference { outcome, evidence })
}

impl Search<'_> {
    /// Most exceptions of a law that can still be certified. A law with more
    /// than `others` could not be told from laws that were not examined.
    fn limit(&self) -> usize {
        self.best
            .map_or(self.evidence.budget, |(_, exceptions)| exceptions)
            .min(self.others)
    }

    /// Laws that were not examined have at least this many exceptions.
    fn skip(&mut self, exceptions: usize) {
        self.others = self.others.min(exceptions);
        self.evidence.coverage = self.evidence.coverage.min(exceptions);
    }

    /// Consider every law that extends the known values.
    fn solve(&mut self, known: &mut Known) -> Result<(), Refusal> {
        let root = known.iter().all(Option::is_none);
        let mut open = [0; UNKNOWNS];
        let mut size = 0;
        for (j, value) in known.iter().enumerate() {
            let used = if j == CONSTANT {
                self.family.constant
            } else {
                j < self.family.inputs as usize
            };
            if used && value.is_none() {
                open[size] = j;
                size += 1;
            }
        }
        let open = &open[..size];
        if let [unknown] = *open {
            return self.decide(known, unknown, root);
        }
        // Follow the weight with the fewest possible values.
        let mut chosen: Option<Branches> = None;
        for &weight in open.iter().filter(|&&unknown| unknown != CONSTANT) {
            let Some(branches) = self.branches(known, open, weight, root)? else {
                return Ok(());
            };
            let limit = self.limit();
            let quality = |b: &Branches| (b.rest.min(limit + 1), MAX_VALUES - b.length);
            if chosen.is_none_or(|b| quality(&branches) > quality(&b)) {
                chosen = Some(branches);
            }
        }
        let branches = chosen.ok_or(Refusal::Unidentifiable)?;
        self.skip(branches.rest);
        for &(broken, value) in &branches.values[..branches.length] {
            if broken > self.limit() || self.evidence.candidates >= MAX_PASSES {
                self.skip(broken);
                continue;
            }
            known[branches.weight] = Some(value);
            if self.solve(known).is_err() {
                self.evidence.unresolved += 1;
                self.skip(broken);
            }
        }
        known[branches.weight] = None;
        Ok(())
    }

    /// Values of one weight that enough disjoint groups allow. `None` means
    /// that every law extending the known values has too many exceptions.
    fn branches(
        &mut self,
        known: &Known,
        open: &[usize],
        weight: usize,
        root: bool,
    ) -> Result<Option<Branches>, Refusal> {
        let limit = self.limit();
        let mut overlaps = Overlaps::new(self.scratch);
        let mut group = [Bounds::default(); UNKNOWNS];
        let (mut length, mut groups) = (0, 0);
        for i in spread(self.rows.len()) {
            let Ok(bounds) = self.family.bounds(&self.rows[i], known) else {
                continue;
            };
            group[length] = bounds;
            if !independent(&group[..=length], open) {
                continue;
            }
            length += 1;
            if length < open.len() {
                continue;
            }
            (length, groups) = (0, groups + 1);
            self.evidence.row_checks += open.len() as u64;
            if let Some(range) = self.family.confine(&group[..open.len()], open, weight) {
                overlaps.add(range);
                if overlaps.contradictions > limit {
                    break;
                }
            }
        }
        let (total, contradictions) = (overlaps.total, overlaps.contradictions);
        if root {
            self.evidence.blocks = self.evidence.blocks.max(groups);
            self.evidence.contradictions = self.evidence.contradictions.max(contradictions);
        }
        if contradictions > limit {
            self.skip(contradictions);
            return Ok(None);
        }
        if groups == 0 {
            return Err(Refusal::Unidentifiable);
        }
        overlaps.sort();
        // The smallest depth that leaves few enough values. Below the first
        // one, laws have more exceptions than the limit in any case.
        let (mut low, mut high) = (total.saturating_sub(limit).max(1), total + 1);
        while low < high {
            let middle = (low + high) / 2;
            if overlaps.count(middle) <= MAX_VALUES {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        let mut branches = Branches {
            weight,
            values: [(0, 0); MAX_VALUES],
            length: 0,
            rest: total,
        };
        for segment in overlaps.segments() {
            let broken = total - segment.depth;
            match (segment.first, segment.last) {
                (Some(first), Some(last)) if segment.depth >= low => {
                    for value in first..=last {
                        branches.values[branches.length] = (broken, value);
                        branches.length += 1;
                    }
                }
                _ => branches.rest = branches.rest.min(broken),
            }
        }
        branches.values[..branches.length].sort_unstable();
        Ok(Some(branches))
    }

    /// Compare all laws that differ only in the last open unknown.
    fn decide(&mut self, known: &Known, unknown: usize, root: bool) -> Result<(), Refusal> {
        let limit = self.limit();
        self.evidence.candidates += 1;
        let mut overlaps = Overlaps::new(self.scratch);
        for i in spread(self.rows.len()) {
            self.evidence.row_checks += 1;
            let bounds = self.family.bounds(&self.rows[i], known)?;
            overlaps.add(self.family.range(&bounds, unknown)?);
            if overlaps.contradictions > limit {
                break;
            }
        }
        let contradictions = overlaps.contradictions;
        if root {
            self.evidence.blocks = overlaps.total;
            self.evidence.contradictions = contradictions;
        }
        if contradictions > limit {
            self.skip(contradictions);
            return Ok(());
        }
        if root && overlaps.stored == 0 {
            // Every row accepts all values or none, so all laws tie.
            return Err(Refusal::Unidentifiable);
        }
        overlaps.sort();
        let (agreement, first, last, next) = overlaps.peak();
        let rows = self.rows.len();
        let exceptions = rows - agreement;
        let law = |value| {
            let mut all = *known;
            all[unknown] = Some(value);
            let [a, b, c, constant] = all.map(|value| value.unwrap_or(0));
            Law {
                family: self.family,
                multiples: [a, b, c],
                constant,
            }
        };
        if exceptions > limit {
            self.others = self.others.min(exceptions);
        } else if self.best.is_some_and(|(_, least)| least == exceptions) {
            self.others = self.others.min(exceptions);
            self.rival.get_or_insert(law(first));
        } else {
            let previous = self.best.map_or(rows, |(_, exceptions)| exceptions);
            self.others = self.others.min(previous).min(rows - next);
            self.rival = (first != last).then(|| law(last));
            self.best = Some((law(first), exceptions));
        }
        Ok(())
    }
}

/// The open columns of a group, one line per row.
fn matrix(group: &[Bounds], open: &[usize]) -> [[i128; UNKNOWNS]; UNKNOWNS] {
    let mut lines = [[0; UNKNOWNS]; UNKNOWNS];
    for (line, row) in lines.iter_mut().zip(group) {
        for (value, &unknown) in line.iter_mut().zip(open) {
            *value = if unknown == CONSTANT {
                row.divisor
            } else {
                row.inputs[unknown]
            };
        }
    }
    lines
}

/// Whether the rows are independent in their open columns. An overflow counts
/// as dependence, which only leaves a row unused.
fn independent(group: &[Bounds], open: &[usize]) -> bool {
    let lines = matrix(group, open);
    let rows = (1u32 << group.len()) - 1;
    (1u32..1 << open.len())
        .filter(|columns| columns.count_ones() as usize == group.len())
        .any(|columns| determinant(&lines, rows, columns).is_some_and(|value| value != 0))
}

/// Determinant of the selected rows and columns, expanded along the first row.
fn determinant(lines: &[[i128; UNKNOWNS]; UNKNOWNS], rows: u32, columns: u32) -> Option<i128> {
    if rows == 0 {
        return Some(1);
    }
    let line = &lines[rows.trailing_zeros() as usize];
    let (mut sum, mut sign) = (0i128, 1);
    for (column, &value) in line.iter().enumerate() {
        if columns >> column & 1 == 1 {
            if value != 0 {
                let rest = determinant(lines, rows & (rows - 1), columns & !(1 << column))?;
                sum = sum.checked_add(value.checked_mul(rest)?.checked_mul(sign)?)?;
            }
            sign = -sign;
        }
    }
    Some(sum)
}

/// Signed determinant without one row and one column of a square block.
fn minor(
    lines: &[[i128; UNKNOWNS]; UNKNOWNS],
    all: u32,
    row: usize,
    column: usize,
) -> Option<i128> {
    let value = determinant(lines, all & !(1 << row), all & !(1 << column))?;
    if (row + column) % 2 == 0 {
        Some(value)
    } else {
        value.checked_neg()
    }
}

/// Integer quotients with a positive divisor, rounded down and up.
fn floor(value: i128, divisor: i128) -> i128 {
    let quotient = value / divisor;
    quotient - i128::from(value - quotient * divisor < 0)
}
fn ceil(value: i128, divisor: i128) -> i128 {
    let quotient = value / divisor;
    quotient + i128::from(value - quotient * divisor > 0)
}

fn reduced(numerator: i128, denominator: i128) -> Result<(i128, i128), Refusal> {
    if denominator == 0 {
        return Err(Refusal::Invalid);
    }
    let common = gcd(numerator.unsigned_abs(), denominator.unsigned_abs());
    let common = i128::try_from(common).map_err(|_| Refusal::Overflow)?;
    let divisor = if denominator < 0 { -common } else { common };
    let quotient = |value: i128| value.checked_div(divisor).ok_or(Refusal::Overflow);
    Ok((quotient(numerator)?, quotient(denominator)?))
}

#[cfg(test)]
mod tests;
