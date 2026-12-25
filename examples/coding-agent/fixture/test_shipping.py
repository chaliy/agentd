import unittest
from shipping import free_shipping


class Shipping(unittest.TestCase):
    def test_threshold(self):
        for cents, expected in [(4999, False), (5000, True), (5001, True)]:
            with self.subTest(cents=cents):
                self.assertEqual(free_shipping(cents), expected)
