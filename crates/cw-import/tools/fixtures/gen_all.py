"""Regenerate every fixture and its .expect.json: python3 tools/fixtures/gen_all.py"""
import os
import runpy
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
for name in ("gen_us", "gen_eu", "gen_ofx_qif"):
    runpy.run_path(os.path.join(HERE, name + ".py"))
