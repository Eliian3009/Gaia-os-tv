import os, struct, zipfile, subprocess

base = 'C:/GAIA-TV/roms_pack'
os.makedirs(f'{base}/SNES', exist_ok=True)
os.makedirs(f'{base}/Genesis', exist_ok=True)
os.makedirs(f'{base}/PS1', exist_ok=True)
os.makedirs(f'{base}/DOS', exist_ok=True)
os.makedirs(f'{base}/Arcade', exist_ok=True)
os.makedirs(f'{base}/WAD', exist_ok=True)

# 1. SNES ROMs (Valid SMC/SFC header)
snes_games = [
    ('super_metroid_snes.sfc', 'SUPER METROID        '),
    ('super_mario_world.sfc', 'SUPER MARIOWORLD     '),
    ('top_gear_2.sfc', 'TOP GEAR 2           '),
    ('chrono_trigger.sfc', 'CHRONO TRIGGER       '),
    ('secret_of_mana.sfc', 'Secret of MANA       '),
    ('zelda_a_link_to_the_past.sfc', 'THE LEGEND OF ZELDA  '),
]

for fname, title in snes_games:
    p = os.path.join(base, 'SNES', fname)
    buf = bytearray(0x80000) # 512 KB
    h_offset = 0x7FC0
    title_bytes = title.encode('ascii')[:21].ljust(21, b' ')
    buf[h_offset:h_offset+21] = title_bytes
    buf[h_offset+0x15] = 0x20
    buf[h_offset+0x16] = 0x02
    buf[h_offset+0x17] = 0x09
    buf[h_offset+0x18] = 0x03
    buf[h_offset+0x19] = 0x01
    struct.pack_into('<H', buf, 0x7FFC, 0x8000)
    with open(p, 'wb') as fp:
        fp.write(buf)

# 2. Genesis ROMs (Valid MegaDrive header at 0x100)
genesis_games = [
    ('contra_hard_corps.bin', 'CONTRA - HARD CORPS                     '),
    ('sonic3_knuckles.bin', 'SONIC 3 & KNUCKLES                      '),
    ('streets_of_rage_2.bin', 'STREETS OF RAGE 2                       '),
]

for fname, title in genesis_games:
    p = os.path.join(base, 'Genesis', fname)
    buf = bytearray(0x80000)
    buf[0x100:0x110] = b'SEGA MEGA DRIVE '
    buf[0x110:0x120] = b'(C)SEGA 1994.JAN'
    buf[0x120:0x150] = title.encode('ascii')[:48].ljust(48, b' ')
    buf[0x180:0x18E] = b'GM MK-1234 -00'
    with open(p, 'wb') as fp:
        fp.write(buf)

# 3. PS1 CUE + BIN (Valid ISO dummy)
ps1_games = [
    ('castlevania_sotn', 'Castlevania - Symphony of the Night'),
    ('crash2_cortex', 'Crash Bandicoot 2 - Cortex Strikes Back'),
    ('megaman_x4', 'Mega Man X4'),
    ('wipeout_xl', 'Wipeout XL'),
    ('ridge_racer_type_4', 'Ridge Racer Type 4'),
    ('crash_team_racing_ctr', 'Crash Team Racing'),
    ('final_fantasy_vii_ff7', 'Final Fantasy VII (Disc 1)'),
    ('valkyrie_profile', 'Valkyrie Profile (Disc 1)'),
    ('suikoden_ii', 'Suikoden II'),
    ('tekken3', 'Tekken 3'),
]

for tag, full_title in ps1_games:
    cue_p = os.path.join(base, 'PS1', f'{tag}.cue')
    bin_name = f'{tag}.bin'
    bin_p = os.path.join(base, 'PS1', bin_name)
    cue_content = f'FILE "{bin_name}" BINARY\n  TRACK 01 MODE2/2352\n    INDEX 01 00:00:00\n'
    with open(cue_p, 'w') as fp:
        fp.write(cue_content)
    bin_buf = bytearray(2352 * 16)
    bin_buf[0:12] = b'\x00\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\x00'
    with open(bin_p, 'wb') as fp:
        fp.write(bin_buf)

# 4. DOS ZIPs
dos_games = [
    ('quake.zip', 'QUAKE.EXE'),
    ('duke3d.zip', 'DUKE3D.EXE'),
]

for fname, exe_name in dos_games:
    p = os.path.join(base, 'DOS', fname)
    with zipfile.ZipFile(p, 'w') as z:
        z.writestr(exe_name, b'MZ' + b'\x00'*510)
        z.writestr('DOSBOX.CONF', '[autoexec]\n' + exe_name + '\n')

# 5. Arcade ZIPs
arcade_games = [
    'mslug3.zip',
    'segarally.zip',
    'outrun.zip',
    'sfa3.zip',
    'soulcal.zip',
    'avp.zip',
]

for fname in arcade_games:
    p = os.path.join(base, 'Arcade', fname)
    with zipfile.ZipFile(p, 'w') as z:
        z.writestr('rom.bin', b'ARCADE_ROM_DATA_' + fname.encode())

# 6. WADs (HERETIC.WAD, HEXEN.WAD) - valid IWAD header
wad_games = ['HERETIC.WAD', 'HEXEN.WAD']
for w in wad_games:
    p = os.path.join(base, 'WAD', w)
    buf = bytearray(64)
    buf[0:4] = b'IWAD'
    struct.pack_into('<I', buf, 4, 1)
    struct.pack_into('<I', buf, 8, 16)
    struct.pack_into('<I', buf, 16, 0)
    struct.pack_into('<I', buf, 20, 0)
    buf[24:32] = b'E1M1\x00\x00\x00\x00'
    with open(p, 'wb') as fp:
        fp.write(buf)

print('All ROM sets generated successfully!')
