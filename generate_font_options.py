import os
from PIL import Image, ImageDraw, ImageFont

# Canvas 1920x1080 (résolution native TV)
w, h = 1920, 1080
img = Image.new('RGB', (w, h), (14, 16, 22))
draw = ImageDraw.Draw(img)

# Title Header
title_font = ImageFont.truetype('C:/Windows/Fonts/bahnschrift.ttf', 36)
draw.text((70, 45), 'GAIA-TV OS — PROPOSITIONS DE POLICES & TAILLES (CALIBRAGE TV 55" / 3 METRES)', fill=(245, 240, 230), font=title_font)

sub_font = ImageFont.truetype('C:/Windows/Fonts/segoeui.ttf', 19)
draw.text((70, 92), 'Comparatif visuel direct : Titres 30px, Sous-titres 18px, Corps 15px en graisse BOLD / HEAVY pour lisibilite canape optimale.', fill=(160, 175, 195), font=sub_font)

styles = [
    ('Option 1 : BAHNSCHRIFT BOLD', 'C:/Windows/Fonts/bahnschrift.ttf', 'Style Mecha & Manga Shonen', 'Tres percutant, compact et epais. Concu pour le signalement autoroutier allemand (DIN). Lisibilite maximale a longue distance.'),
    ('Option 2 : SEGOE UI BOLD', 'C:/Windows/Fonts/segoeuib.ttf', 'Style Neo-Tokyo Clean', 'Moderne, parfaitement lisse, sobre et elegant. Proche des interfaces consoles next-gen (PS5, Apple TV).'),
    ('Option 3 : TREBUCHET MS BOLD', 'C:/Windows/Fonts/trebucbd.ttf', 'Style Humanist TV', 'Grandes ouvertures de lettres, silhouettes distinctes des caracteres. Tres reposant pour les yeux a 3 metres.'),
    ('Option 4 : VERDANA BOLD', 'C:/Windows/Fonts/verdanab.ttf', 'Style Haute Lisibilite TV', 'Caracteres larges avec fort empattement visuel. Specialement concu pour rester parfaitement lisible sur ecrans TV.')
]

card_w = 420
card_h = 880
start_x = 70
start_y = 140
spacing = 33

for i, (name, font_path, subtitle, desc) in enumerate(styles):
    x = start_x + i * (card_w + spacing)
    y = start_y
    
    # Card Background Glass
    draw.rounded_rectangle([x, y, x + card_w, y + card_h], radius=18, fill=(24, 27, 36), outline=(65, 80, 110), width=2)
    
    # Header strip
    draw.rounded_rectangle([x, y, x + card_w, y + 80], radius=18, fill=(34, 40, 54))
    draw.rectangle([x, y + 60, x + card_w, y + 80], fill=(34, 40, 54))
    
    f_header = ImageFont.truetype(font_path, 20)
    draw.text((x + 20, y + 18), name, fill=(235, 95, 85), font=f_header)
    f_sub = ImageFont.truetype('C:/Windows/Fonts/segoeui.ttf', 14)
    draw.text((x + 20, y + 48), subtitle, fill=(180, 195, 215), font=f_sub)
    
    # Sample 1: Bento Header
    f_title = ImageFont.truetype(font_path, 28)
    f_sub2 = ImageFont.truetype(font_path, 17)
    f_body = ImageFont.truetype(font_path, 14)
    
    cy = y + 105
    draw.text((x + 25, cy), 'Videos & Streaming', fill=(255, 255, 255), font=f_title)
    draw.text((x + 25, cy + 38), '6 Applications 4K HDR', fill=(150, 190, 250), font=f_sub2)
    
    # App items simulation
    apps = [
        ('Netflix', 'Ultra HD * Dolby Vision', (229, 9, 20)),
        ('SmartTube', '4K 60fps * Sans Pub', (255, 0, 0)),
        ('Stremio', 'Flux Torrent & Debrid', (127, 90, 240)),
        ('Kodi', 'Media Center Local', (24, 180, 230))
    ]
            
    cy += 75
    for app_name, app_desc, color in apps:
        draw.rounded_rectangle([x + 20, cy, x + card_w - 20, cy + 54], radius=10, fill=(18, 20, 28), outline=(45, 55, 75), width=1)
        draw.ellipse([x + 30, cy + 13, x + 58, cy + 41], fill=color)
        draw.text((x + 70, cy + 7), app_name, fill=(245, 245, 250), font=ImageFont.truetype(font_path, 18))
        draw.text((x + 70, cy + 30), app_desc, fill=(145, 155, 175), font=ImageFont.truetype(font_path, 13))
        cy += 64
        
    # Sample 2: Telemetry / Games
    cy += 15
    draw.text((x + 25, cy), 'Retro Gaming (36 Jeux)', fill=(255, 255, 255), font=ImageFont.truetype(font_path, 23))
    draw.text((x + 25, cy + 32), 'DOOM 1993 * 60 FPS TBDR', fill=(235, 80, 60), font=f_sub2)
    
    cy += 68
    draw.rounded_rectangle([x + 20, cy, x + card_w - 20, cy + 130], radius=12, fill=(20, 24, 34), outline=(55, 70, 95), width=1)
    draw.text((x + 30, cy + 12), 'Meteo Quebec : -1 C', fill=(255, 255, 255), font=ImageFont.truetype(font_path, 21))
    draw.text((x + 30, cy + 42), 'Neige continue * Vent 15 km/h', fill=(160, 180, 215), font=ImageFont.truetype(font_path, 15))
    draw.text((x + 30, cy + 68), 'Mission Control : RTX 4070 Ti', fill=(100, 225, 120), font=ImageFont.truetype(font_path, 15))
    draw.text((x + 30, cy + 96), 'Latence 1.2 ms * Moonlight 120 FPS', fill=(140, 160, 190), font=ImageFont.truetype(font_path, 13))

    # Notes / Description at bottom
    cy = y + card_h - 110
    draw.line([x + 20, cy, x + card_w - 20, cy], fill=(45, 55, 75), width=1)
    
    # Split desc into 3 lines
    words = desc.split(' ')
    lines = []
    cur = ''
    for w_word in words:
        if len(cur + ' ' + w_word) < 42:
            cur = (cur + ' ' + w_word).strip()
        else:
            lines.append(cur)
            cur = w_word
    if cur:
        lines.append(cur)
        
    for l_idx, line in enumerate(lines[:3]):
        draw.text((x + 22, cy + 12 + l_idx * 22), line, fill=(165, 180, 205), font=ImageFont.truetype('C:/Windows/Fonts/segoeui.ttf', 13))

out_path = r'C:\Users\sangoku\.gemini\antigravity\brain\b8543a5c-aa72-46e8-ad38-2ab6befdbabd\propositions_polices_tv.jpg'
img.save(out_path, quality=95)
print('SUCCESS: Saved comparison to', out_path)
