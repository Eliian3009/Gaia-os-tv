import re

with open(r'C:\GAIA-TV\gaia-native\apply_glass_folders_and_build.ps1', 'r', encoding='utf-8') as f:
    ps1 = f.read()

# Update $newGlassFrag inside apply_glass_folders_and_build.ps1
with open(r'C:\GAIA-TV\gaia-native\src\renderer.rs', 'r', encoding='utf-8') as f:
    rend = f.read()

m_glass = re.search(r'pub const GLASS_CARD_FRAG: &str = r#"(.*?)"#;', rend, re.DOTALL)
m_land = re.search(r'pub const LIVE_LANDSCAPE_FRAG: &str = r#"(.*?)"#;', rend, re.DOTALL)

if m_glass and m_land:
    glass_content = m_glass.group(0)
    land_content = m_land.group(0)
    
    # Replace newGlassFrag in ps1
    ps1 = re.sub(r'(?s)\$newGlassFrag = @\'.*?\'@', f"$newGlassFrag = @'\n{glass_content}\n'@", ps1)
    
    # Check if newLandscapeFrag is in ps1, if not add it
    if '$newLandscapeFrag' not in ps1:
        injection = f"""$newLandscapeFrag = @'\n{land_content}\n'@\n$rendCode = [regex]::Replace($rendCode, '(?s)pub const LIVE_LANDSCAPE_FRAG: &str = r#\".*?\"#;', $newLandscapeFrag)\n"""
        ps1 = ps1.replace('$rendCode = [regex]::Replace($rendCode, \'(?s)pub const GLASS_CARD_FRAG: &str = r#".*?"#;\', $newGlassFrag)',
                          '$rendCode = [regex]::Replace($rendCode, \'(?s)pub const GLASS_CARD_FRAG: &str = r#".*?"#;\', $newGlassFrag)\r\n' + injection)
    else:
        ps1 = re.sub(r'(?s)\$newLandscapeFrag = @\'.*?\'@', f"$newLandscapeFrag = @'\n{land_content}\n'@", ps1)

with open(r'C:\GAIA-TV\gaia-native\apply_glass_folders_and_build.ps1', 'w', encoding='utf-8', newline='\r\n') as f:
    f.write(ps1)

print('Updated apply_glass_folders_and_build.ps1 successfully!')
