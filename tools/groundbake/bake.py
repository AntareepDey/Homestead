"""Ground textures for the game from the Models/Grass reference set (ambientCG Grass004 and Ground037, Poly Haven
aerial_grass_rock; all CC0). Extract Fur+Setting.rar's images into a folder, then:
    python3 tools/groundbake/bake.py <folder> web/assets
Writes 1024² tileable JPEGs: ground_lawn.jpg (lawn colour), ground_gravel.jpg (gravel colour) and ground_h.jpg
(R lawn height, G gravel height). The worker packs them into a 2-layer texture array (height in alpha)."""
import sys
from PIL import Image

src, out = sys.argv[1], sys.argv[2]
N = 1024
def load(name, mode):
    return Image.open(f"{src}/{name}").convert(mode).resize((N, N), Image.LANCZOS)
load("Grass004_2K_Color.jpg", "RGB").save(f"{out}/ground_lawn.jpg", quality=88, optimize=True)
load("aerial_grass_rock_diff_2k.jpg", "RGB").save(f"{out}/ground_gravel.jpg", quality=88, optimize=True)
h = Image.merge("RGB", (load("Ground037_2K_Displacement.jpg", "L"), load("aerial_grass_rock_disp_2k.png", "L"), Image.new("L", (N, N), 0)))
h.save(f"{out}/ground_h.jpg", quality=92, optimize=True)
