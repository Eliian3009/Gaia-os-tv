import re

path = r"C:\GAIA-TV\gaia-native\src\solar_globe.rs"
with open(path, "r", encoding="utf-8") as f:
    code = f.read()

# Replace geological_elevation's land_orogeny calculation and return
old_geo = """    float land_orogeny = (lum - 0.25) * 2.4 + andes_spine + rockies + himalayas + alps;

    return mix(ocean_bathymetry * 0.40 - 0.25, land_orogeny, land_mask);
}"""

new_geo = """    // Atténuation douce du relief de luminance sur les calottes de glace polaire
    float polar_cap_zone = clamp((abs(lat_deg) - 62.0) / 18.0, 0.0, 1.0);
    float land_orogeny = (lum - 0.25) * (1.0 - polar_cap_zone * 0.70) * 2.2 + andes_spine + rockies + himalayas + alps;

    return mix(ocean_bathymetry * 0.42 - 0.25, land_orogeny, land_mask);
}"""

# Replace shade_earth
old_shade = """// Rendu complet de la Terre (Surface NASA, Bathymétrie Heezen-Tharp, Relief 3D, Nuages avec ombre portée & Atmosphère - 0 discard TBDR)
vec3 shade_earth(vec3 n, vec3 view_dir, vec3 sun_dir, bool is_flat) {
    vec2 uv = dir_to_uv(n);

    vec3 day_tex   = texture(u_earth_day, uv).rgb;
    vec3 night_tex = texture(u_earth_night, uv).rgb;

    // Détection Océan vs Terre (sur NASA Blue Marble, l'océan a une nette dominante bleue)
    float ocean_mask = clamp((day_tex.b - max(day_tex.r, day_tex.g) * 1.02) * 5.0, 0.0, 1.0);
    float land_mask  = 1.0 - ocean_mask;
    float lum        = dot(day_tex, vec3(0.299, 0.587, 0.114));

    // 1. Modèle géologique unifié & Relief dérivé en espace écran cohérent
    float total_h = geological_elevation(n, ocean_mask, land_mask, lum);
    vec3 bump_normal = n;
    vec2 d_uv = fwidth(uv);
    if (d_uv.x < 0.18) {
        vec3 d_px = dFdx(n);
        vec3 d_py = dFdy(n);
        float dh_x = dFdx(total_h);
        float dh_y = dFdy(total_h);
        float bump_strength = mix(5.0, 9.0, land_mask);
        bump_normal = normalize(n - (d_px * dh_x + d_py * dh_y) * bump_strength);
    }

    // 2. Ombre portée des nuages décalée vers le Soleil (0 discard)
    float cloud_height_offset = 0.032;
    vec3 shadow_sample_dir = normalize(n + sun_dir * cloud_height_offset);
    vec2 shadow_uv = dir_to_uv(shadow_sample_dir);
    float cloud_shadow_amt = cloud_density_at(shadow_uv, u_time);
    float shadow_factor = 1.0 - cloud_shadow_amt * 0.42;

    // Nuages au-dessus de la surface
    vec3 above_cloud_dir = normalize(n + n * 0.012);
    vec2 above_uv = dir_to_uv(above_cloud_dir);
    float cloud_cov = cloud_density_at(above_uv, u_time);

    // Éclairage diurne vectorisé
    float ndotl_raw  = dot(n, sun_dir);
    float ndotl_bump = dot(bump_normal, sun_dir);
    float day_factor = smoothstep(-0.14, 0.14, ndotl_raw); // Transition douce sans coupure brutale
    float diff_relief = clamp(ndotl_bump, 0.0, 1.0);

    // Lueur crépusculaire dorée/orangée de Mie au terminateur
    float twilight = clamp(1.0 - abs(ndotl_raw) / 0.14, 0.0, 1.0);
    vec3 sunset_glow = vec3(1.0, 0.45, 0.15) * (twilight * twilight) * 0.80;

    // Bathymétrie géologique Marie Tharp / Bruce Heezen (Image 3)
    vec3 col_abyss   = vec3(0.015, 0.050, 0.100);
    vec3 col_plains  = vec3(0.035, 0.125, 0.190);
    vec3 col_ridge   = vec3(0.075, 0.210, 0.290);
    vec3 col_shelf   = vec3(0.120, 0.350, 0.440);
    float coastal_t  = clamp(day_tex.g * 2.2, 0.0, 1.0);
    float t_depth    = clamp((total_h + 0.30) * 2.5, 0.0, 1.0);
    vec3 ocean_base  = mix(mix(col_abyss, col_plains, smoothstep(0.0, 0.5, t_depth)),
                           mix(col_plains, col_ridge, smoothstep(0.5, 1.0, t_depth)),
                           t_depth);
    vec3 ocean_col   = mix(ocean_base, col_shelf, coastal_t * 0.85);

    // Calottes polaires géographiques (Arctique / Groenland / Antarctique)
    float polar_cap = smoothstep(0.18, 0.08, uv.y) + smoothstep(0.82, 0.92, uv.y);
    vec3 surface = mix(day_tex * 1.08, ocean_col, ocean_mask * 0.90);
    surface = mix(surface, vec3(0.96, 0.98, 1.0), polar_cap * 0.92);

    // Spéculaire océanique nette et brillante sur l'eau (reflet sur la surface de l'eau n)
    vec3 half_v = normalize(sun_dir + view_dir);
    float spec = pow(max(dot(n, half_v), 0.0), 64.0) * ocean_mask * (1.0 - cloud_cov * 0.85) * day_factor;
    vec3 spec_col = mix(vec3(0.95, 0.98, 1.0), vec3(1.0, 0.82, 0.55), twilight);

    // Villes nocturnes isolées (seules les véritables villes brillent, nuit noire naturelle)
    float night_factor = 1.0 - day_factor;
    float city_mask = smoothstep(0.10, 0.32, max(night_tex.r, max(night_tex.g, night_tex.b)));
    vec3 city_lights = night_tex * vec3(1.85, 1.35, 0.70) * city_mask * night_factor * (1.0 - cloud_shadow_amt * 0.50) * 3.20;
    vec3 night_ambient = surface * vec3(0.015, 0.025, 0.040);

    // Éclairage physique naturel (Alpenglow doux sur neige/reliefs, 0 aplat orangé)
    vec3 sun_col = mix(vec3(1.0, 0.98, 0.95), vec3(1.0, 0.52, 0.22), twilight * 0.75);
    vec3 ambient_light = mix(vec3(0.015, 0.025, 0.040), vec3(0.05, 0.08, 0.14), day_factor);
    vec3 lit_surface = surface * (ambient_light + sun_col * diff_relief * shadow_factor)
                     + spec_col * spec * 0.85 * shadow_factor;

    vec3 col = mix(night_ambient + city_lights, lit_surface, day_factor);"""

new_shade = """// Rendu complet de la Terre (Surface NASA, Bathymétrie Heezen-Tharp, Relief 3D, Nuages avec ombre portée & Atmosphère - 0 discard TBDR)
vec3 shade_earth(vec3 n, vec3 view_dir, vec3 sun_dir, bool is_flat) {
    vec2 uv = dir_to_uv(n);

    vec3 day_tex   = texture(u_earth_day, uv).rgb;
    vec3 night_tex = texture(u_earth_night, uv).rgb;

    // Détection Océan vs Terre (sur NASA Blue Marble, l'océan a une nette dominante bleue)
    float ocean_mask = clamp((day_tex.b - max(day_tex.r, day_tex.g) * 1.02) * 5.0, 0.0, 1.0);
    float land_mask  = 1.0 - ocean_mask;
    float lum        = dot(day_tex, vec3(0.299, 0.587, 0.114));

    // 1. Modèle géologique unifié & Relief dérivé en espace écran cohérent (TBDR & SIMD vectoriel)
    float total_h = geological_elevation(n, ocean_mask, land_mask, lum);
    
    // Gradient régulier sans discontinuité polaire ni couture de méridien
    vec3 d_px = dFdx(n);
    vec3 d_py = dFdy(n);
    float dh_x = clamp(dFdx(total_h), -0.12, 0.12);
    float dh_y = clamp(dFdy(total_h), -0.12, 0.12);

    // Calottes polaires géographiques (Arctique / Groenland / Antarctique)
    float polar_cap = clamp(smoothstep(0.20, 0.08, uv.y) + smoothstep(0.80, 0.90, uv.y), 0.0, 1.0);

    // Relief adouci sur les calottes de glace pour préserver la douceur glaciaire
    float bump_strength = mix(mix(4.5, 7.5, land_mask), 1.2, polar_cap);
    vec3 bump_normal = normalize(n - (d_px * dh_x + d_py * dh_y) * bump_strength);

    // 2. Ombre portée des nuages décalée vers le Soleil (0 discard)
    float cloud_height_offset = 0.032;
    vec3 shadow_sample_dir = normalize(n + sun_dir * cloud_height_offset);
    vec2 shadow_uv = dir_to_uv(shadow_sample_dir);
    float cloud_shadow_amt = cloud_density_at(shadow_uv, u_time);
    float shadow_factor = 1.0 - cloud_shadow_amt * 0.42;

    // Nuages au-dessus de la surface
    vec3 above_cloud_dir = normalize(n + n * 0.012);
    vec2 above_uv = dir_to_uv(above_cloud_dir);
    float cloud_cov = cloud_density_at(above_uv, u_time);

    // Éclairage diurne vectorisé (4 SIMD lanes)
    float ndotl_raw  = dot(n, sun_dir);
    float ndotl_bump = dot(bump_normal, sun_dir);
    float day_factor = smoothstep(-0.14, 0.14, ndotl_raw); // Transition crépusculaire douce
    float diff_relief = clamp(ndotl_bump, 0.0, 1.0);

    // Lueur crépusculaire dorée/orangée de Mie au terminateur
    float twilight = clamp(1.0 - abs(ndotl_raw) / 0.14, 0.0, 1.0);

    // Bathymétrie géologique Marie Tharp / Bruce Heezen (Image 3)
    vec3 col_abyss   = vec3(0.015, 0.050, 0.100);
    vec3 col_plains  = vec3(0.035, 0.125, 0.190);
    vec3 col_ridge   = vec3(0.075, 0.210, 0.290);
    vec3 col_shelf   = vec3(0.120, 0.350, 0.440);
    float coastal_t  = clamp(day_tex.g * 2.2, 0.0, 1.0);
    float t_depth    = clamp((total_h + 0.30) * 2.5, 0.0, 1.0);
    vec3 ocean_base  = mix(mix(col_abyss, col_plains, smoothstep(0.0, 0.5, t_depth)),
                           mix(col_plains, col_ridge, smoothstep(0.5, 1.0, t_depth)),
                           t_depth);
    vec3 ocean_col   = mix(ocean_base, col_shelf, coastal_t * 0.85);

    vec3 surface = mix(day_tex * 1.08, ocean_col, ocean_mask * 0.90);
    vec3 polar_snow = vec3(0.96, 0.98, 1.0);
    surface = mix(surface, polar_snow, polar_cap * 0.95);

    // Spéculaire océanique nette et brillante sur l'eau (reflet sur la surface de l'eau n)
    vec3 half_v = normalize(sun_dir + view_dir);
    float spec = pow(max(dot(n, half_v), 0.0), 64.0) * ocean_mask * (1.0 - cloud_cov * 0.85) * (1.0 - polar_cap * 0.90) * day_factor;
    vec3 spec_col = mix(vec3(0.95, 0.98, 1.0), vec3(1.0, 0.82, 0.55), twilight);

    // Villes nocturnes isolées (seules les véritables villes habitées brillent, exclusion stricte des pôles/glaciers)
    float night_factor = 1.0 - day_factor;
    float city_raw = max(night_tex.r, max(night_tex.g, night_tex.b));
    float city_mask = smoothstep(0.18, 0.42, city_raw) * (1.0 - clamp(polar_cap * 1.5, 0.0, 1.0));
    vec3 city_lights = night_tex * vec3(1.85, 1.35, 0.70) * city_mask * night_factor * (1.0 - cloud_shadow_amt * 0.50) * 3.20;
    
    // Ambiance nocturne : ciel stellaire et lueur céleste bleue sur neige/glace, obscurité naturelle sur terres
    vec3 night_ambient = mix(surface * vec3(0.012, 0.020, 0.035), polar_snow * vec3(0.040, 0.065, 0.100), polar_cap * 0.90);

    // Éclairage physique naturel (Alpenglow doux sur neige/reliefs, 0 aplat orangé)
    vec3 sun_col = mix(vec3(1.0, 0.98, 0.95), vec3(1.0, 0.52, 0.22), twilight * 0.75);
    vec3 ambient_light = mix(vec3(0.015, 0.025, 0.040), vec3(0.05, 0.08, 0.14), day_factor);
    vec3 lit_surface = surface * (ambient_light + sun_col * diff_relief * shadow_factor)
                     + spec_col * spec * 0.85 * shadow_factor;

    vec3 col = mix(night_ambient + city_lights, lit_surface, day_factor);"""

code_norm = code.replace("\r\n", "\n")
old_geo_norm = old_geo.replace("\r\n", "\n")
new_geo_norm = new_geo.replace("\r\n", "\n")
old_shade_norm = old_shade.replace("\r\n", "\n")
new_shade_norm = new_shade.replace("\r\n", "\n")

if old_geo_norm in code_norm and old_shade_norm in code_norm:
    code_norm = code_norm.replace(old_geo_norm, new_geo_norm)
    code_norm = code_norm.replace(old_shade_norm, new_shade_norm)
    with open(path, "w", encoding="utf-8") as f:
        f.write(code_norm)
    print("SUCCESS: solar_globe.rs updated successfully!")
else:
    print(f"FAILED: old_geo match={old_geo_norm in code_norm}, old_shade match={old_shade_norm in code_norm}")
