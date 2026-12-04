#!/usr/bin/env python3
"""
PhysForge Independent Numerical Validation Suite (Levels 1-4).
Verifies mathematical & numerical properties mirroring the Rust physics kernels.
Copyright 2026 Burhan Karaduman (Apache-2.0).
"""
import json
import math
import os
import random
from pathlib import Path

REPORT_PATH = Path(__file__).parent / "reports" / "numerical_validation_report.json"


def check_cholesky_psd(R):
    m = len(R)
    L = [[0.0] * m for _ in range(m)]
    PIVOT_TOL = 1e-12
    NEG_TOL = -1e-10
    RECON_TOL = 1e-7
    for i in range(m):
        for j in range(i + 1):
            s = sum(L[i][k] * L[j][k] for k in range(j))
            if i == j:
                diag = R[i][i] - s
                if diag < NEG_TOL:
                    return False, None
                L[i][j] = math.sqrt(diag) if diag > PIVOT_TOL else 0.0
            else:
                res = R[i][j] - s
                if L[j][j] > PIVOT_TOL:
                    L[i][j] = res / L[j][j]
                elif abs(res) <= RECON_TOL:
                    L[i][j] = 0.0
                else:
                    return False, None
    for i in range(m):
        for j in range(i + 1):
            prod = sum(L[i][k] * L[j][k] for k in range(j + 1))
            if abs(prod - R[i][j]) > RECON_TOL:
                return False, None
    return True, L


def test_psd_validation():
    bad_zero_pivot = [[1.0, 1.0, 0.0], [1.0, 1.0, 0.5], [0.0, 0.5, 1.0]]
    ok_bad, _ = check_cholesky_psd(bad_zero_pivot)
    valid_singular = [[1.0, 1.0, -1.0], [1.0, 1.0, -1.0], [-1.0, -1.0, 1.0]]
    ok_good, _ = check_cholesky_psd(valid_singular)
    passed = (not ok_bad) and ok_good
    return {
        "name": "uncertainty.cholesky_psd_zero_pivot",
        "level": "Level 2",
        "passed": passed,
        "details": {"rejected_non_psd_zero_pivot": not ok_bad, "accepted_valid_singular": ok_good},
    }


def test_bi_exponential_charge_conservation():
    q = 1.602e-12
    dt = 0.05e-9
    max_rel_err = 0.0
    for tau_r, tau_d in [(2e-9, 10e-9), (5e-9, 5e-9), (5e-9, 5.000001e-9)]:
        total = 0.0
        for i in range(4000):
            t = (i + 0.5) * dt
            diff = tau_d - tau_r
            if abs(diff / max(tau_r, tau_d)) < 1e-6:
                tau = 0.5 * (tau_r + tau_d)
                cur = (q / (tau * tau)) * t * math.exp(-t / tau)
            else:
                cur = (q / diff) * (math.exp(-t / tau_d) - math.exp(-t / tau_r))
            total += cur * dt
        max_rel_err = max(max_rel_err, abs(total - q) / q)
    return {
        "name": "detector.bi_exponential_charge_conservation",
        "level": "Level 1",
        "passed": max_rel_err < 1e-3,
        "details": {"max_relative_error": max_rel_err},
    }


def test_compound_poisson_gamma_moments():
    rng = random.Random(2026)
    mu_pe = 16.0
    sigma_g = 0.35
    n_events = 25000
    samples = []
    for _ in range(n_events):
        # Knuth Poisson
        L = math.exp(-mu_pe)
        k = 0
        p = 1.0
        while p > L:
            k += 1
            p *= rng.random()
        n_pe = k - 1
        if n_pe == 0:
            samples.append(0.0)
        else:
            shape = n_pe / (sigma_g * sigma_g)
            scale = sigma_g * sigma_g
            samples.append(rng.gammavariate(shape, scale))
    mean = sum(samples) / n_events
    var = sum((x - mean) ** 2 for x in samples) / (n_events - 1)
    exp_var = mu_pe * (1.0 + sigma_g ** 2)
    rel_mean_err = abs(mean - mu_pe) / mu_pe
    rel_var_err = abs(var - exp_var) / exp_var
    return {
        "name": "detector.compound_poisson_gamma_moments",
        "level": "Level 2",
        "passed": rel_mean_err < 0.02 and rel_var_err < 0.05,
        "details": {
            "simulated_mean": round(mean, 4),
            "expected_mean": mu_pe,
            "simulated_var": round(var, 4),
            "expected_var": round(exp_var, 4),
        },
    }


def test_discrete_radon_adjoint_identity():
    n = 16
    dl = 0.5
    center = 0.5 * (n - 1)
    half_ray = 0.72 * n
    n_steps = math.ceil((2.0 * half_ray) / dl)
    angles = [math.pi * a / 12.0 for a in range(12)]
    x = [0.5 * (math.sin(0.37 * i) + 1.0) for i in range(n * n)]
    y = [0.5 * (math.cos(0.71 * i) + 1.0) for i in range(len(angles) * n)]

    ax = [0.0] * (len(angles) * n)
    aty = [0.0] * (n * n)
    for a, th in enumerate(angles):
        ct, st = math.cos(th), math.sin(th)
        for b in range(n):
            s = b - center
            acc = 0.0
            y_val = y[a * n + b]
            for step in range(n_steps + 1):
                t = -half_ray + step * dl
                px = center + s * ct - t * st
                py = center + s * st + t * ct
                if 0.0 <= px < n - 1 and 0.0 <= py < n - 1:
                    x0, y0 = int(px), int(py)
                    fx, fy = px - x0, py - y0
                    idx = y0 * n + x0
                    w00 = (1 - fx) * (1 - fy)
                    w10 = fx * (1 - fy)
                    w01 = (1 - fx) * fy
                    w11 = fx * fy
                    acc += (w00 * x[idx] + w10 * x[idx + 1] + w01 * x[idx + n] + w11 * x[idx + n + 1]) * dl
                    w_y = y_val * dl
                    aty[idx] += w00 * w_y
                    aty[idx + 1] += w10 * w_y
                    aty[idx + n] += w01 * w_y
                    aty[idx + n + 1] += w11 * w_y
            ax[a * n + b] = acc

    lhs = sum(a * b for a, b in zip(ax, y))
    rhs = sum(a * b for a, b in zip(x, aty))
    rel_err = abs(lhs - rhs) / max(abs(lhs), 1e-12)
    return {
        "name": "tomography.discrete_radon_adjoint_identity",
        "level": "Level 1",
        "passed": rel_err < 1e-12,
        "details": {"inner_product_Ax_y": lhs, "inner_product_x_ATy": rhs, "rel_err": rel_err},
    }


def test_tia_discrete_enbw_convergence():
    fc = 150e6
    enbw_cont = 0.5 * math.pi * fc
    fs = 1e9
    dt = 1.0 / fs
    tau = 1.0 / (2.0 * math.pi * fc)
    alpha = dt / (tau + dt)
    enbw_disc = 0.5 * fs * (alpha / (2.0 - alpha))
    # At fs = 10 GHz (high oversampling), discrete ENBW converges to continuous ENBW
    fs_hi = 10e9
    dt_hi = 1.0 / fs_hi
    alpha_hi = dt_hi / (tau + dt_hi)
    enbw_disc_hi = 0.5 * fs_hi * (alpha_hi / (2.0 - alpha_hi))
    rel_err_hi = abs(enbw_disc_hi - enbw_cont) / enbw_cont
    return {
        "name": "detector.tia_discrete_enbw_convergence",
        "level": "Level 1",
        "passed": rel_err_hi < 0.05 and enbw_disc > 0.0,
        "details": {
            "enbw_continuous_mhz": round(enbw_cont * 1e-6, 3),
            "enbw_discrete_1gsps_mhz": round(enbw_disc * 1e-6, 3),
            "enbw_discrete_10gsps_mhz": round(enbw_disc_hi * 1e-6, 3),
            "rel_err_10gsps": round(rel_err_hi, 5),
        },
    }


def main():
    results = [
        test_psd_validation(),
        test_bi_exponential_charge_conservation(),
        test_compound_poisson_gamma_moments(),
        test_discrete_radon_adjoint_identity(),
        test_tia_discrete_enbw_convergence(),
    ]
    all_passed = all(r["passed"] for r in results)
    report = {
        "suite": "PhysForge Numerical Validation (Levels 1-4)",
        "all_passed": all_passed,
        "passed_count": sum(1 for r in results if r["passed"]),
        "total_count": len(results),
        "results": results,
    }
    REPORT_PATH.parent.mkdir(parents=True, exist_ok=True)
    REPORT_PATH.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report, indent=2))
    raise SystemExit(0 if all_passed else 1)


if __name__ == "__main__":
    main()
