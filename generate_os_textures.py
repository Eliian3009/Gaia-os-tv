import os
import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFont, ImageFilter

def create_os_textures():
    output_dir = r"C:\GAIA-TV\gaia-native\src"
    brain_dir = r"C:\Users\sangoku\.gemini\antigravity\brain\b8543a5c-aa72-46e8-ad38-2ab6befdbabd"
    
    W, H = 1920, 1080
    
    # 1. Base Wallpaper: Load previous salon texture or extracted concept
    base_path = os.path.join(output_dir, "gaia_tex_salon_1920x1080.png")
    if os.path.exists(base_path):
        base_img = Image.open(base_path).convert("RGBA")
    else:
        # Fallback create gradient
        base_img = Image.new("RGBA", (W, H), (24, 26, 32, 255))
        
    draw = ImageDraw.Draw(base_img)
    
    # Let's try to load clean fonts
    try:
        font_large = ImageFont.truetype("arialbd.ttf", 36)
        font_med_bold = ImageFont.truetype("arialbd.ttf", 22)
        font_med = ImageFont.truetype("arial.ttf", 18)
        font_small = ImageFont.truetype("arial.ttf", 14)
        font_tiny = ImageFont.truetype("arial.ttf", 12)
        font_clock = ImageFont.truetype("arialbd.ttf", 24)
    except:
        font_large = ImageFont.load_default()
        font_med_bold = ImageFont.load_default()
        font_med = ImageFont.load_default()
        font_small = ImageFont.load_default()
        font_tiny = ImageFont.load_default()
        font_clock = ImageFont.load_default()

    # Geometry coordinates matching 1920x1080 normalized UVs:
    # UV (0,0) is bottom-left in GL, top-left in PIL.
    # In PIL: y_pil = (1.0 - uv_y) * 1080
    def uv_to_pil(cx, cy, hw, hh):
        x0 = int((cx - hw) * W)
        x1 = int((cx + hw) * W)
        y0 = int((1.0 - (cy + hh)) * H)
        y1 = int((1.0 - (cy - hh)) * H)
        return x0, y0, x1, y1

    # Overwrite the cards with fresh, crisp glassmorphism cards
    # =========================================================================
    # CARD 0: CENTER (0.5000, 0.5000, half_w=0.1152, half_h=0.3646)
    # =========================================================================
    c0_x0, c0_y0, c0_x1, c0_y1 = uv_to_pil(0.5000, 0.5000, 0.1152, 0.3646)
    # Draw rounded dark glass card
    card0_overlay = Image.new("RGBA", (c0_x1 - c0_x0, c0_y1 - c0_y0), (12, 14, 20, 235))
    card0_draw = ImageDraw.Draw(card0_overlay)
    
    # Header: Google Calendar
    card0_draw.rectangle([0, 0, c0_x1 - c0_x0, 48], fill=(22, 26, 38, 255))
    card0_draw.text((18, 12), "AGENDA · julien.dlh@gmail.com", font=font_med_bold, fill=(240, 242, 248, 255))
    card0_draw.line([(0, 48), (c0_x1 - c0_x0, 48)], fill=(65, 75, 105, 255), width=2)
    
    # Julien's real appointments
    events = [
        ("Dim 22 Nov · 20:00", "Nettoyage offre emploi", "Automatisme Gmail"),
        ("Mar 24 Nov · 15:00", "Rencontre avec Chloé", "12227 Rue de L'Hôpital"),
        ("Mer 09 Déc · 08:45", "Aide alimentaire", "Québec Centre"),
        ("Lun 14 Déc · 14:40", "Psychiatre", "Clinique Médicale"),
    ]
    
    ey = 62
    for date_str, title_str, loc_str in events:
        # Event item pill
        card0_draw.rectangle([14, ey, (c0_x1 - c0_x0) - 14, ey + 64], fill=(24, 28, 40, 200), outline=(50, 60, 85, 200), width=1)
        # Small color accent tag
        card0_draw.rectangle([14, ey, 20, ey + 64], fill=(235, 120, 45, 255))
        card0_draw.text((28, ey + 6), date_str, font=font_small, fill=(235, 180, 110, 255))
        card0_draw.text((28, ey + 24), title_str, font=font_med_bold, fill=(255, 255, 255, 255))
        card0_draw.text((28, ey + 46), loc_str, font=font_tiny, fill=(175, 182, 198, 255))
        ey += 74

    # Separation line between Calendar and Weather
    weather_top = ey + 10
    card0_draw.line([(14, weather_top), ((c0_x1 - c0_x0) - 14, weather_top)], fill=(65, 75, 105, 255), width=2)
    
    # Weather header
    card0_draw.text((18, weather_top + 10), "MÉTÉO QUÉBEC · 3 JOURS", font=font_med_bold, fill=(100, 200, 255, 255))
    
    # 3 Days stacked
    weather_days = [
        ("Aujourd'hui", "11°C / 2°C", "Ciel Dégagé ☀"),
        ("Demain", "09°C / 1°C", "Nuageux ☁"),
        ("Après-demain", "10°C / 1°C", "Nuageux ☁"),
    ]
    
    wy = weather_top + 42
    for day_label, temps, cond in weather_days:
        card0_draw.rectangle([14, wy, (c0_x1 - c0_x0) - 14, wy + 48], fill=(18, 22, 32, 220), outline=(40, 50, 75, 200), width=1)
        card0_draw.text((28, wy + 14), day_label, font=font_med_bold, fill=(245, 245, 250, 255))
        card0_draw.text((180, wy + 14), temps, font=font_med_bold, fill=(255, 200, 90, 255))
        card0_draw.text((310, wy + 15), cond, font=font_small, fill=(180, 220, 255, 255))
        wy += 56

    # Border for card 0 (Noble Carmin-Ambre)
    card0_draw.rectangle([0, 0, (c0_x1 - c0_x0) - 1, (c0_y1 - c0_y0) - 1], outline=(235, 65, 55, 255), width=3)
    base_img.paste(card0_overlay, (c0_x0, c0_y0), card0_overlay)

    # =========================================================================
    # CARD 1: DOSSIER VIDÉO (Top-Left: 0.1563, 0.7121, half_w=0.0605, half_h=0.1527)
    # =========================================================================
    c1_x0, c1_y0, c1_x1, c1_y1 = uv_to_pil(0.1563, 0.7121, 0.0605, 0.1527)
    c1_over = Image.new("RGBA", (c1_x1 - c1_x0, c1_y1 - c1_y0), (14, 16, 24, 240))
    c1_draw = ImageDraw.Draw(c1_over)
    c1_draw.rectangle([0, 0, c1_x1 - c1_x0, 36], fill=(225, 25, 35, 255))
    c1_draw.text((14, 8), "VIDEOS · STREAMING", font=font_med_bold, fill=(255, 255, 255, 255))
    
    # 4 mini app badges inside folder
    apps_v = [("NETFLIX", (229, 9, 20)), ("SMARTTUBE", (240, 60, 50)), ("PRIME", (0, 168, 225)), ("DISNEY+", (17, 60, 200))]
    grid_coords = [(12, 48), (120, 48), (12, 180), (120, 180)]
    for idx, (app_name, col) in enumerate(apps_v):
        bx, by = grid_coords[idx]
        bw, bh = 98, 118
        c1_draw.rectangle([bx, by, bx + bw, by + bh], fill=(22, 26, 36, 240), outline=col, width=2)
        c1_draw.rectangle([bx, by + bh - 28, bx + bw, by + bh], fill=col)
        c1_draw.text((bx + 12, by + bh - 22), app_name, font=font_tiny, fill=(255, 255, 255, 255))
        # Center icon symbol
        c1_draw.text((bx + 34, by + 36), "▶", font=font_large, fill=col)
        
    c1_draw.rectangle([0, 0, (c1_x1 - c1_x0) - 1, (c1_y1 - c1_y0) - 1], outline=(240, 148, 50, 255), width=2)
    base_img.paste(c1_over, (c1_x0, c1_y0), c1_over)

    # =========================================================================
    # CARD 2: DOSSIER JEUX (Mid-Left: 0.2891, 0.7121, half_w=0.0605, half_h=0.1527)
    # =========================================================================
    c2_x0, c2_y0, c2_x1, c2_y1 = uv_to_pil(0.2891, 0.7121, 0.0605, 0.1527)
    c2_over = Image.new("RGBA", (c2_x1 - c2_x0, c2_y1 - c2_y0), (14, 16, 24, 240))
    c2_draw = ImageDraw.Draw(c2_over)
    c2_draw.rectangle([0, 0, c2_x1 - c2_x0, 36], fill=(185, 30, 40, 255))
    c2_draw.text((14, 8), "JEUX · 36 TITRES", font=font_med_bold, fill=(255, 255, 255, 255))
    
    # 4 mini game badges inside folder
    games_v = [("DOOM 1993", (220, 45, 35)), ("QUAKE", (200, 120, 40)), ("SOTN", (160, 60, 180)), ("RETRO", (40, 180, 120))]
    for idx, (g_name, col) in enumerate(games_v):
        bx, by = grid_coords[idx]
        bw, bh = 98, 118
        c2_draw.rectangle([bx, by, bx + bw, by + bh], fill=(22, 26, 36, 240), outline=col, width=2)
        c2_draw.rectangle([bx, by + bh - 28, bx + bw, by + bh], fill=col)
        c2_draw.text((bx + 10, by + bh - 22), g_name, font=font_tiny, fill=(255, 255, 255, 255))
        c2_draw.text((bx + 32, by + 36), "🎮", font=font_large, fill=col)
        
    c2_draw.rectangle([0, 0, (c2_x1 - c2_x0) - 1, (c2_y1 - c2_y0) - 1], outline=(240, 148, 50, 255), width=2)
    base_img.paste(c2_over, (c2_x0, c2_y0), c2_over)

    # =========================================================================
    # CARD 4: DOSSIER GAIA (Top-Right: 0.7110, 0.7121, half_w=0.0605, half_h=0.1527)
    # =========================================================================
    c4_x0, c4_y0, c4_x1, c4_y1 = uv_to_pil(0.7110, 0.7121, 0.0605, 0.1527)
    c4_over = Image.new("RGBA", (c4_x1 - c4_x0, c4_y1 - c4_y0), (14, 16, 24, 240))
    c4_draw = ImageDraw.Draw(c4_over)
    c4_draw.rectangle([0, 0, c4_x1 - c4_x0, 36], fill=(30, 140, 120, 255))
    c4_draw.text((14, 8), "MODULES GAIA", font=font_med_bold, fill=(255, 255, 255, 255))
    
    # 4 mini modules
    mods_v = [("AMBILIGHT", (245, 160, 40)), ("TELEMETRIE", (40, 210, 230)), ("2ND ECRAN", (210, 70, 240)), ("AUDIO ZEN", (70, 200, 110))]
    for idx, (m_name, col) in enumerate(mods_v):
        bx, by = grid_coords[idx]
        bw, bh = 98, 118
        c4_draw.rectangle([bx, by, bx + bw, by + bh], fill=(22, 26, 36, 240), outline=col, width=2)
        c4_draw.rectangle([bx, by + bh - 28, bx + bw, by + bh], fill=col)
        c4_draw.text((bx + 8, by + bh - 22), m_name, font=font_tiny, fill=(255, 255, 255, 255))
        c4_draw.text((bx + 34, by + 36), "⚙", font=font_large, fill=col)
        
    c4_draw.rectangle([0, 0, (c4_x1 - c4_x0) - 1, (c4_y1 - c4_y0) - 1], outline=(240, 148, 50, 255), width=2)
    base_img.paste(c4_over, (c4_x0, c4_y0), c4_over)

    # Save PNG and raw RGBA BIN
    png_path = os.path.join(output_dir, "gaia_tex_salon_1920x1080.png")
    bin_path = os.path.join(output_dir, "gaia_tex_salon_1920x1080.bin")
    
    base_img.save(png_path, "PNG")
    raw_bytes = base_img.tobytes()
    with open(bin_path, "wb") as f:
        f.write(raw_bytes)
    print(f"Generated {png_path} ({len(raw_bytes)} bytes)")
    
    # Also save artifact preview for user inspection
    art_path = os.path.join(brain_dir, "gaia_tv_restructured_1080p.jpg")
    base_img.convert("RGB").save(art_path, quality=95)
    print(f"Saved user artifact {art_path}")

if __name__ == "__main__":
    create_os_textures()
