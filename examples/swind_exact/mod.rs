//! Exact rational arithmetic for the 2026-11-16 industry optimisers.
//!
//! Historical note: this module was introduced to bypass a then-open
//! `ExtendedInt::divmod` bug (two-limb values in [2^127, 2^128) cast through
//! i128 and corrupted gcd/reduction). That bug is fixed in `src/symbolic/epr.rs`
//! (`bits() <= 127` fast-path gate + long-division sign restore; see
//! `test_epr_product_repro_from_industry_audit`). `Q` remains as an unreduced
//! ExtendedInt fraction used by the industry examples (add/sub/mul/cmp only;
//! display divisions still scale by 2^128). Values handed to `s_wind::evidence`
//! are truncated to cents (small integers).
use s_wind::{ExtendedInt as I, EPR as SwEPR};
use std::cmp::Ordering;
use std::ops::{Add, Sub, Mul, Div, Neg};

#[derive(Clone)]
pub struct Q { n: I, d: I } // invariant: d > 0

fn k() -> I { let h = I::from_i128(1i128 << 64); h.clone() * h }
/// Truncated integer division that never takes ExtendedInt's i128 fast path.
fn safe_div(a: &I, b: &I) -> I {
    if a.is_zero() { return I::zero(); }
    (a.clone() * k()) / (b.clone() * k())
}
impl Q {
    pub fn from_ratio(n: i128, d: i128) -> Q { assert!(d != 0); if d < 0 { Q { n: I::from_i128(-n), d: I::from_i128(-d) } } else { Q { n: I::from_i128(n), d: I::from_i128(d) } } }
    pub fn from_i128(n: i128) -> Q { Q::from_ratio(n, 1) }
    pub fn zero() -> Q { Q::from_i128(0) }
    pub fn one() -> Q { Q::from_i128(1) }
    pub fn is_zero(&self) -> bool { self.n.is_zero() }
    pub fn is_positive(&self) -> bool { !self.n.is_zero() && !self.n.is_negative() }
    pub fn is_negative(&self) -> bool { self.n.is_negative() }
    pub fn reciprocal(&self) -> Q { assert!(!self.n.is_zero(), "reciprocal of zero"); if self.n.is_negative() { Q { n: -self.d.clone(), d: -self.n.clone() } } else { Q { n: self.d.clone(), d: self.n.clone() } } }
    pub fn pow(&self, e: u32) -> Q { let mut r = Q::one(); for _ in 0..e { r = r * self.clone(); } r }
    /// Exact value truncated toward zero on a 1/scale grid, as an integer numerator.
    fn trunc_scaled(&self, scale: i128) -> I { safe_div(&(self.n.clone() * I::from_i128(scale)), &self.d) }
    /// Display value: direct f64 ratio when both parts fit i128, else exact truncation to 1e-6, then f64 (display only, never used for decisions).
    pub fn fx(&self) -> f64 {
        if let (Some(n), Some(d)) = (self.n.try_to_i128(), self.d.try_to_i128()) { return n as f64 / d as f64; }
        self.trunc_scaled(1_000_000).try_to_i128().expect("display value too large") as f64 / 1e6
    }
}
/// Planning inputs from the evidence protocol / industry library (small EPR values) into `Q`.
pub fn q(e: SwEPR) -> Q { Q { n: e.numerator.clone(), d: e.denominator.clone() } }
/// Objective truncated to cents as an EPR (small integers) for `s_wind::evidence`. Truncation is monotone,
/// so `optimum <= baseline` is preserved.
pub fn cents(v: &Q) -> SwEPR { SwEPR::new(v.trunc_scaled(100), I::from_i128(100)) }
pub trait Fx { fn fx(&self) -> f64; }
impl Fx for Q { fn fx(&self) -> f64 { Q::fx(self) } }

impl Add for Q { type Output = Q; fn add(self, o: Q) -> Q { if self.d == o.d { Q { n: self.n + o.n, d: self.d } } else { Q { n: self.n * o.d.clone() + o.n * self.d.clone(), d: self.d * o.d } } } }
impl Sub for Q { type Output = Q; fn sub(self, o: Q) -> Q { self + (-o) } }
impl Neg for Q { type Output = Q; fn neg(self) -> Q { Q { n: -self.n, d: self.d } } }
impl Mul for Q { type Output = Q; fn mul(self, o: Q) -> Q { Q { n: self.n * o.n, d: self.d * o.d } } }
impl Div for Q { type Output = Q; fn div(self, o: Q) -> Q { self * o.reciprocal() } }
impl PartialEq for Q { fn eq(&self, o: &Q) -> bool { self.n.clone() * o.d.clone() == o.n.clone() * self.d.clone() } }
impl Eq for Q {}
impl PartialOrd for Q { fn partial_cmp(&self, o: &Q) -> Option<Ordering> { Some(self.cmp(o)) } }
impl Ord for Q { fn cmp(&self, o: &Q) -> Ordering { (self.n.clone() * o.d.clone()).cmp(&(o.n.clone() * self.d.clone())) } }
impl std::fmt::Display for Q { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{:.6}", self.fx()) } }
impl std::fmt::Debug for Q { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{:.6}", self.fx()) } }
