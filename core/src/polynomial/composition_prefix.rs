//! Optional ordinary compilation of exact acquired program prefixes.
use super::{
    CompositionEvidence, CompositionProgram, Fraction, Law, Position, MAX_PROGRAM_STEPS,
    VOCABULARY_LIMIT,
};
use crate::affine::Error;

// Charge every direct path and each valid ordered pair's outer path. A
// direct path plus its valid self composition costs at most MAX_PROGRAM_STEPS;
// the two outer paths of any valid distinct pair also cost at most that limit.
const PREFIX_CAPACITY: usize = MAX_PROGRAM_STEPS * VOCABULARY_LIMIT * (VOCABULARY_LIMIT + 1) / 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompositionCompilationError {
    InvalidVocabularySize,
    Capacity,
}

/// Each non-root node represents exactly one immutable sequence prefix.
/// References point into the supplied vocabulary; no coefficient or input
/// results are stored here. Index zero is the root and the absent-child marker.
#[derive(Clone, Copy, Default)]
struct Node {
    required_pairs: u64,
    terminal_pairs: u64,
    first_child: u16,
    next_sibling: u16,
    required_direct: u8,
    terminal_direct: u8,
    operation: u8,
}

impl Node {
    fn active(&self, evidence: CompositionEvidence) -> bool {
        self.required_direct & evidence.direct_positions != 0
            || self.required_pairs & evidence.composed_positions != 0
    }
}

/// A bounded, reusable prefix plan for an exact program vocabulary. Equal
/// law sequences share an evaluation, but all original direct and ordered
/// pair positions retain their own identity. This is ordinary compilation;
/// it neither acquires a new mathematical law nor establishes applicability.
pub struct CompositionPrefixPlan<'a> {
    vocabulary: &'a [CompositionProgram],
    nodes: [Node; PREFIX_CAPACITY + 1],
    count: u16,
}

impl<'a> CompositionPrefixPlan<'a> {
    pub fn compile(
        vocabulary: &'a [CompositionProgram],
    ) -> Result<Self, CompositionCompilationError> {
        if !(1..=VOCABULARY_LIMIT).contains(&vocabulary.len()) {
            return Err(CompositionCompilationError::InvalidVocabularySize);
        }
        let mut plan = Self {
            vocabulary,
            nodes: [Node::default(); PREFIX_CAPACITY + 1],
            count: 1,
        };
        let mut direct_terminals = [0u16; VOCABULARY_LIMIT];
        for (i, terminal) in direct_terminals
            .iter_mut()
            .take(vocabulary.len())
            .enumerate()
        {
            let direct = 1u8 << i;
            *terminal = plan.extend(0, i)?;
            plan.nodes[*terminal as usize].terminal_direct |= direct;
        }
        for (i, &inner) in direct_terminals.iter().take(vocabulary.len()).enumerate() {
            for j in 0..vocabulary.len() {
                if vocabulary[i].length + vocabulary[j].length > MAX_PROGRAM_STEPS {
                    continue;
                }
                let pair = 1u64 << (VOCABULARY_LIMIT * i + j);
                let terminal = plan.extend(inner, j)?;
                plan.nodes[terminal as usize].terminal_pairs |= pair;
            }
        }
        plan.mark_required(0);
        Ok(plan)
    }

    pub(super) fn vocabulary(&self) -> &'a [CompositionProgram] {
        self.vocabulary
    }

    /// Number of distinct nonempty mathematical sequence prefixes.
    pub fn prefix_count(&self) -> usize {
        usize::from(self.count) - 1
    }

    /// Number of law evaluations for these survivor masks if no operation
    /// refuses. On a refused evaluation execution may stop earlier. Only
    /// evidence from this exact ordered vocabulary is meaningful here.
    pub fn active_evaluation_bound(&self, evidence: CompositionEvidence) -> usize {
        self.nodes[1..usize::from(self.count)]
            .iter()
            .filter(|node| node.active(evidence))
            .count()
    }

    fn operation(&self, key: u8) -> &Law {
        let key = usize::from(key);
        &self.vocabulary[key / MAX_PROGRAM_STEPS].steps()[key % MAX_PROGRAM_STEPS]
    }

    fn child(&mut self, parent: u16, operation: u8) -> Result<u16, CompositionCompilationError> {
        let first = self.nodes[parent as usize].first_child;
        let mut child = first;
        while child != 0 {
            let node = self.nodes[child as usize];
            if self.operation(node.operation) == self.operation(operation) {
                return Ok(child);
            }
            child = node.next_sibling;
        }
        let child = self.count;
        let node = self
            .nodes
            .get_mut(child as usize)
            .ok_or(CompositionCompilationError::Capacity)?;
        *node = Node {
            operation,
            next_sibling: first,
            ..Node::default()
        };
        self.nodes[parent as usize].first_child = child;
        self.count += 1;
        Ok(child)
    }

    fn extend(
        &mut self,
        mut parent: u16,
        program: usize,
    ) -> Result<u16, CompositionCompilationError> {
        for step in 0..self.vocabulary[program].length {
            let operation = (program * MAX_PROGRAM_STEPS + step) as u8;
            parent = self.child(parent, operation)?;
        }
        Ok(parent)
    }

    fn mark_required(&mut self, index: u16) -> (u8, u64) {
        let node = self.nodes[index as usize];
        let (mut direct, mut pairs) = (node.terminal_direct, node.terminal_pairs);
        let mut child = node.first_child;
        while child != 0 {
            let (child_direct, child_pairs) = self.mark_required(child);
            direct |= child_direct;
            pairs |= child_pairs;
            child = self.nodes[child as usize].next_sibling;
        }
        let node = &mut self.nodes[index as usize];
        node.required_direct = direct;
        node.required_pairs = pairs;
        (direct, pairs)
    }

    pub(super) fn visit(
        &self,
        input: Fraction,
        evidence: CompositionEvidence,
        mut visitor: impl FnMut(Position, Fraction),
    ) -> Result<(), Error> {
        self.visit_children(0, input, evidence, &mut visitor)
    }

    // A depth-first traversal needs only one exact rational value per path
    // depth (at most eight). Inactive descendants are never evaluated.
    fn visit_children(
        &self,
        parent: u16,
        input: Fraction,
        evidence: CompositionEvidence,
        visitor: &mut impl FnMut(Position, Fraction),
    ) -> Result<(), Error> {
        let mut child = self.nodes[parent as usize].first_child;
        while child != 0 {
            let node = self.nodes[child as usize];
            if node.active(evidence) {
                let value = self.operation(node.operation).evaluate_fraction(input)?;
                let mut direct = node.terminal_direct & evidence.direct_positions;
                while direct != 0 {
                    let bit = 1u8 << direct.trailing_zeros();
                    visitor(Position::Direct(bit), value);
                    direct &= !bit;
                }
                let mut pairs = node.terminal_pairs & evidence.composed_positions;
                while pairs != 0 {
                    let bit = 1u64 << pairs.trailing_zeros();
                    visitor(Position::Composed(bit), value);
                    pairs &= !bit;
                }
                self.visit_children(child, value, evidence, visitor)?;
            }
            child = node.next_sibling;
        }
        Ok(())
    }
}
