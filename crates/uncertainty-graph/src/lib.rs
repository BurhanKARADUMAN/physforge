pub mod graph;
pub mod parser;
pub mod rng;
pub mod units;

pub use graph::{
    CorrelationPair, CovarianceBudgetItem, DerivedStep, DirectBudgetItem, DistributionKind,
    GraphEvaluation, InputVar, MonteCarloResult, StepEvaluation, UncertaintyGraph,
};
pub use parser::{add_formula_step, parse_formula_script};

#[cfg(test)]
mod tests {
    use super::*;
    use phys_core::Dimension;

    #[test]
    fn pendulum_gravity_dimension_and_uncertainty_budget() {
        let mut g = UncertaintyGraph::new();
        g.add_input("L", 100.0, 0.2, "cm").unwrap();
        g.add_input("T", 2.006, 0.005, "s").unwrap();
        parse_formula_script(&mut g, "g = 4 * pi^2 * L / T^2").unwrap();

        let eval = g.evaluate(Some("g"), 20_000, 42).unwrap();
        assert_eq!(eval.dimension, Dimension::ACCELERATION);
        assert!((eval.value_si - 9.81).abs() < 0.03);

        let t_item = eval.direct_budget.iter().find(|x| x.name == "T").unwrap();
        assert!(t_item.share_pct > 84.0 && t_item.share_pct < 88.0);
        assert!(
            (eval.monte_carlo.std_dev - eval.analytic_sigma_si).abs() / eval.analytic_sigma_si
                < 0.03
        );
    }

    #[test]
    fn shared_variable_ratio_uses_exact_autodiff_derivative() {
        let mut g = UncertaintyGraph::new();
        g.add_input("x", 10.0, 1.0, "1").unwrap();
        g.add_input("y", 10.0, 1.0, "1").unwrap();
        parse_formula_script(&mut g, "f = x / (x + y)").unwrap();

        let eval = g.evaluate(Some("f"), 10_000, 7).unwrap();
        let expected = 0.025 * 2.0_f64.sqrt();
        assert!((eval.analytic_sigma_si - expected).abs() < 1e-12);
    }

    #[test]
    fn positive_correlation_cancels_error_in_beer_lambert_ratio() {
        let mut g = UncertaintyGraph::new();
        g.add_input("I", 50.0, 5.0, "counts").unwrap();
        g.add_input("I0", 100.0, 10.0, "counts").unwrap();
        g.add_correlation("I", "I0", 1.0).unwrap();
        parse_formula_script(&mut g, "ratio = I / I0").unwrap();

        let eval = g.evaluate(Some("ratio"), 5_000, 99).unwrap();
        assert!(eval.analytic_sigma_si < 1e-12);
        assert!(eval.monte_carlo.std_dev < 1e-12);
        assert!(eval.uncorrelated_sigma_si > 0.05);
    }

    #[test]
    fn multistep_rc_johnson_nyquist_lineage_preserves_dimensions() {
        let mut g = UncertaintyGraph::new();
        g.add_input("R", 1.0, 0.01, "kOhm").unwrap();
        g.add_input("C", 1.0, 0.05, "pF").unwrap();
        g.add_input("T", 300.0, 1.0, "K").unwrap();
        parse_formula_script(
            &mut g,
            "tau = R * C\nenbw = 1 / (4 * tau)\nv_rms = sqrt(4 * k_B * T * R * enbw)",
        )
        .unwrap();

        let eval = g.evaluate(Some("v_rms"), 10_000, 2026).unwrap();
        assert_eq!(eval.dimension, Dimension::VOLTAGE);
        assert_eq!(eval.steps.len(), 3);
        let r_item = eval.direct_budget.iter().find(|x| x.name == "R").unwrap();
        assert!(
            r_item.share_pct < 1e-10,
            "kT/C gürültüsünde R iptal olmalıydı, gelen pay: {}%",
            r_item.share_pct
        );
    }

    #[test]
    fn nonlinearity_is_detected_by_monte_carlo_vs_analytic() {
        let mut g = UncertaintyGraph::new();
        g.add_input("x", 10.0, 2.5, "1").unwrap();
        parse_formula_script(&mut g, "y = 1 / x").unwrap();

        let eval = g.evaluate(Some("y"), 30_000, 1234).unwrap();
        assert!(eval.monte_carlo.skewness > 0.8);
        assert!(eval.nonlinearity_ratio_pct > 15.0);
    }

    #[test]
    fn non_psd_correlation_matrix_is_rejected() {
        let mut g = UncertaintyGraph::new();
        g.add_input("a", 1.0, 0.1, "1").unwrap();
        g.add_input("b", 1.0, 0.1, "1").unwrap();
        g.add_input("c", 1.0, 0.1, "1").unwrap();
        g.add_correlation("a", "b", 0.9).unwrap();
        g.add_correlation("b", "c", 0.9).unwrap();
        g.add_correlation("a", "c", -0.9).unwrap();
        parse_formula_script(&mut g, "s = a + b + c").unwrap();

        assert!(g.evaluate(None, 1_000, 1).is_err());
    }

    #[test]
    fn zero_pivot_non_psd_matrix_is_strictly_rejected() {
        // R = [[1, 1, 0], [1, 1, 0.5], [0, 0.5, 1]] has eigenvalue 1 - sqrt(1.25) < 0.
        let r = vec![
            vec![1.0, 1.0, 0.0],
            vec![1.0, 1.0, 0.5],
            vec![0.0, 0.5, 1.0],
        ];
        assert!(UncertaintyGraph::cholesky_psd(&r).is_err());

        let mut g = UncertaintyGraph::new();
        g.add_input("a", 1.0, 0.1, "1").unwrap();
        g.add_input("b", 1.0, 0.1, "1").unwrap();
        g.add_input("c", 1.0, 0.1, "1").unwrap();
        g.add_correlation("a", "b", 1.0).unwrap();
        g.add_correlation("b", "c", 0.5).unwrap();
        parse_formula_script(&mut g, "s = a + b + c").unwrap();
        assert!(g.evaluate(None, 1_000, 1).is_err());
    }

    #[test]
    fn valid_singular_and_pd_correlation_matrices_reconstruct_accurately() {
        let valid_singular = vec![
            vec![1.0, 1.0, -1.0],
            vec![1.0, 1.0, -1.0],
            vec![-1.0, -1.0, 1.0],
        ];
        let l = UncertaintyGraph::cholesky_psd(&valid_singular).unwrap();
        for i in 0..3 {
            for j in 0..3 {
                let mut prod = 0.0;
                for k in 0..3 {
                    prod += l[i][k] * l[j][k];
                }
                assert!((prod - valid_singular[i][j]).abs() < 1e-10);
            }
        }
    }

    #[test]
    fn duplicate_correlation_definition_is_rejected() {
        let mut g = UncertaintyGraph::new();
        g.add_input("x", 1.0, 0.1, "1").unwrap();
        g.add_input("y", 2.0, 0.1, "1").unwrap();
        g.add_correlation("x", "y", 0.5).unwrap();
        assert!(g.add_correlation("y", "x", 0.3).is_err());
    }

    #[test]
    fn non_gaussian_uniform_and_lognormal_match_analytical_moments() {
        let mut g_u = UncertaintyGraph::new();
        g_u.add_input_with_distribution("x", 10.0, 1.0, "1", DistributionKind::Uniform)
            .unwrap();
        parse_formula_script(&mut g_u, "y = x").unwrap();
        let eval_u = g_u.evaluate(Some("y"), 40_000, 123).unwrap();
        assert!((eval_u.monte_carlo.mean - 10.0).abs() < 0.03);
        assert!((eval_u.monte_carlo.std_dev - 1.0).abs() < 0.03);

        let mut g_ln = UncertaintyGraph::new();
        g_ln.add_input_with_distribution("x", 10.0, 2.0, "1", DistributionKind::LogNormal)
            .unwrap();
        parse_formula_script(&mut g_ln, "y = x").unwrap();
        let eval_ln = g_ln.evaluate(Some("y"), 40_000, 456).unwrap();
        assert!((eval_ln.monte_carlo.mean - 10.0).abs() < 0.05);
        assert!((eval_ln.monte_carlo.std_dev - 2.0).abs() < 0.05);
        assert!(eval_ln.monte_carlo.skewness > 0.3);
    }

    #[test]
    fn dimension_mismatch_in_formula_is_rejected() {
        let mut g = UncertaintyGraph::new();
        g.add_input("L", 1.0, 0.01, "m").unwrap();
        g.add_input("T", 2.0, 0.01, "s").unwrap();
        let err = parse_formula_script(&mut g, "bad = L + T").unwrap_err();
        assert!(err.contains("boyut uyuşmazlığı"));
    }
}
