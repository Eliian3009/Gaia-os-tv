import os
import numpy as np
from PIL import Image, ImageDraw, ImageFont

def compose():
    brain_dir = r"C:\Users\sangoku\.gemini\antigravity\brain\b8543a5c-aa72-46e8-ad38-2ab6befdbabd"
    src_dir = r"C:\GAIA-TV\gaia-native\src"
    
    salon_src_path = os.path.join(brain_dir, "perfect_raw_salon_screen.jpg")
    zen_src_path = os.path.join(brain_dir, "perfect_raw_zen_screen.jpg")
    
    # 1. SALON SCREEN
    salon_img = Image.open(salon_src_path).convert("RGBA")
    draw = ImageDraw.Draw(salon_img)
    
    # Load fonts
    try:
        f_title = ImageFont.truetype("arialbd.ttf", 22)
        f_sub = ImageFont.truetype("arial.ttf", 15)
        f_bold = ImageFont.truetype("arialbd.ttf", 17)
        f_small = ImageFont.truetype("arial.ttf", 13)
        f_tiny = ImageFont.truetype("arial.ttf", 11)
        f_cal_head = ImageFont.truetype("arialbd.ttf", 20)
        f_icon = ImageFont.truetype("segoeui.ttf", 28)
    except:
        f_title = ImageFont.load_default()
        f_sub = ImageFont.load_default()
        f_bold = ImageFont.load_default()
        f_small = ImageFont.load_default()
        f_tiny = ImageFont.load_default()
        f_cal_head = ImageFont.load_default()
        f_icon = ImageFont.load_default()

    # =========================================================================
    # A. CENTER CARD: GOOGLE CALENDAR & METEO QUEBEC 3 JOURS
    # Bounding Box: [740, 175, 1180, 945]
    # =========================================================================
    c_x0, c_y0, c_x1, c_y1 = 740, 175, 1180, 945
    card_w, card_h = c_x1 - c_x0, c_y1 - c_y0
    
    center_overlay = Image.new("RGBA", (card_w, card_h), (14, 16, 22, 255))
    cdraw = ImageDraw.Draw(center_overlay)
    
    # Header: Google Calendar
    cdraw.rectangle([0, 0, card_w, 54], fill=(24, 28, 42, 255))
    cdraw.text((20, 15), "AGENDA · julien.dlh@gmail.com", font=f_cal_head, fill=(245, 248, 255, 255))
    cdraw.line([(0, 54), (card_w, 54)], fill=(70, 85, 120, 255), width=2)
    
    # Julien's real appointments
    events = [
        ("Dim 22 Nov · 20:00", "Nettoyage offre emploi", "Automatisme Gmail"),
        ("Mar 24 Nov · 15:00", "Rencontre avec Chloé", "12227 Rue de L'Hôpital, QC"),
        ("Mer 09 Déc · 08:45", "Aide alimentaire", "Québec Centre"),
        ("Lun 14 Déc · 14:40", "Psychiatre", "Clinique Médicale Québec"),
    ]
    
    ey = 70
    for date_str, title_str, loc_str in events:
        cdraw.rectangle([16, ey, card_w - 16, ey + 68], fill=(22, 26, 36, 255), outline=(50, 60, 85, 255), width=1)
        # Left accent pill
        cdraw.rectangle([16, ey, 22, ey + 68], fill=(235, 110, 45, 255))
        cdraw.text((32, ey + 6), date_str, font=f_small, fill=(245, 175, 95, 255))
        cdraw.text((32, ey + 26), title_str, font=f_bold, fill=(255, 255, 255, 255))
        cdraw.text((32, ey + 48), loc_str, font=f_tiny, fill=(175, 182, 198, 255))
        ey += 78

    # Separation bar for weather
    w_top = ey + 10
    cdraw.line([(16, w_top), (card_w - 16, w_top)], fill=(65, 80, 115, 255), width=2)
    cdraw.text((20, w_top + 10), "MÉTÉO QUÉBEC · 3 JOURS", font=f_bold, fill=(100, 210, 255, 255))
    
    # 3 Days stacked
    weather_days = [
        ("Aujourd'hui", "11°C / 2°C", "Ciel Dégagé ☀"),
        ("Demain", "09°C / 1°C", "Nuageux ☁"),
        ("Après-demain", "10°C / 1°C", "Nuageux ☁"),
    ]
    
    wy = w_top + 42
    for day_label, temps, cond in weather_days:
        cdraw.rectangle([16, wy, card_w - 16, wy + 52], fill=(18, 22, 32, 255), outline=(45, 55, 80, 255), width=1)
        cdraw.text((32, wy + 16), day_label, font=f_bold, fill=(245, 245, 250, 255))
        cdraw.text((185, wy + 16), temps, font=f_bold, fill=(255, 205, 90, 255))
        cdraw.text((305, wy + 17), cond, font=f_small, fill=(180, 220, 255, 255))
        wy += 60

    # Liseré rouge carmin héroïque
    cdraw.rectangle([0, 0, card_w - 1, card_h - 1], outline=(235, 60, 50, 255), width=4)
    salon_img.paste(center_overlay, (c_x0, c_y0))

    # =========================================================================
    # B. CARD 1: DOSSIER VIDÉOS (Netflix tile: [184, 440, 420, 660])
    # =========================================================================
    v_x0, v_y0, v_x1, v_y1 = 184, 440, 420, 660
    v_w, v_h = v_x1 - v_x0, v_y1 - v_y0
    v_over = Image.new("RGBA", (v_w, v_h), (16, 18, 26, 255))
    vdraw = ImageDraw.Draw(v_over)
    
    # Card background & header
    vdraw.rectangle([0, 0, v_w, 40], fill=(225, 25, 35, 255))
    vdraw.text((16, 10), "VIDEOS · VOD", font=f_title, fill=(255, 255, 255, 255))
    
    # 4 mini app tiles
    apps_v = [("NETFLIX", (229, 9, 20)), ("SMARTTUBE", (240, 60, 50)), ("PRIME", (0, 168, 225)), ("DISNEY+", (17, 60, 200))]
    v_coords = [(12, 52), (124, 52), (12, 134), (124, 134)]
    for idx, (app_name, col) in enumerate(apps_v):
        bx, by = v_coords[idx]
        bw, bh = 100, 72
        vdraw.rectangle([bx, by, bx + bw, by + bh], fill=(24, 28, 40, 255), outline=col, width=2)
        vdraw.rectangle([bx, by + bh - 22, bx + bw, by + bh], fill=col)
        vdraw.text((bx + 8, by + bh - 18), app_name, font=f_tiny, fill=(255, 255, 255, 255))
        vdraw.text((bx + 38, by + 12), "▶", font=f_bold, fill=col)
        
    vdraw.rectangle([0, 0, v_w - 1, v_h - 1], outline=(240, 148, 50, 255), width=2)
    salon_img.paste(v_over, (v_x0, v_y0))

    # =========================================================================
    # C. CARD 2: DOSSIER JEUX (YouTube tile: [444, 440, 680, 660])
    # =========================================================================
    g_x0, g_y0, g_x1, g_y1 = 444, 440, 680, 660
    g_w, g_h = g_x1 - g_x0, g_y1 - g_y0
    g_over = Image.new("RGBA", (g_w, g_h), (16, 18, 26, 255))
    gdraw = ImageDraw.Draw(g_over)
    
    gdraw.rectangle([0, 0, g_w, 40], fill=(185, 35, 45, 255))
    gdraw.text((16, 10), "JEUX · 36 TITRES", font=f_title, fill=(255, 255, 255, 255))
    
    games_v = [("DOOM 1993", (220, 45, 35)), ("QUAKE", (200, 120, 40)), ("SOTN", (160, 60, 180)), ("RETRO", (40, 180, 120))]
    for idx, (g_name, col) in enumerate(games_v):
        bx, by = v_coords[idx]
        bw, bh = 100, 72
        gdraw.rectangle([bx, by, bx + bw, by + bh], fill=(24, 28, 40, 255), outline=col, width=2)
        gdraw.rectangle([bx, by + bh - 22, bx + bw, by + bh], fill=col)
        gdraw.text((bx + 6, by + bh - 18), g_name, font=f_tiny, fill=(255, 255, 255, 255))
        gdraw.text((bx + 38, by + 12), "🎮", font=f_bold, fill=col)
        
    gdraw.rectangle([0, 0, g_w - 1, g_h - 1], outline=(240, 148, 50, 255), width=2)
    salon_img.paste(g_over, (g_x0, g_y0))

    # =========================================================================
    # D. CARD 4: DOSSIER GAIA (Disney+ tile: [1240, 440, 1476, 660])
    # =========================================================================
    m_x0, m_y0, m_x1, m_y1 = 1240, 440, 1476, 660
    m_w, m_h = m_x1 - m_x0, m_y1 - m_y0
    m_over = Image.new("RGBA", (m_w, m_h), (16, 18, 26, 255))
    mdraw = ImageDraw.Draw(m_over)
    
    mdraw.rectangle([0, 0, m_w, 40], fill=(30, 140, 120, 255))
    mdraw.text((16, 10), "MODULES GAIA", font=f_title, fill=(255, 255, 255, 255))
    
    mods_v = [("AMBILIGHT", (245, 160, 40)), ("TELEMETRIE", (40, 210, 230)), ("2ND ECRAN", (210, 70, 240)), ("AUDIO ZEN", (70, 200, 110))]
    for idx, (m_name, col) in enumerate(mods_v):
        bx, by = v_coords[idx]
        bw, bh = 100, 72
        mdraw.rectangle([bx, by, bx + bw, by + bh], fill=(24, 28, 40, 255), outline=col, width=2)
        mdraw.rectangle([bx, by + bh - 22, bx + bw, by + bh], fill=col)
        mdraw.text((bx + 6, by + bh - 18), m_name, font=f_tiny, fill=(255, 255, 255, 255))
        mdraw.text((bx + 38, by + 12), "⚙", font=f_bold, fill=col)
        
    mdraw.rectangle([0, 0, m_w - 1, m_h - 1], outline=(240, 148, 50, 255), width=2)
    salon_img.paste(m_over, (m_x0, m_y0))

    # Save Salon textures:
    # 1. Right side up PNG (for review / artifact)
    salon_png = os.path.join(src_dir, "gaia_tex_salon_1920x1080.png")
    salon_img.save(salon_png, "PNG")
    
    # 2. FLIPPED BIN for OpenGL (so OpenGL displays it right side up!)
    salon_bin = os.path.join(src_dir, "gaia_tex_salon_1920x1080.bin")
    salon_gl = salon_img.transpose(Image.FLIP_TOP_BOTTOM)
    with open(salon_bin, "wb") as f:
        f.write(salon_gl.tobytes())
    print("Salon texture saved (PNG and FLIPPED BIN)")

    # 2. ZEN CHALKBOARD SCREEN
    zen_img = Image.open(zen_src_path).convert("RGBA")
    zen_png = os.path.join(src_dir, "gaia_tex_zen_1920x1080.png")
    zen_img.save(zen_png, "PNG")
    
    zen_bin = os.path.join(src_dir, "gaia_tex_zen_1920x1080.bin")
    zen_gl = zen_img.transpose(Image.FLIP_TOP_BOTTOM)
    with open(zen_bin, "wb") as f:
        f.write(zen_gl.tobytes())
    print("Zen texture saved (PNG and FLIPPED BIN)")

    # Also save artifact previews for user
    salon_img.convert("RGB").save(os.path.join(brain_dir, "preview_salon_corrected.jpg"), quality=95)
    zen_img.convert("RGB").save(os.path.join(brain_dir, "preview_zen_corrected.jpg"), quality=95)
    print("User artifact previews saved successfully!")

if __name__ == "__main__":
    compose()
