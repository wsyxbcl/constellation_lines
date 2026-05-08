import sys

import numpy as np
from PIL import Image

from solver_pipeline.pipeline import is_tiff_solver_input, load_solver_luminance_image


def test_tiff_solver_input_detection():
    assert is_tiff_solver_input("linear.tif")
    assert is_tiff_solver_input("linear.TIFF")
    assert not is_tiff_solver_input("source.ARW")


def test_load_solver_luminance_image_reads_linear_uint16_tiff(tmp_path):
    path = tmp_path / "linear.tiff"
    values = np.array([[0, 1234, 65535], [4000, 5000, 6000]], dtype=np.uint16)
    Image.fromarray(values).save(path)

    plane, width_px, height_px, input_kind = load_solver_luminance_image(path)

    assert input_kind == "tiff_linear"
    assert width_px == 3
    assert height_px == 2
    assert plane.dtype == np.uint16
    assert plane.tolist() == values.tolist()
    assert "rawpy" not in sys.modules


def test_load_solver_luminance_image_uses_green_channel_for_rgb_tiff(tmp_path):
    path = tmp_path / "linear-rgb.tif"
    values = np.zeros((2, 2, 3), dtype=np.uint8)
    values[:, :, 0] = 5
    values[:, :, 1] = [[1, 2], [3, 4]]
    values[:, :, 2] = 9
    Image.fromarray(values).save(path)

    plane, width_px, height_px, input_kind = load_solver_luminance_image(path)

    assert input_kind == "tiff_linear"
    assert width_px == 2
    assert height_px == 2
    assert plane.dtype == np.uint16
    assert plane.tolist() == [[257, 514], [771, 1028]]
