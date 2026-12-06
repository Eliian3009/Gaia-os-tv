import os
from PIL import Image, ImageDraw, ImageFont

atlas_w = 512
atlas_h = 512
cell_size = 32
cols = 16
rows = 16

# Load original atlas for icons (sun, cloud, rain at 240, 241, 242)
orig_atlas = Image.open(r'C:\GAIA-TV\gaia-native\src\font_atlas.png')

# Create new image
atlas = Image.new('L', (atlas_w, atlas_h), 0)
draw = ImageDraw.Draw(atlas)

# Fonts
font_latin = ImageFont.truetype('C:/Windows/Fonts/trebucbd.ttf', 24)
font_jp = ImageFont.truetype('C:/Windows/Fonts/yugothb.ttc', 22)

# Glyph map
glyphs = {}
# ASCII 32..126
for c in range(32, 127):
    glyphs[c] = (chr(c), font_latin)

# Accents
accents = {
    128: 'é',
    129: 'è',
    130: 'ê',
    131: 'à',
    132: 'â',
    133: 'ç',
    134: '°',
    135: '•',
    136: '·',
    137: '★',
    138: 'サ',
    139: 'ニ',
    140: '眠',
    141: '映',
    142: '画'
}

for idx, ch in accents.items():
    if idx >= 138:
        glyphs[idx] = (ch, font_jp)
    else:
        glyphs[idx] = (ch, font_latin)

bounds = [(8, 24)] * 256

for idx, (ch, f) in glyphs.items():
    if idx == 32: # space
        bounds[idx] = (10, 20)
        continue
        
    row = idx // 16
    col = idx % 16
    cx = col * cell_size
    cy = row * cell_size
    
    # Render onto temporary 64x64 at 2x or directly to 32x32
    # Measure text bbox
    bbox = f.getbbox(ch) # (left, top, right, bottom)
    if bbox is None:
        bounds[idx] = (10, 22)
        continue
        
    bw = bbox[2] - bbox[0]
    bh = bbox[3] - bbox[1]
    
    # Center inside 32x32 cell
    tx = cx + (cell_size - bw) // 2 - bbox[0]
    ty = cy + (cell_size - bh) // 2 - bbox[1]
    
    draw.text((tx, ty), ch, fill=255, font=f)
    
    # Measure actual pixels in cell
    cell_crop = atlas.crop((cx, cy, cx + cell_size, cy + cell_size))
    # Find min_x and max_x
    min_x = 32
    max_x = 0
    pix = cell_crop.load()
    for py in range(cell_size):
        for px in range(cell_size):
            if pix[px, py] > 30:
                if px < min_x: min_x = px
                if px > max_x: max_x = px
                
    if min_x > max_x:
        min_x, max_x = 8, 24
    else:
        min_x = max(0, min_x)
        max_x = min(32, max_x + 1)
        
    bounds[idx] = (min_x, max_x)

# Copy weather icons from orig_atlas (indices 240, 241, 242)
for icon_idx in [240, 241, 242]:
    row = icon_idx // 16
    col = icon_idx % 16
    box = (col * cell_size, row * cell_size, (col + 1) * cell_size, (row + 1) * cell_size)
    crop = orig_atlas.crop(box)
    atlas.paste(crop, box)
    bounds[icon_idx] = (2, 30)

# Save PNG and BIN
out_png = r'C:\GAIA-TV\gaia-native\src\font_atlas.png'
out_bin = r'C:\GAIA-TV\gaia-native\src\font_atlas.bin'
atlas.save(out_png)
with open(out_bin, 'wb') as f:
    f.write(atlas.tobytes())

# Also save preview artifact
artifact_png = r'C:\Users\sangoku\.gemini\antigravity\brain\b8543a5c-aa72-46e8-ad38-2ab6befdbabd\trebuchet_font_atlas.png'
atlas.save(artifact_png)

print('SUCCESS: Atlas generated!')
print('PNG size:', os.path.getsize(out_png))
print('BIN size:', os.path.getsize(out_bin))

# Format bounds as Rust code
rust_bounds = 'pub const GLYPH_BOUNDS: [(u8, u8); 256] = [\n'
for r in range(32):
    row_vals = bounds[r * 8 : (r + 1) * 8]
    rust_bounds += '    ' + ', '.join(f'({b[0]}, {b[1]})' for b in row_vals) + ',\n'
rust_bounds += '];\n'

with open(r'C:\GAIA-TV\gaia-native\src\trebuchet_bounds.rs', 'w') as f:
    f.write(rust_bounds)
print('Wrote trebuchet_bounds.rs')
