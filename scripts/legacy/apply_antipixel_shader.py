import re

path = r'C:\GAIA-TV\gaia-native\src\renderer.rs'
with open(path, 'r', encoding='utf-8') as f:
    content = f.read()

with open(r'C:\GAIA-TV\gaia-native\apply_glass_folders_and_build.ps1', 'r', encoding='utf-8') as f:
    ps_content = f.read()

frag_match = re.search(r'(pub const LIVE_LANDSCAPE_FRAG: &str = r#"#version 300 es.*?"#;)', ps_content, re.DOTALL)
if frag_match:
    new_frag = frag_match.group(1)
    # Apply anti-pixel adjustments
    new_frag = new_frag.replace('vec2(170.0, 95.0)', 'vec2(420.0, 236.0)')
    new_frag = new_frag.replace('vec2(uv.x * 16.0, z_persp * 2.4 - u_time * 0.65)', 'vec2(uv.x * 48.0, z_persp * 5.5 - u_time * 0.65)')
    new_frag = new_frag.replace('(vnoise(wave_uv) - 0.5) * 0.014 * smoothstep(0.0, 0.35, depth)', '(vnoise(wave_uv) - 0.5) * 0.008 * smoothstep(0.0, 0.35, depth)')
    new_frag = new_frag.replace('(vnoise(wave_uv * 1.7 + vec2(3.1, u_time * 0.4)) - 0.5) * 0.018 * depth', '(vnoise(wave_uv * 1.7 + vec2(3.1, u_time * 0.4)) - 0.5) * 0.010 * depth')
    new_frag = new_frag.replace('vnoise(bp * vec2(32.0, 24.0) + vec2(0.0, sway * 6.0))', 'vnoise(bp * vec2(78.0, 54.0) + vec2(0.0, sway * 12.0))')
    new_frag = new_frag.replace('smoothstep(0.32, 0.58, petals)', 'smoothstep(0.49, 0.72, petals)')
    new_frag = new_frag.replace('float sc = 32.0;', 'float sc = 58.0;')

    content = re.sub(r'pub const LIVE_LANDSCAPE_FRAG: &str = r#"#version 300 es.*?"#;', new_frag, content, count=1, flags=re.DOTALL)
    with open(path, 'w', encoding='utf-8') as f:
        f.write(content)
    print('SUCCESS: LIVE_LANDSCAPE_FRAG replaced in renderer.rs with anti-pixel version!')
else:
    print('Error: shader pattern not found in ps1')
