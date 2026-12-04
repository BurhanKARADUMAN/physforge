"""Unit and data-backed regression tests for the external benchmark suite."""
from __future__ import annotations

import unittest

from fetch_external_benchmarks import git_blob_sha1

from run_external_benchmarks import (
    BenchmarkError,
    build_report,
    fisher_two_sided_zero_cell,
    sample_statistics,
    wilson_interval,
)




class ProvenanceHashTests(unittest.TestCase):
    def test_git_blob_sha1_matches_known_git_object_id(self):
        self.assertEqual(
            git_blob_sha1(b"abc"),
            "f2ba8f84ab5c1bce84a7b441cb1959cfc7093b7f",
        )

class StatisticsTests(unittest.TestCase):
    def test_wilson_zero_success_interval_is_bounded_and_nonzero_upper(self):
        lower, upper = wilson_interval(0, 20_000)
        self.assertEqual(lower, 0.0)
        self.assertGreater(upper, 0.0)
        self.assertLess(upper, 0.001)

    def test_wilson_known_roi_fraction(self):
        lower, upper = wilson_interval(327, 20_000)
        self.assertAlmostEqual(327 / 20_000, 0.01635, places=8)
        self.assertGreater(lower, 0.014)
        self.assertLess(lower, 0.015)
        self.assertGreater(upper, 0.018)
        self.assertLess(upper, 0.019)

    def test_fisher_extreme_two_sided_is_small(self):
        p_value = fisher_two_sided_zero_cell(327, 20_000, 0, 20_000)
        self.assertGreater(p_value, 0.0)
        self.assertLess(p_value, 1e-90)

    def test_sample_statistics_uses_sample_sd_and_df2_t_interval(self):
        result = sample_statistics([1.0, 2.0, 3.0])
        self.assertEqual(result["n"], 3)
        self.assertAlmostEqual(result["mean"], 2.0)
        self.assertAlmostEqual(result["sample_sd"], 1.0)
        self.assertAlmostEqual(result["sem"], 1.0 / (3.0 ** 0.5))
        self.assertGreater(result["t_95_df2_ci"][1], 2.0)
        self.assertLess(result["t_95_df2_ci"][0], 2.0)

    def test_fisher_rejects_invalid_off_count(self):
        with self.assertRaises(BenchmarkError):
            fisher_two_sided_zero_cell(10, 100, 1, 100)


class SourceDatasetTests(unittest.TestCase):
    def test_pinned_external_datasets_reaggregate(self):
        report = build_report()
        self.assertEqual(report["status"], "PASS")
        self.assertEqual(len(report["sha256_verified_files"]), 11)
        radiant = report["radiantdaq_fluorescence"]
        self.assertEqual(radiant["condition_totals"]["ON"]["roi_400_440"], 327)
        self.assertEqual(radiant["condition_totals"]["OFF"]["roi_400_440"], 0)
        self.assertEqual(radiant["condition_totals"]["ON"]["nearfull_490_520"], 10216)
        self.assertEqual(radiant["condition_totals"]["OFF"]["nearfull_490_520"], 10433)
        proton = report["proton_gate_physics_lists"]
        self.assertEqual(proton["run_count"], 36)
        self.assertEqual(proton["unique_seed_count"], 36)
        self.assertEqual(proton["group_count"], 12)
        self.assertEqual(proton["total_primary_histories"], 1_800_000)


if __name__ == "__main__":
    unittest.main()
