pub mod ast;
pub mod linter;
pub mod parser;
pub mod symbols;

pub use ast::Expr;
pub use linter::{
    check_numerical_equivalence, check_numerical_equivalence_detailed, infer_dimension,
    lint_document, EquivalenceVerdict, LineDiagnostic, LineStatus, LintReport,
    NumericalCheckReport,
};
pub use parser::parse_latex_expr;
pub use symbols::{parse_dim_spec, SymbolTable};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catches_dropped_c_in_einstein_equation() {
        let rep = lint_document("E = m c", &[]);
        assert_eq!(rep.error_count, 1);
        assert!(rep.diagnostics[0].message.contains("boyut uyuşmazlığı"));
    }

    #[test]
    fn validates_relativistic_energy_momentum_relation() {
        let rep = lint_document("E^2 = (p c)^2 + (m c^2)^2", &[]);
        assert_eq!(rep.error_count, 0);
        assert_eq!(rep.ok_count, 1);
    }

    #[test]
    fn catches_non_dimensionless_trig_argument() {
        let rep = lint_document("x = A_0 \\sin(\\omega)", &[]);
        assert_eq!(rep.error_count, 1);
        assert!(rep.diagnostics[0].message.contains("boyutsuz"));
    }

    #[test]
    fn catches_dropped_factor_of_two_in_derivation_chain() {
        let doc = r"
E = \frac{1}{2} m v^2 + m g x
= m (\frac{1}{2} v^2 + g x)
= m (v^2 + 2 g x)
";
        let rep = lint_document(doc, &[]);
        assert_eq!(rep.ok_count, 2);
        assert_eq!(rep.error_count, 1);
        assert!(rep.diagnostics[2].message.contains("2.0000"));
        assert!(rep.diagnostics[1]
            .algebra_check
            .as_deref()
            .unwrap_or("")
            .contains("sembolik ispat değil"));
    }

    #[test]
    fn catches_sign_flip_in_algebraic_step() {
        let doc = "d = x_1 - x_2\n= x_2 - x_1";
        let rep = lint_document(doc, &[]);
        assert_eq!(rep.ok_count, 1);
        assert_eq!(rep.error_count, 1);
        assert!(rep.diagnostics[1].message.contains("işaret ters dönmüş"));
    }

    #[test]
    fn rejects_unsupported_calculus_operators_instead_of_silently_discarding() {
        let rep = lint_document("W = \\int F dx", &[]);
        assert_eq!(rep.error_count, 1);
        assert!(rep.diagnostics[0]
            .message
            .contains("Desteklenmeyen matematiksel operatör"));
    }

    #[test]
    fn mixed_sign_numerical_check_catches_sqrt_x_squared_vs_x() {
        // sqrt(x^2) == |x| != x for negative x: multi-regime check must NOT call them equivalent!
        let e1 = parse_latex_expr("\\sqrt{x^2}").unwrap();
        let e2 = parse_latex_expr("x").unwrap();
        let chk = check_numerical_equivalence_detailed(&e1, &e2, 42);
        assert_eq!(chk.verdict, EquivalenceVerdict::NotEquivalent);
    }

    #[test]
    fn supports_custom_dim_directives_and_align_blocks() {
        let doc = r"
% @dim k_s: N/m
\begin{align}
\omega &= \sqrt{\frac{k_s}{m}} \\
T &= \frac{2 \pi}{\omega}
\end{align}
";
        let rep = lint_document(doc, &[]);
        assert_eq!(rep.error_count, 0);
        assert_eq!(rep.ok_count, 2);
    }

    #[test]
    fn supports_trig_power_and_exponential_decay() {
        let doc = "I_1 = I_0 e^{-t / \\tau}\n\\sin^2(\\theta) + \\cos^2(\\theta) = 1";
        let rep = lint_document(doc, &[]);
        assert_eq!(rep.error_count, 0);
        assert_eq!(rep.ok_count, 2);
    }
}
