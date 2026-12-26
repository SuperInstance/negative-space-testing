#![allow(clippy::needless_range_loop)]
use negative_space_testing::topology::{nerve, SimplicialComplex};
use negative_space_testing::{
    CathedralProbe, ConservationChecker, CracklePhase, NegativeTest, SpaceMap,
};
use std::collections::{BTreeSet, HashSet};

fn rng(s: &mut u64) -> u64 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    *s
}

/// Plain dense elimination over another prime, on all subsets of `n` vertices.
fn slow_betti(faces: &[u32], n: u32) -> Vec<usize> {
    const P: i64 = 10_007;
    let of = |k: u32| -> Vec<u32> {
        faces
            .iter()
            .copied()
            .filter(|f| f.count_ones() == k + 1)
            .collect()
    };
    let rank = |k: u32| -> usize {
        if k == 0 {
            return 0;
        }
        let (rows, cols) = (of(k - 1), of(k));
        let mut m = vec![vec![0i64; cols.len()]; rows.len()];
        for (c, f) in cols.iter().enumerate() {
            let mut sign = 1;
            for v in 0..n {
                if f & (1 << v) != 0 {
                    let r = rows.iter().position(|x| *x == f & !(1 << v)).unwrap();
                    m[r][c] = sign;
                    sign = -sign;
                }
            }
        }
        let mut rank = 0;
        for c in 0..cols.len() {
            let Some(p) = (rank..rows.len()).find(|&r| m[r][c] % P != 0) else {
                continue;
            };
            m.swap(rank, p);
            let inv = (1..P)
                .find(|i| (m[rank][c] * i).rem_euclid(P) == 1)
                .unwrap();
            for r in rank + 1..rows.len() {
                let q = m[r][c] * inv % P;
                for j in c..cols.len() {
                    m[r][j] = (m[r][j] - q * m[rank][j]) % P;
                }
            }
            rank += 1;
        }
        rank
    };
    let top = faces
        .iter()
        .map(|f| f.count_ones() - 1)
        .max()
        .unwrap_or(0)
        .max(1);
    (0..=top)
        .map(|k| of(k).len() - rank(k) - rank(k + 1))
        .collect()
}

#[test]
fn nerve_matches_every_subset_intersection() {
    let mut s = 7;
    for _ in 0..60 {
        let n = 2 + (rng(&mut s) % 6) as u32;
        let sets: Vec<HashSet<usize>> = (0..n)
            .map(|_| (0..5).filter(|_| rng(&mut s).is_multiple_of(2)).collect())
            .collect();
        let faces: Vec<u32> = (1..1u32 << n)
            .filter(|m| {
                (0..5).any(|x| (0..n).all(|i| m & (1 << i) == 0 || sets[i as usize].contains(&x)))
            })
            .collect();
        if faces.is_empty() {
            continue;
        }
        assert_eq!(
            nerve(&sets).unwrap().betti_numbers(),
            slow_betti(&faces, n),
            "{sets:?}"
        );
    }
}

#[test]
fn persistence_agrees_with_betti_at_every_step() {
    let mut s = 11;
    for _ in 0..80 {
        let mut sc = SimplicialComplex::new();
        let mut faces = BTreeSet::new();
        for _ in 0..1 + rng(&mut s) % 7 {
            let m = 1 + (rng(&mut s) % 63) as u32;
            if m.count_ones() > 3 {
                continue;
            }
            let _ = sc.add_simplex(
                (0..6)
                    .filter(|i| m & (1 << i) != 0)
                    .map(|i| format!("v{i}"))
                    .collect(),
            );
            faces.extend((1..=m).filter(|f| f & m == *f));
        }
        if faces.is_empty() {
            continue;
        }
        let used: Vec<u32> = (0..6).filter(|i| faces.contains(&(1u32 << i))).collect();
        let diagram = sc.persistence_diagram();
        for (t, v) in used.iter().enumerate() {
            let sub: Vec<u32> = faces.iter().copied().filter(|f| *f < 2 << v).collect();
            for (dim, b) in slow_betti(&sub, 6).into_iter().enumerate() {
                let t = t as f64;
                let alive = diagram
                    .iter()
                    .filter(|p| p.dimension == dim && p.birth <= t && t < p.death)
                    .count();
                assert_eq!(alive, b, "{faces:?} t={t} dim={dim}");
            }
        }
    }
}

#[test]
fn a_large_trace_is_refused_quickly() {
    let mut sc = SimplicialComplex::new();
    let _ = sc.add_simplex((0..40).map(|i| format!("s{i}")).collect());
    assert_eq!(sc.total_simplex_count(), 0);
}

#[test]
fn unknown_component_is_not_attached_elsewhere() {
    let mut p = CathedralProbe::new(vec!["a", "b"]);
    let _ = p.connect("b", "typo", 1.0);
    assert_eq!(p.edge_count(), 0);
}

#[test]
fn spectrum_of_a_path_matches_the_formula() {
    let names: Vec<String> = (0..12).map(|i| format!("n{i}")).collect();
    let mut p = CathedralProbe::new(names.iter().map(String::as_str).collect());
    for w in names.windows(2) {
        let _ = p.connect(&w[0], &w[1], 1.0);
    }
    for (k, e) in p.spectrum().iter().enumerate() {
        let want = 2.0 - 2.0 * (std::f64::consts::PI * k as f64 / 12.0).cos();
        assert!((e - want).abs() < 1e-9, "{k}: {e} {want}");
    }
}

#[test]
fn nothing_checked_is_not_a_pass() {
    assert!(!NegativeTest::<i32>::new().check_all(&[]).is_clean());
    assert!(!CracklePhase::<i32>::new()
        .on_cool("x", |_| true)
        .cool()
        .is_sound());
    assert!(!ConservationChecker::new().is_conserved("missing"));
    assert!(SpaceMap::<u8, u8>::new().negative_space_ratio().is_nan());
    let mut c = ConservationChecker::new();
    c.register("e", 1.0, f64::INFINITY);
    assert!(!c.is_conserved("e"));
}
