"""Draws the two pictures of the sample paper and talk of the manual.

The measured points are invented: the exact period of a pendulum, with a little noise
from a fixed seed. Run it only to change the pictures: they are kept with the samples.

    python3 kit/apps/manual/samples/figures.py        (needs matplotlib and numpy)
"""

from math import pi
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np

HERE = Path(__file__).parent


def exact(amplitude):
    """The period over that of small swings, by the arithmetic-geometric mean."""
    a, b = 1.0, np.cos(amplitude / 2)
    for _ in range(12):
        a, b = (a + b) / 2, np.sqrt(a * b)
    return 1 / a


def main():
    """Draws the period against the amplitude, then the pendulum itself."""
    plt.rcParams.update({"font.family": "serif", "font.size": 11, "svg.hashsalt": "decker"})
    degrees = np.array([10, 20, 30, 45, 60, 75, 90, 105, 120])
    noise = np.random.default_rng(3).normal(0, 0.004, degrees.size)
    measured = exact(np.radians(degrees)) + noise
    for row in zip(degrees, exact(np.radians(degrees)), measured):
        print("%4d  %.4f  %.4f" % row)
    curve = np.linspace(0, 130, 200)
    theta = np.radians(curve)
    figure, axes = plt.subplots(figsize=(5.2, 3.2), layout="constrained")
    axes.plot(curve, exact(theta), color="#0b5c8a", label="exact")
    axes.plot(curve, 1 + theta**2 / 16, "--", color="#c4571b", label="second order")
    axes.plot(degrees, measured, "o", color="black", markersize=5, label="measured")
    axes.set_xlabel("Amplitude (degrees)")
    axes.set_ylabel(r"Period, $T/T_0$")
    axes.legend(frameon=False)
    axes.spines[["top", "right"]].set_visible(False)
    save(figure, "period.png")

    figure, axes = plt.subplots(figsize=(3.4, 3.2), layout="constrained")
    angle = pi / 5
    x, y = np.sin(angle), -np.cos(angle)
    axes.plot([-0.35, 0.35], [0, 0], color="#444444", linewidth=4)
    axes.plot([0, 0], [0, -1.12], ":", color="#888888")
    axes.plot([0, x], [0, y], color="#0b5c8a", linewidth=2)
    axes.plot([x], [y], "o", color="#c4571b", markersize=20)
    arc = np.linspace(0, angle, 30)
    axes.plot(0.35 * np.sin(arc), -0.35 * np.cos(arc), color="black")
    axes.text(0.13, -0.5, r"$\theta$", fontsize=15)
    axes.text(x / 2 + 0.05, y / 2 + 0.02, r"$\ell$", fontsize=15)
    axes.set_aspect("equal")
    axes.set_xlim(-0.6, 0.95)
    axes.set_ylim(-1.2, 0.12)
    axes.axis("off")
    save(figure, "pendulum.png")


def save(figure, name):
    """Writes a picture in both samples."""
    for sample in ("pendulum", "pendulum-talk"):
        figure.savefig(HERE / sample / "figures" / name, dpi=160)


main()
