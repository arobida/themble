import unittest

from search_gate import regressions


class GateTests(unittest.TestCase):
    def setUp(self):
        self.delta = {
            "all": {"MRR@10": 0, "R@5": 0},
            "nl_feature": {"R@1": 1},
            "exact_symbol": {"R@1": 0},
            "scenario": {"R@1": 0},
        }

    def test_one_net_hit_without_other_regressions(self):
        self.assertFalse(regressions(self.delta, 0, False))
        self.assertTrue(regressions(self.delta, -1, False))
        for metrics in self.delta.values():
            for key, original in metrics.items():
                metrics[key] = -1
                self.assertTrue(regressions(self.delta, 1, False))
                metrics[key] = original

    def test_member_requires_strict_span_gain(self):
        self.delta["nl_feature"]["R@1"] = 0
        self.assertTrue(regressions(self.delta, 1, False))
        self.assertFalse(regressions(self.delta, 1, True))
        self.assertTrue(regressions(self.delta, 0, True))
