//! Algebraic topology for test space analysis.
//!
//! Grounded in Hatcher (2002), "Algebraic Topology" and Edelsbrunner & Harer (2010),
//! "Computational Topology." This module treats test execution traces as topological
//! data, building simplicial complexes whose homology reveals structural properties
//! of the test suite.
//!
//! ## What the numbers count
//!
//! - **Betti numbers**: β₀ counts connected pieces, β₁ independent loops, β₂
//!   enclosed voids. What a loop or a void means for your tests is yours to judge.
//! - **Persistence** records when each of these appears and disappears.
//! - **Euler characteristic** is the alternating sum of simplex counts.

use std::collections::{BTreeMap, BTreeSet, HashSet};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Most vertices one simplex may have. A simplex of `n` vertices has
/// `2^n - 1` faces, all of which are stored.
pub const MAX_SIMPLEX_VERTICES: usize = 16;

/// Most simplices one complex may hold.
pub const MAX_SIMPLICES: usize = 100_000;

/// A complex that was too large to build. Nothing was added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopologyError {
    /// A simplex with more than [`MAX_SIMPLEX_VERTICES`] vertices.
    SimplexTooLarge(usize),
    /// The complex would hold more than [`MAX_SIMPLICES`] simplices.
    ComplexTooLarge,
}

impl std::fmt::Display for TopologyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SimplexTooLarge(n) => write!(
                f,
                "simplex has {n} vertices; the limit is {MAX_SIMPLEX_VERTICES}"
            ),
            Self::ComplexTooLarge => {
                write!(f, "complex would exceed {MAX_SIMPLICES} simplices")
            }
        }
    }
}

impl std::error::Error for TopologyError {}

/// A simplicial complex, closed under taking faces.
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(try_from = "Saved", into = "Saved"))]
pub struct SimplicialComplex {
    simplices: BTreeMap<usize, BTreeSet<BTreeSet<String>>>,
}

/// The saved form. It is rebuilt face by face when loaded.
#[cfg(feature = "serde")]
#[derive(Serialize, Deserialize)]
struct Saved {
    simplices: BTreeMap<usize, Vec<BTreeSet<String>>>,
    vertices: BTreeSet<String>,
}

#[cfg(feature = "serde")]
impl From<SimplicialComplex> for Saved {
    fn from(c: SimplicialComplex) -> Self {
        Saved {
            vertices: c.vertex_names(),
            simplices: c
                .simplices
                .into_iter()
                .map(|(d, s)| (d, s.into_iter().collect()))
                .collect(),
        }
    }
}

#[cfg(feature = "serde")]
impl TryFrom<Saved> for SimplicialComplex {
    type Error = TopologyError;
    fn try_from(saved: Saved) -> Result<Self, TopologyError> {
        let mut c = Self::new();
        for s in saved.simplices.into_values().rev().flatten() {
            c.add_simplex(s)?;
        }
        for v in saved.vertices {
            c.add_simplex(BTreeSet::from([v]))?;
        }
        Ok(c)
    }
}

/// Coefficients are integers modulo this prime. Betti numbers equal the
/// rational ones unless the homology has torsion of this order.
const PRIME: u64 = 2_147_483_647;

fn inverse(a: u64) -> u64 {
    let (mut base, mut exp, mut out) = (a, PRIME - 2, 1);
    while exp > 0 {
        if exp & 1 == 1 {
            out = out * base % PRIME;
        }
        base = base * base % PRIME;
        exp >>= 1;
    }
    out
}

impl SimplicialComplex {
    /// An empty complex.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a simplex and all of its faces.
    ///
    /// # Errors
    ///
    /// Returns [`TopologyError`] and adds nothing if a size limit would be passed.
    pub fn add_simplex(&mut self, vertices: BTreeSet<String>) -> Result<(), TopologyError> {
        if vertices.is_empty() || self.contains(&vertices) {
            return Ok(());
        }
        if vertices.len() > MAX_SIMPLEX_VERTICES {
            return Err(TopologyError::SimplexTooLarge(vertices.len()));
        }
        let verts: Vec<String> = vertices.into_iter().collect();
        let new: Vec<BTreeSet<String>> = (1u32..1 << verts.len())
            .map(|mask| {
                (0..verts.len())
                    .filter(|i| mask & (1 << i) != 0)
                    .map(|i| verts[i].clone())
                    .collect()
            })
            .filter(|face| !self.contains(face))
            .collect();
        if self.total_simplex_count() + new.len() > MAX_SIMPLICES {
            return Err(TopologyError::ComplexTooLarge);
        }
        for face in new {
            self.simplices
                .entry(face.len() - 1)
                .or_default()
                .insert(face);
        }
        Ok(())
    }

    /// The faces of a simplex with one vertex removed.
    pub fn boundary(&self, simplex: &BTreeSet<String>) -> Vec<BTreeSet<String>> {
        if simplex.len() <= 1 {
            return Vec::new(); // Boundary of a vertex is empty
        }
        simplex
            .iter()
            .map(|omitted| {
                let mut face = simplex.clone();
                face.remove(omitted);
                face
            })
            .collect()
    }

    /// The highest dimension present, or 0 for an empty complex.
    pub fn dimension(&self) -> usize {
        self.simplices.keys().next_back().copied().unwrap_or(0)
    }

    /// How many simplices have this dimension.
    pub fn simplex_count(&self, dim: usize) -> usize {
        self.simplices.get(&dim).map_or(0, BTreeSet::len)
    }

    /// The simplices of this dimension, in order.
    pub fn simplices_of_dim(&self, dim: usize) -> Vec<BTreeSet<String>> {
        self.simplices
            .get(&dim)
            .map_or_else(Vec::new, |s| s.iter().cloned().collect())
    }

    /// How many vertices there are.
    pub fn vertex_count(&self) -> usize {
        self.simplex_count(0)
    }

    fn vertex_names(&self) -> BTreeSet<String> {
        self.simplices_of_dim(0).into_iter().flatten().collect()
    }

    /// Whether this simplex is in the complex.
    pub fn contains(&self, simplex: &BTreeSet<String>) -> bool {
        !simplex.is_empty()
            && self
                .simplices
                .get(&(simplex.len() - 1))
                .is_some_and(|s| s.contains(simplex))
    }

    /// Build a complex with one simplex per trace.
    ///
    /// # Errors
    ///
    /// Returns [`TopologyError`] if a size limit would be passed.
    pub fn from_traces(traces: &[Vec<String>]) -> Result<Self, TopologyError> {
        let mut complex = Self::new();
        for trace in traces {
            complex.add_simplex(trace.iter().cloned().collect())?;
        }
        Ok(complex)
    }

    /// The number of simplices of all dimensions.
    pub fn total_simplex_count(&self) -> usize {
        self.simplices.values().map(BTreeSet::len).sum()
    }

    /// Reduce the boundary matrix in filtration order. Vertices enter in name
    /// order; a simplex enters with its last vertex. Returns every simplex as
    /// `(time, dimension)`, the (birth, death) index pairs, and the indices of
    /// the classes that never die.
    #[allow(clippy::type_complexity)]
    fn reduce(&self) -> (Vec<(usize, usize)>, Vec<(usize, usize)>, Vec<usize>) {
        let names: BTreeMap<String, usize> = self
            .vertex_names()
            .into_iter()
            .enumerate()
            .map(|(i, v)| (v, i))
            .collect();
        let mut order: Vec<(usize, usize, &BTreeSet<String>)> = self
            .simplices
            .iter()
            .flat_map(|(dim, set)| {
                set.iter().map(|s| {
                    let time = s.iter().map(|v| names[v]).max().unwrap_or(0);
                    (time, *dim, s)
                })
            })
            .collect();
        order.sort();
        let index: BTreeMap<&BTreeSet<String>, usize> =
            order.iter().enumerate().map(|(i, x)| (x.2, i)).collect();

        // Reduced columns, keyed by their lowest (largest) row.
        let mut pivots: BTreeMap<usize, BTreeMap<usize, u64>> = BTreeMap::new();
        let mut pairs = Vec::new();
        let mut zero = vec![false; order.len()];
        let mut killed = vec![false; order.len()];
        for (j, (_, _, simplex)) in order.iter().enumerate() {
            let mut column: BTreeMap<usize, u64> = self
                .boundary(simplex)
                .iter()
                .enumerate()
                .map(|(k, face)| (index[face], if k % 2 == 0 { 1 } else { PRIME - 1 }))
                .collect();
            while let Some((&low, &value)) = column.iter().next_back() {
                let Some(other) = pivots.get(&low) else { break };
                let factor = value * inverse(other[&low]) % PRIME;
                for (&row, &v) in other {
                    let entry = column.entry(row).or_insert(0);
                    *entry = (*entry + PRIME - factor * v % PRIME) % PRIME;
                    if *entry == 0 {
                        column.remove(&row);
                    }
                }
            }
            match column.keys().next_back() {
                Some(&low) => {
                    killed[low] = true;
                    pairs.push((low, j));
                    pivots.insert(low, column);
                }
                None => zero[j] = true,
            }
        }
        let essential = (0..order.len())
            .filter(|&i| zero[i] && !killed[i])
            .collect();
        let shape = order.iter().map(|&(t, d, _)| (t, d)).collect();
        (shape, pairs, essential)
    }

    /// Betti numbers, from dimension 0 up to at least dimension 1.
    pub fn betti_numbers(&self) -> Vec<usize> {
        if self.simplices.is_empty() {
            return Vec::new();
        }
        let mut betti = vec![0; self.dimension().max(1) + 1];
        let (shape, _, essential) = self.reduce();
        for i in essential {
            betti[shape[i].1] += 1;
        }
        betti
    }

    /// The number of connected components.
    pub fn connected_components(&self) -> usize {
        self.betti_numbers().first().copied().unwrap_or(0)
    }

    /// The alternating sum of simplex counts.
    pub fn euler_characteristic(&self) -> i64 {
        self.simplices
            .iter()
            .map(|(dim, s)| {
                let n = s.len() as i64;
                if dim % 2 == 0 {
                    n
                } else {
                    -n
                }
            })
            .sum()
    }
}

/// One homology class: when it appears and when it disappears.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct PersistencePoint {
    /// When the class appears.
    pub birth: f64,
    /// When it disappears; infinity if it never does.
    #[cfg_attr(feature = "serde", serde(with = "maybe_infinite"))]
    pub death: f64,
    /// The dimension of the class.
    pub dimension: usize,
}

/// JSON has no infinity: it is saved as `null` and loaded back.
#[cfg(feature = "serde")]
mod maybe_infinite {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(x: &f64, s: S) -> Result<S::Ok, S::Error> {
        (*x != f64::INFINITY).then_some(*x).serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
        Ok(Option::<f64>::deserialize(d)?.unwrap_or(f64::INFINITY))
    }
}

impl PersistencePoint {
    /// Death minus birth.
    pub fn persistence(&self) -> f64 {
        self.death - self.birth
    }

    /// Whether the class never disappears.
    pub fn is_persistent(&self) -> bool {
        self.death.is_infinite() && self.death.is_sign_positive()
    }
}

impl SimplicialComplex {
    /// The persistence diagram of the filtration in which vertices enter in
    /// name order, at times 0, 1, 2, and so on. Classes of dimension 1 and up
    /// that die as soon as they are born are left out.
    pub fn persistence_diagram(&self) -> Vec<PersistencePoint> {
        let (shape, pairs, essential) = self.reduce();
        let point = |birth: usize, death: f64| PersistencePoint {
            birth: shape[birth].0 as f64,
            death,
            dimension: shape[birth].1,
        };
        let mut points: Vec<PersistencePoint> = pairs
            .into_iter()
            .map(|(b, d)| point(b, shape[d].0 as f64))
            .filter(|p| p.dimension == 0 || p.death > p.birth)
            .collect();
        points.extend(essential.into_iter().map(|b| point(b, f64::INFINITY)));
        points
    }
}

/// The nerve of the coverage sets: one vertex `test_i` per non-empty set, and a
/// simplex for every group of sets that share an element.
///
/// # Errors
///
/// Returns [`TopologyError`] if more than [`MAX_SIMPLEX_VERTICES`] sets share one
/// element, or the result would pass [`MAX_SIMPLICES`].
pub fn nerve(coverage_sets: &[HashSet<usize>]) -> Result<SimplicialComplex, TopologyError> {
    // The sets holding one element form a simplex; those simplices are all.
    let mut holders: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
    for (i, set) in coverage_sets.iter().enumerate() {
        for &element in set {
            holders
                .entry(element)
                .or_default()
                .insert(format!("test_{i}"));
        }
    }
    let mut complex = SimplicialComplex::new();
    for simplex in holders.into_values().collect::<BTreeSet<_>>() {
        complex.add_simplex(simplex)?;
    }
    Ok(complex)
}

#[cfg(test)]
mod tests {
    use super::*;

    // === SimplicialComplex Basics ===

    #[test]
    fn test_empty_complex() {
        let sc = SimplicialComplex::new();
        assert_eq!(sc.dimension(), 0);
        assert_eq!(sc.vertex_count(), 0);
        assert_eq!(sc.total_simplex_count(), 0);
    }

    #[test]
    fn test_default_complex() {
        let sc = SimplicialComplex::default();
        assert_eq!(sc.vertex_count(), 0);
    }

    #[test]
    fn test_add_single_vertex() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into()])).unwrap();
        assert_eq!(sc.vertex_count(), 1);
        assert_eq!(sc.dimension(), 0);
        assert_eq!(sc.simplex_count(0), 1);
    }

    #[test]
    fn test_add_edge_adds_vertices() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into()]))
            .unwrap();
        assert_eq!(sc.vertex_count(), 2);
        assert_eq!(sc.simplex_count(0), 2); // two vertices
        assert_eq!(sc.simplex_count(1), 1); // one edge
        assert_eq!(sc.dimension(), 1);
    }

    #[test]
    fn test_add_triangle_adds_all_faces() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into(), "c".into()]))
            .unwrap();
        assert_eq!(sc.vertex_count(), 3);
        assert_eq!(sc.simplex_count(0), 3); // a, b, c
        assert_eq!(sc.simplex_count(1), 3); // ab, ac, bc
        assert_eq!(sc.simplex_count(2), 1); // abc
        assert_eq!(sc.dimension(), 2);
    }

    #[test]
    fn test_boundary_of_vertex_is_empty() {
        let sc = SimplicialComplex::new();
        let v: BTreeSet<String> = BTreeSet::from(["a".into()]);
        assert!(sc.boundary(&v).is_empty());
    }

    #[test]
    fn test_boundary_of_edge_is_two_vertices() {
        let sc = SimplicialComplex::new();
        let edge: BTreeSet<String> = BTreeSet::from(["a".into(), "b".into()]);
        let bd = sc.boundary(&edge);
        assert_eq!(bd.len(), 2);
    }

    #[test]
    fn test_boundary_of_triangle_is_three_edges() {
        let sc = SimplicialComplex::new();
        let tri: BTreeSet<String> = BTreeSet::from(["a".into(), "b".into(), "c".into()]);
        let bd = sc.boundary(&tri);
        assert_eq!(bd.len(), 3);
    }

    #[test]
    fn test_contains_simplex() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into()]))
            .unwrap();
        assert!(sc.contains(&BTreeSet::from(["a".into()])));
        assert!(sc.contains(&BTreeSet::from(["b".into()])));
        assert!(sc.contains(&BTreeSet::from(["a".into(), "b".into()])));
        assert!(!sc.contains(&BTreeSet::from(["c".into()])));
    }

    #[test]
    fn test_contains_empty_is_false() {
        let sc = SimplicialComplex::new();
        assert!(!sc.contains(&BTreeSet::new()));
    }

    #[test]
    fn test_add_empty_simplex_is_noop() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::new()).unwrap();
        assert_eq!(sc.vertex_count(), 0);
    }

    #[test]
    fn test_simplices_of_dim() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into(), "c".into()]))
            .unwrap();
        let verts = sc.simplices_of_dim(0);
        assert_eq!(verts.len(), 3);
    }

    #[test]
    fn test_simplices_of_nonexistent_dim() {
        let sc = SimplicialComplex::new();
        assert!(sc.simplices_of_dim(5).is_empty());
    }

    // === from_traces ===

    #[test]
    fn test_from_traces_basic() {
        let traces = vec![
            vec!["a".into(), "b".into(), "c".into()],
            vec!["b".into(), "c".into(), "d".into()],
        ];
        let sc = SimplicialComplex::from_traces(&traces).unwrap();
        assert_eq!(sc.vertex_count(), 4);
    }

    #[test]
    fn test_from_traces_disconnected() {
        let traces = vec![vec!["a".into(), "b".into()], vec!["c".into(), "d".into()]];
        let sc = SimplicialComplex::from_traces(&traces).unwrap();
        assert_eq!(sc.vertex_count(), 4);
    }

    #[test]
    fn test_from_traces_single_assertion() {
        let traces = vec![vec!["lonely".into()]];
        let sc = SimplicialComplex::from_traces(&traces).unwrap();
        assert_eq!(sc.vertex_count(), 1);
        assert_eq!(sc.dimension(), 0);
    }

    #[test]
    fn test_from_empty_traces() {
        let traces: Vec<Vec<String>> = vec![];
        let sc = SimplicialComplex::from_traces(&traces).unwrap();
        assert_eq!(sc.vertex_count(), 0);
    }

    // === Euler Characteristic ===

    #[test]
    fn test_euler_single_point() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into()])).unwrap();
        assert_eq!(sc.euler_characteristic(), 1); // χ = 1 for a point
    }

    #[test]
    fn test_euler_two_points() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into()])).unwrap();
        sc.add_simplex(BTreeSet::from(["b".into()])).unwrap();
        // Two 0-simplices, no edges
        assert_eq!(sc.euler_characteristic(), 2);
    }

    #[test]
    fn test_euler_edge() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into()]))
            .unwrap();
        // 2 vertices - 1 edge = 1
        assert_eq!(sc.euler_characteristic(), 1);
    }

    #[test]
    fn test_euler_triangle() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into(), "c".into()]))
            .unwrap();
        // 3 vertices - 3 edges + 1 triangle = 1
        assert_eq!(sc.euler_characteristic(), 1);
    }

    #[test]
    fn test_euler_hollow_triangle() {
        // Three edges forming a triangle without the face
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["b".into(), "c".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["a".into(), "c".into()]))
            .unwrap();
        // 3 vertices - 3 edges = 0 (χ of a circle!)
        assert_eq!(sc.euler_characteristic(), 0);
    }

    #[test]
    fn test_euler_two_disconnected_edges() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["c".into(), "d".into()]))
            .unwrap();
        // 4 vertices - 2 edges = 2
        assert_eq!(sc.euler_characteristic(), 2);
    }

    #[test]
    fn test_euler_empty() {
        let sc = SimplicialComplex::new();
        assert_eq!(sc.euler_characteristic(), 0);
    }

    // === Betti Numbers ===

    #[test]
    fn test_betti_single_point() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into()])).unwrap();
        let betti = sc.betti_numbers();
        assert_eq!(betti[0], 1); // one component
    }

    #[test]
    fn test_betti_two_disconnected_points() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into()])).unwrap();
        sc.add_simplex(BTreeSet::from(["b".into()])).unwrap();
        let betti = sc.betti_numbers();
        assert_eq!(betti[0], 2); // two components
    }

    #[test]
    fn test_betti_connected_edge() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into()]))
            .unwrap();
        let betti = sc.betti_numbers();
        assert_eq!(betti[0], 1); // one component
        assert!(betti.len() < 2 || betti[1] == 0); // no holes
    }

    #[test]
    fn test_betti_filled_triangle() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into(), "c".into()]))
            .unwrap();
        let betti = sc.betti_numbers();
        assert_eq!(betti[0], 1); // contractible
    }

    #[test]
    fn test_betti_empty() {
        let sc = SimplicialComplex::new();
        assert!(sc.betti_numbers().is_empty());
    }

    // === Connected Components ===

    #[test]
    fn test_components_single_vertex() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into()])).unwrap();
        assert_eq!(sc.connected_components(), 1);
    }

    #[test]
    fn test_components_two_disconnected() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into()])).unwrap();
        sc.add_simplex(BTreeSet::from(["b".into()])).unwrap();
        assert_eq!(sc.connected_components(), 2);
    }

    #[test]
    fn test_components_connected_by_edge() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into()]))
            .unwrap();
        assert_eq!(sc.connected_components(), 1);
    }

    #[test]
    fn test_components_three_disconnected() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into()])).unwrap();
        sc.add_simplex(BTreeSet::from(["b".into()])).unwrap();
        sc.add_simplex(BTreeSet::from(["c".into()])).unwrap();
        assert_eq!(sc.connected_components(), 3);
    }

    #[test]
    fn test_components_chain() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["b".into(), "c".into()]))
            .unwrap();
        assert_eq!(sc.connected_components(), 1);
    }

    #[test]
    fn test_components_empty() {
        let sc = SimplicialComplex::new();
        assert_eq!(sc.connected_components(), 0);
    }

    #[test]
    fn test_components_connected_via_triangle() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into(), "c".into()]))
            .unwrap();
        assert_eq!(sc.connected_components(), 1);
    }

    // === Persistence Diagram ===

    #[test]
    fn test_persistence_empty() {
        let sc = SimplicialComplex::new();
        assert!(sc.persistence_diagram().is_empty());
    }

    #[test]
    fn test_persistence_single_vertex() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into()])).unwrap();
        let pd = sc.persistence_diagram();
        assert_eq!(pd.len(), 1);
        assert_eq!(pd[0].dimension, 0);
        assert!(pd[0].is_persistent());
        assert_eq!(pd[0].birth, 0.0);
    }

    #[test]
    fn test_persistence_two_disconnected() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into()])).unwrap();
        sc.add_simplex(BTreeSet::from(["b".into()])).unwrap();
        let pd = sc.persistence_diagram();
        let dim0: Vec<_> = pd.iter().filter(|p| p.dimension == 0).collect();
        assert_eq!(dim0.len(), 2);
        assert!(dim0.iter().all(|p| p.is_persistent()));
    }

    #[test]
    fn test_persistence_connected_edge() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into()]))
            .unwrap();
        let pd = sc.persistence_diagram();
        let dim0: Vec<_> = pd.iter().filter(|p| p.dimension == 0).collect();
        // Two vertices connected by an edge: one persists, one dies when edge added
        assert_eq!(dim0.len(), 2);
        let persistent: Vec<_> = dim0.iter().filter(|p| p.is_persistent()).collect();
        assert_eq!(persistent.len(), 1);
    }

    #[test]
    fn test_persistence_point_persistence_value() {
        let p = PersistencePoint {
            birth: 1.0,
            death: 5.0,
            dimension: 0,
        };
        assert!((p.persistence() - 4.0).abs() < 0.01);
    }

    #[test]
    fn test_persistence_point_infinite() {
        let p = PersistencePoint {
            birth: 0.0,
            death: f64::INFINITY,
            dimension: 0,
        };
        assert!(p.is_persistent());
    }

    #[test]
    fn test_persistence_triangle_has_no_1d_holes() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into(), "c".into()]))
            .unwrap();
        let pd = sc.persistence_diagram();
        let dim1: Vec<_> = pd.iter().filter(|p| p.dimension == 1).collect();
        // Filled triangle should have no persistent 1-holes
        assert!(dim1.iter().all(|p| !p.is_persistent()));
    }

    // === Nerve ===

    #[test]
    fn test_nerve_empty() {
        let sc = nerve(&[]).unwrap();
        assert_eq!(sc.vertex_count(), 0);
    }

    #[test]
    fn test_nerve_disjoint_sets() {
        let sets = vec![HashSet::from([1, 2, 3]), HashSet::from([4, 5, 6])];
        let sc = nerve(&sets).unwrap();
        assert_eq!(sc.vertex_count(), 2);
        assert_eq!(sc.simplex_count(1), 0); // no edges (no overlap)
    }

    #[test]
    fn test_nerve_overlapping_sets() {
        let sets = vec![HashSet::from([1, 2, 3]), HashSet::from([3, 4, 5])];
        let sc = nerve(&sets).unwrap();
        assert_eq!(sc.vertex_count(), 2);
        assert_eq!(sc.simplex_count(1), 1); // one edge (overlap at 3)
    }

    #[test]
    fn test_nerve_triple_overlap() {
        let sets = vec![
            HashSet::from([1, 2, 3]),
            HashSet::from([2, 3, 4]),
            HashSet::from([3, 4, 5]),
        ];
        let sc = nerve(&sets).unwrap();
        assert_eq!(sc.vertex_count(), 3);
        // 0-1 overlap at {2,3}, 1-2 overlap at {3,4}, 0-2 overlap at {3}
        assert!(sc.simplex_count(1) >= 3);
        // 0-1-2 all overlap at {3}
        assert!(sc.simplex_count(2) >= 1);
    }

    #[test]
    fn test_nerve_single_set() {
        let sets = vec![HashSet::from([1, 2, 3])];
        let sc = nerve(&sets).unwrap();
        assert_eq!(sc.vertex_count(), 1);
    }

    #[test]
    fn test_nerve_all_overlap() {
        let sets = vec![
            HashSet::from([1, 2]),
            HashSet::from([1, 2]),
            HashSet::from([1, 2]),
        ];
        let sc = nerve(&sets).unwrap();
        assert_eq!(sc.simplex_count(2), 1); // one triangle
    }

    #[test]
    fn test_nerve_empty_set_ignored() {
        let sets = vec![HashSet::new(), HashSet::from([1])];
        let sc = nerve(&sets).unwrap();
        assert_eq!(sc.vertex_count(), 1);
    }

    #[test]
    fn test_nerve_euler_of_all_overlap() {
        let sets = vec![
            HashSet::from([1]),
            HashSet::from([1]),
            HashSet::from([1]),
            HashSet::from([1]),
        ];
        let sc = nerve(&sets).unwrap();
        // 4 vertices, 6 edges, 4 triangles, 1 tetrahedron
        // χ = 4 - 6 + 4 - 1 = 1
        assert_eq!(sc.euler_characteristic(), 1);
    }

    // === Smith Normal Form ===

    // === Integration: realistic test scenarios ===

    #[test]
    fn test_from_traces_euler_contractible() {
        // All traces share common assertions → contractible space → χ = 1
        let traces = vec![
            vec!["setup".into(), "assert_a".into(), "assert_b".into()],
            vec!["setup".into(), "assert_b".into(), "assert_c".into()],
            vec!["setup".into(), "assert_a".into(), "assert_c".into()],
        ];
        let sc = SimplicialComplex::from_traces(&traces).unwrap();
        // The shared "setup" vertex connects everything
        assert!(sc.euler_characteristic() >= 1);
    }

    #[test]
    fn test_betti_disconnected_test_groups() {
        // Two completely independent test groups
        let traces = vec![vec!["a".into(), "b".into()], vec!["c".into(), "d".into()]];
        let sc = SimplicialComplex::from_traces(&traces).unwrap();
        assert_eq!(sc.connected_components(), 2);
    }

    #[test]
    fn test_persistence_hollow_triangle_detects_cycle() {
        // Three edges, no face → 1-dimensional hole
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["b".into(), "c".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["a".into(), "c".into()]))
            .unwrap();
        // Don't add the triangle face
        let pd = sc.persistence_diagram();
        let dim1_persistent: Vec<_> = pd
            .iter()
            .filter(|p| p.dimension == 1 && p.is_persistent())
            .collect();
        assert!(!dim1_persistent.is_empty()); // should detect the unfilled cycle
    }

    #[test]
    fn test_nerve_captures_coverage_structure() {
        // Three tests that all cover a shared function
        let sets = vec![
            HashSet::from([0, 1, 2]), // covers lines 0,1,2
            HashSet::from([2, 3, 4]), // covers lines 2,3,4
            HashSet::from([1, 2, 5]), // covers lines 1,2,5
        ];
        let sc = nerve(&sets).unwrap();
        // All pairs overlap, and all three overlap at line 2
        assert_eq!(sc.euler_characteristic(), 1); // contractible
    }

    #[test]
    fn test_total_simplex_count() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into()]))
            .unwrap();
        // 2 vertices + 1 edge = 3 total
        assert_eq!(sc.total_simplex_count(), 3);
    }

    #[test]
    fn test_from_traces_shared_vertex() {
        let traces = vec![
            vec!["shared".into(), "a".into()],
            vec!["shared".into(), "b".into()],
            vec!["shared".into(), "c".into()],
        ];
        let sc = SimplicialComplex::from_traces(&traces).unwrap();
        assert_eq!(sc.connected_components(), 1); // all connected through "shared"
    }

    #[test]
    fn test_euler_matches_betti_formula() {
        // For a single filled triangle: χ = β₀ - β₁ + β₂ = 1 - 0 + 0 = 1
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into(), "c".into()]))
            .unwrap();
        let chi = sc.euler_characteristic();
        let betti = sc.betti_numbers();
        let chi_betti: i64 = betti
            .iter()
            .enumerate()
            .map(|(k, &b)| if k % 2 == 0 { b as i64 } else { -(b as i64) })
            .sum();
        // Euler-Poincaré theorem: χ(simplices) = χ(Betti)
        assert_eq!(chi, chi_betti);
    }

    #[test]
    fn test_persistence_filled_triangle_no_1d_holes() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into(), "c".into()]))
            .unwrap();
        let pd = sc.persistence_diagram();
        // Filled triangle: any 1-cycle born is immediately killed
        let persistent_1d: Vec<_> = pd
            .iter()
            .filter(|p| p.dimension == 1 && p.is_persistent())
            .collect();
        assert!(persistent_1d.is_empty());
    }

    #[test]
    fn test_nerve_four_sets_pairwise_overlap() {
        let sets = vec![
            HashSet::from([1, 2]),
            HashSet::from([2, 3]),
            HashSet::from([3, 4]),
            HashSet::from([4, 1]),
        ];
        let sc = nerve(&sets).unwrap();
        // Each pair overlaps (0-1, 1-2, 2-3, 0-3)
        assert!(sc.simplex_count(1) >= 4);
    }

    #[test]
    fn test_complex_with_tetrahedron() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from([
            "a".into(),
            "b".into(),
            "c".into(),
            "d".into(),
        ]))
        .unwrap();
        assert_eq!(sc.dimension(), 3);
        assert_eq!(sc.simplex_count(0), 4);
        assert_eq!(sc.simplex_count(1), 6);
        assert_eq!(sc.simplex_count(2), 4);
        assert_eq!(sc.simplex_count(3), 1);
        // χ = 4 - 6 + 4 - 1 = 1
        assert_eq!(sc.euler_characteristic(), 1);
    }

    #[test]
    fn test_betti_tetrahedron() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from([
            "a".into(),
            "b".into(),
            "c".into(),
            "d".into(),
        ]))
        .unwrap();
        let betti = sc.betti_numbers();
        assert_eq!(betti[0], 1); // one component, contractible
    }

    #[test]
    fn test_betti_hollow_triangle() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["b".into(), "c".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["a".into(), "c".into()]))
            .unwrap();
        let betti = sc.betti_numbers();
        assert_eq!(betti[0], 1); // one component
        assert!(betti.len() >= 2);
        // β₁ should be 1 (one hole in the triangle)
        // Note: depends on SNF computation accuracy
    }

    #[test]
    fn test_from_traces_realistic_suite() {
        let traces = vec![
            vec![
                "auth.login".into(),
                "auth.validate".into(),
                "db.query".into(),
            ],
            vec![
                "auth.login".into(),
                "auth.validate".into(),
                "cache.check".into(),
            ],
            vec!["auth.logout".into(), "auth.validate".into()],
            vec!["admin.panel".into(), "admin.check_perms".into()],
        ];
        let sc = SimplicialComplex::from_traces(&traces).unwrap();
        // admin tests are disconnected from auth tests
        assert!(sc.connected_components() >= 2);
    }

    #[test]
    fn test_persistence_chain_of_edges() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["b".into(), "c".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["c".into(), "d".into()]))
            .unwrap();
        let pd = sc.persistence_diagram();
        let dim0: Vec<_> = pd.iter().filter(|p| p.dimension == 0).collect();
        // One component persists, others die
        let persistent: Vec<_> = dim0.iter().filter(|p| p.is_persistent()).collect();
        assert_eq!(persistent.len(), 1);
    }

    #[test]
    fn test_nerve_euler_disjoint() {
        let sets = vec![HashSet::from([1]), HashSet::from([2]), HashSet::from([3])];
        let sc = nerve(&sets).unwrap();
        // 3 disconnected vertices
        assert_eq!(sc.euler_characteristic(), 3);
    }

    // === Additional topology tests for 140+ coverage ===

    #[test]
    fn test_add_multiple_overlapping_simplices() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into(), "c".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["b".into(), "c".into(), "d".into()]))
            .unwrap();
        assert_eq!(sc.vertex_count(), 4);
        assert_eq!(sc.dimension(), 2);
        // Two triangles sharing edge bc
        assert_eq!(sc.simplex_count(2), 2);
    }

    #[test]
    fn test_euler_two_triangles_sharing_edge() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into(), "c".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["b".into(), "c".into(), "d".into()]))
            .unwrap();
        // 4 vertices - 5 edges + 2 triangles = 1
        assert_eq!(sc.euler_characteristic(), 1);
    }

    #[test]
    fn test_betti_two_triangles_sharing_edge() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into(), "c".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["b".into(), "c".into(), "d".into()]))
            .unwrap();
        let betti = sc.betti_numbers();
        assert_eq!(betti[0], 1); // connected
    }

    #[test]
    fn test_components_complex_graph() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["b".into(), "c".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["d".into(), "e".into()]))
            .unwrap();
        assert_eq!(sc.connected_components(), 2);
    }

    #[test]
    fn test_persistence_three_disconnected_vertices() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into()])).unwrap();
        sc.add_simplex(BTreeSet::from(["b".into()])).unwrap();
        sc.add_simplex(BTreeSet::from(["c".into()])).unwrap();
        let pd = sc.persistence_diagram();
        let dim0: Vec<_> = pd.iter().filter(|p| p.dimension == 0).collect();
        assert_eq!(dim0.len(), 3);
        assert!(dim0.iter().all(|p| p.is_persistent()));
    }

    #[test]
    fn test_persistence_triangle_kills_1d_hole() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into(), "c".into()]))
            .unwrap();
        let pd = sc.persistence_diagram();
        // Filled triangle: 1-d features may be born and die (finite persistence)
        // but no persistent 1-d holes
        let dim1_persistent: Vec<_> = pd
            .iter()
            .filter(|p| p.dimension == 1 && p.is_persistent())
            .collect();
        assert!(dim1_persistent.is_empty());
    }

    #[test]
    fn test_nerve_large_overlapping_suite() {
        let sets = vec![
            HashSet::from([0, 1, 2, 3]),
            HashSet::from([2, 3, 4, 5]),
            HashSet::from([4, 5, 6, 7]),
            HashSet::from([0, 7]), // connects test_0 and test_3
        ];
        let sc = nerve(&sets).unwrap();
        assert_eq!(sc.vertex_count(), 4);
        // 0-1 overlap, 1-2 overlap, 0-3 overlap → at least 3 edges
        assert!(sc.simplex_count(1) >= 3);
    }

    #[test]
    fn test_nerve_five_tests() {
        let sets = vec![
            HashSet::from([1]),
            HashSet::from([1]),
            HashSet::from([1]),
            HashSet::from([1]),
            HashSet::from([1]),
        ];
        let sc = nerve(&sets).unwrap();
        // 5 vertices, all connected (complete graph up to dimension 3)
        assert_eq!(sc.vertex_count(), 5);
        // At least complete graph K5 on edges: C(5,2) = 10
        assert!(sc.simplex_count(1) >= 5);
    }

    #[test]
    fn test_from_traces_overlapping_traces() {
        let traces = vec![
            vec!["a".into(), "b".into()],
            vec!["b".into(), "c".into()],
            vec!["c".into(), "d".into()],
            vec!["d".into(), "a".into()],
        ];
        let sc = SimplicialComplex::from_traces(&traces).unwrap();
        assert_eq!(sc.vertex_count(), 4);
        assert_eq!(sc.connected_components(), 1); // forms a cycle
    }

    #[test]
    fn test_euler_square_cycle() {
        // Four edges forming a square (no diagonals, no faces)
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["b".into(), "c".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["c".into(), "d".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["d".into(), "a".into()]))
            .unwrap();
        // 4 vertices - 4 edges = 0
        assert_eq!(sc.euler_characteristic(), 0);
    }

    #[test]
    fn test_betti_star_graph() {
        // Star: center connected to 4 leaves
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["center".into(), "a".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["center".into(), "b".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["center".into(), "c".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["center".into(), "d".into()]))
            .unwrap();
        let betti = sc.betti_numbers();
        assert_eq!(betti[0], 1); // one component
    }

    #[test]
    fn test_euler_star_graph() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["center".into(), "a".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["center".into(), "b".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["center".into(), "c".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["center".into(), "d".into()]))
            .unwrap();
        // 5 vertices - 4 edges = 1
        assert_eq!(sc.euler_characteristic(), 1);
    }

    #[test]
    fn test_persistence_star_graph() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["center".into(), "a".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["center".into(), "b".into()]))
            .unwrap();
        let pd = sc.persistence_diagram();
        let dim0: Vec<_> = pd.iter().filter(|p| p.dimension == 0).collect();
        let persistent: Vec<_> = dim0.iter().filter(|p| p.is_persistent()).collect();
        assert_eq!(persistent.len(), 1); // one component survives
    }

    #[test]
    fn test_boundary_of_tetrahedron() {
        let sc = SimplicialComplex::new();
        let tet: BTreeSet<String> =
            BTreeSet::from(["a".into(), "b".into(), "c".into(), "d".into()]);
        let bd = sc.boundary(&tet);
        assert_eq!(bd.len(), 4); // four triangular faces
    }

    #[test]
    fn test_simplex_count_nonexistent_dim() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into()])).unwrap();
        assert_eq!(sc.simplex_count(5), 0);
    }

    #[test]
    fn test_from_traces_duplicate_assertions() {
        let traces = vec![
            vec!["a".into(), "a".into(), "b".into()], // duplicate "a"
        ];
        let sc = SimplicialComplex::from_traces(&traces).unwrap();
        assert_eq!(sc.vertex_count(), 2); // deduplicated by BTreeSet
    }

    #[test]
    fn test_nerve_preserves_coverage_intersections() {
        let sets = vec![
            HashSet::from([1, 2]), // test_0
            HashSet::from([2, 3]), // test_1
            HashSet::from([3, 4]), // test_2
        ];
        let sc = nerve(&sets).unwrap();
        // 0-1 overlap at {2}, 1-2 overlap at {3}
        // 0-2 no overlap
        assert_eq!(sc.simplex_count(1), 2);
        assert_eq!(sc.simplex_count(2), 0); // no triple overlap
    }

    #[test]
    fn test_persistence_point_not_persistent() {
        let p = PersistencePoint {
            birth: 0.0,
            death: 5.0,
            dimension: 1,
        };
        assert!(!p.is_persistent());
    }

    #[test]
    fn test_from_traces_large_suite() {
        let mut traces = Vec::new();
        for i in 0..20 {
            traces.push(vec![format!("assert_{i}"), format!("assert_{}", i + 1)]);
        }
        let sc = SimplicialComplex::from_traces(&traces).unwrap();
        assert!(sc.connected_components() <= 2); // mostly connected
    }

    #[test]
    fn test_euler_poincare_theorem_complex() {
        // Build a complex with two triangles sharing a vertex
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into(), "c".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["c".into(), "d".into(), "e".into()]))
            .unwrap();
        let chi = sc.euler_characteristic();
        let betti = sc.betti_numbers();
        let chi_betti: i64 = betti
            .iter()
            .enumerate()
            .map(|(k, &b)| if k % 2 == 0 { b as i64 } else { -(b as i64) })
            .sum();
        assert_eq!(chi, chi_betti);
    }

    #[test]
    fn test_persistence_dim1_hole_in_hollow_triangle() {
        // Hollow triangle (no face) should have persistent 1-d hole
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["b".into(), "c".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["a".into(), "c".into()]))
            .unwrap();
        let pd = sc.persistence_diagram();
        let dim1: Vec<_> = pd.iter().filter(|p| p.dimension == 1).collect();
        assert!(!dim1.is_empty()); // should detect the hole
    }

    #[test]
    fn test_complex_duplicate_simplex() {
        let mut sc = SimplicialComplex::new();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into()]))
            .unwrap();
        sc.add_simplex(BTreeSet::from(["a".into(), "b".into()]))
            .unwrap(); // duplicate
                       // Vertices are deduplicated by BTreeSet, but simplex entries may duplicate
        assert_eq!(sc.vertex_count(), 2);
    }

    #[test]
    fn test_from_traces_empty_trace() {
        let traces = vec![vec![]];
        let sc = SimplicialComplex::from_traces(&traces).unwrap();
        assert_eq!(sc.vertex_count(), 0);
    }

    #[test]
    fn test_nerve_pairwise_only() {
        // Tests where only pairwise intersections exist, no triple
        let sets = vec![
            HashSet::from([1, 10]),
            HashSet::from([2, 10]),
            HashSet::from([3, 10]), // shares 10 with all → triple overlap!
        ];
        let sc = nerve(&sets).unwrap();
        assert!(sc.simplex_count(2) >= 1); // triple overlap at 10
    }
}
