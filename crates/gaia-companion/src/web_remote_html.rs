//! GAIA-TV OS — Interface Web Compagnon (:8080)
//! Design matériel épuré (châssis aluminium anodisé, D-Pad circulaire tactile, onglets dédiés).

#[allow(clippy::too_many_arguments)]
pub fn render_remote_page(
    h: u32,
    m: u32,
    temp: f32,
    free_ram: u32,
    sun_el: f32,
    rec_title: &str,
    rec_sub: &str,
    tv_ip: &str,
    game_buttons: &str,
) -> String {
    format!(
                "<!DOCTYPE html><html lang='fr'><head><meta charset='utf-8'><meta name='viewport' content='width=device-width,initial-scale=1,user-scalable=no'>\
                <title>GAIA-TV · Télécommande</title><link rel='manifest' href='/manifest.webmanifest'>\
                <style>\
                :root{{--bg:#0b0d11;--chassis:#14171f;--surface:#1a1e28;--surface2:#222734;--line:rgba(255,255,255,0.08);--line2:rgba(255,255,255,0.14);--txt:#eef2f7;--muted:#8a94a6;--amber:#e5a93c;--mint:#34d399;--red:#f87171}}\
                *{{box-sizing:border-box;-webkit-tap-highlight-color:transparent}}\
                body{{background:radial-gradient(circle at 50% 0%,#1a1f2b 0%,#0b0d11 68%);color:var(--txt);font-family:-apple-system,BlinkMacSystemFont,'SF Pro Text','Segoe UI',Roboto,sans-serif;margin:0;padding:12px 10px 76px;min-height:100vh}}\
                .remote{{max-width:410px;margin:0 auto;background:linear-gradient(180deg,#181c26 0%,#11141b 100%);border:1px solid var(--line2);border-radius:30px;padding:14px 14px 18px;box-shadow:0 24px 60px rgba(0,0,0,0.65),inset 0 1px 0 rgba(255,255,255,0.09)}}\
                .oled{{background:#080a0e;border:1px solid rgba(255,255,255,0.09);border-radius:18px;padding:11px 13px;margin-bottom:12px;box-shadow:inset 0 2px 8px rgba(0,0,0,0.75)}}\
                .oled-top{{display:flex;align-items:center;justify-content:space-between;margin-bottom:8px}}\
                .brand{{display:flex;align-items:center;gap:7px;font-weight:700;font-size:13px;letter-spacing:0.8px;text-transform:uppercase;color:#f8fafc}}\
                .led{{width:7px;height:7px;border-radius:50%;background:var(--mint);box-shadow:0 0 8px var(--mint)}}\
                .clk{{font-variant-numeric:tabular-nums;font-weight:700;font-size:14px;color:var(--amber)}}\
                .oled-stats{{display:grid;grid-template-columns:repeat(3,1fr);gap:6px}}\
                .ostat{{background:rgba(255,255,255,0.03);border:1px solid rgba(255,255,255,0.05);border-radius:10px;padding:5px 6px;text-align:center}}\
                .ostat small{{display:block;font-size:9px;color:var(--muted);text-transform:uppercase;letter-spacing:0.6px}}\
                .ostat b{{font-size:12px;font-variant-numeric:tabular-nums;color:#e2e8f0}}\
                .oled-sub{{margin-top:8px;padding-top:7px;border-top:1px solid rgba(255,255,255,0.06);font-size:11px;color:var(--muted);display:flex;justify-content:space-between;gap:8px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}}\
                .oled-sub b{{color:#cbd5e1;font-weight:600}}\
                .tabs{{display:grid;grid-template-columns:repeat(4,1fr);gap:4px;background:#0d1016;padding:4px;border-radius:14px;border:1px solid var(--line);margin-bottom:14px}}\
                .tab{{border:none;background:transparent;color:var(--muted);font-size:11px;font-weight:600;padding:8px 4px;border-radius:10px;cursor:pointer;transition:background 0.15s,color 0.15s}}\
                .tab.active{{background:var(--surface2);color:#fff;box-shadow:inset 0 1px 0 rgba(255,255,255,0.10),0 2px 6px rgba(0,0,0,0.35)}}\
                .pane{{display:none}}.pane.active{{display:block}}\
                .wheel-wrap{{display:flex;flex-direction:column;align-items:center;margin:4px 0 14px}}\
                .wheel{{position:relative;width:214px;height:214px;border-radius:50%;background:radial-gradient(circle at 50% 35%,#252a38 0%,#151922 72%,#10131a 100%);border:1px solid rgba(255,255,255,0.12);box-shadow:0 14px 32px rgba(0,0,0,0.55),inset 0 2px 3px rgba(255,255,255,0.08),inset 0 -4px 10px rgba(0,0,0,0.6);display:flex;align-items:center;justify-content:center}}\
                .wbtn{{position:absolute;background:transparent;border:none;color:#cbd5e1;font-size:18px;font-weight:700;width:62px;height:62px;border-radius:50%;cursor:pointer;display:flex;align-items:center;justify-content:center;transition:transform 0.08s,color 0.12s,background 0.12s}}\
                .wbtn:active{{transform:scale(0.9);color:#fff;background:rgba(255,255,255,0.08)}}\
                .w-up{{top:6px;left:50%;transform:translateX(-50%)}}.w-up:active{{transform:translateX(-50%) scale(0.9)}}\
                .w-dn{{bottom:6px;left:50%;transform:translateX(-50%)}}.w-dn:active{{transform:translateX(-50%) scale(0.9)}}\
                .w-lt{{left:6px;top:50%;transform:translateY(-50%)}}.w-lt:active{{transform:translateY(-50%) scale(0.9)}}\
                .w-rt{{right:6px;top:50%;transform:translateY(-50%)}}.w-rt:active{{transform:translateY(-50%) scale(0.9)}}\
                .wok{{width:86px;height:86px;border-radius:50%;border:1px solid rgba(255,255,255,0.18);background:radial-gradient(circle at 35% 30%,#2d3344 0%,#1a1e29 75%);color:#fff;font-size:14px;font-weight:700;letter-spacing:0.6px;cursor:pointer;box-shadow:0 6px 16px rgba(0,0,0,0.6),inset 0 1px 1px rgba(255,255,255,0.16);transition:transform 0.08s,border-color 0.12s}}\
                .wok:active{{transform:scale(0.93);border-color:var(--amber);color:var(--amber)}}\
                .hw-row{{display:grid;grid-template-columns:repeat(4,1fr);gap:8px;margin-bottom:12px}}\
                .hw-key{{height:44px;border-radius:14px;background:var(--surface);border:1px solid var(--line2);color:#e2e8f0;font-size:12px;font-weight:600;cursor:pointer;display:flex;align-items:center;justify-content:center;gap:4px;box-shadow:0 3px 8px rgba(0,0,0,0.35),inset 0 1px 0 rgba(255,255,255,0.08);transition:transform 0.08s,background 0.12s}}\
                .hw-key:active{{transform:scale(0.95);background:var(--surface2)}}\
                .hw-key.accent{{border-color:rgba(229,169,60,0.45);color:var(--amber)}}\
                .card{{background:var(--surface);border:1px solid var(--line);border-radius:16px;padding:11px 12px;margin-bottom:10px}}\
                .sec{{font-size:10px;font-weight:700;letter-spacing:1px;color:var(--muted);text-transform:uppercase;margin:10px 2px 7px;display:flex;align-items:center;justify-content:space-between}}\
                .grid3{{display:grid;grid-template-columns:repeat(3,1fr);gap:7px}}\
                .grid2{{display:grid;grid-template-columns:repeat(2,1fr);gap:7px}}\
                .pill{{min-height:38px;padding:6px 9px;background:var(--surface2);color:#dde3ec;border:1px solid var(--line);border-radius:12px;font-size:11.5px;font-weight:600;cursor:pointer;display:flex;align-items:center;justify-content:center;gap:5px;text-align:center;line-height:1.15;transition:transform 0.08s,border-color 0.12s,background 0.12s}}\
                .pill:active{{transform:scale(0.96);border-color:var(--line2)}}\
                .pill.mod{{justify-content:space-between}}\
                .pill .st{{font-size:9px;font-weight:700;padding:2px 6px;border-radius:999px;background:rgba(255,255,255,0.06);color:var(--muted)}}\
                .pill.on{{border-color:rgba(52,211,153,0.55);color:#fff;background:rgba(22,42,38,0.85)}}\
                .pill.on .st{{background:rgba(52,211,153,0.2);color:var(--mint)}}\
                .mini-off{{background:rgba(248,113,113,0.12);color:#fca5a5;border:1px solid rgba(248,113,113,0.3);border-radius:999px;padding:3px 9px;font-size:10px;font-weight:700;cursor:pointer}}\
                .search{{width:100%;padding:9px 11px;border-radius:11px;border:1px solid var(--line2);background:#0c0f14;color:#fff;font-size:13px;outline:none;margin-bottom:7px}}\
                .search:focus{{border-color:var(--amber)}}\
                .tip{{color:var(--muted);font-size:11px;line-height:1.35}}\
                .grid-games{{display:grid;grid-template-columns:1fr 1fr;gap:7px}}\
                .gbtn{{background:var(--surface2);color:#f1f5f9;border:1px solid var(--line);border-radius:12px;padding:8px 10px;text-align:left;cursor:pointer;display:flex;flex-direction:column;gap:2px}}\
                .gbtn b{{color:#f8fafc;font-size:12px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}}\
                .gbtn small{{color:var(--muted);font-size:10px}}\
                .gbtn:active{{transform:scale(0.96);border-color:var(--amber)}}\
                .seg{{display:grid;grid-template-columns:repeat(3,1fr);gap:4px;background:#0d1016;padding:4px;border-radius:12px;border:1px solid var(--line)}}\
                .seg .pill{{background:transparent;border-color:transparent;min-height:34px}}\
                .seg .pill.on{{background:rgba(52,211,153,0.16);border-color:rgba(52,211,153,0.45);color:#fff}}\
                #toast{{position:fixed;bottom:16px;left:50%;transform:translateX(-50%);background:#141821;color:#f8fafc;border:1px solid rgba(229,169,60,0.45);padding:7px 14px;border-radius:999px;font-size:12px;font-weight:600;opacity:0;pointer-events:none;transition:opacity 0.2s;box-shadow:0 8px 24px rgba(0,0,0,0.5);z-index:50}}\
                </style></head>\
                <body><div class='remote'>\
                <div class='oled'>\
                  <div class='oled-top'><div class='brand'><span class='led'></span>GAIA-TV</div><div class='clk'>{:02}:{:02}</div></div>\
                  <div class='oled-stats'>\
                    <div class='ostat'><small>SoC</small><b id='soc_v'>{:.1}°C</b></div>\
                    <div class='ostat'><small>RAM Libre</small><b id='ram_v'>{} Mo</b></div>\
                    <div class='ostat'><small>Soleil</small><b id='sun_v'>{:.1}°</b></div>\
                  </div>\
                  <div class='oled-sub'><span><b>{}</b> · {}</span><span>{}</span></div>\
                </div>\
                <div class='tabs'>\
                  <button id='tab-remote' class='tab active' onclick=\"switchTab('t-remote',this)\">🎛️ Remote</button>\
                  <button id='tab-games' class='tab' onclick=\"switchTab('t-games',this)\">🎮 Jeux</button>\
                  <button id='tab-mods' class='tab' onclick=\"switchTab('t-mods',this)\">🧩 Modules</button>\
                  <button id='tab-sys' class='tab' onclick=\"switchTab('t-sys',this)\">⚙️ Réglages</button>\
                </div>\
                <div id='t-remote' class='pane active'>\
                  <div class='wheel-wrap'>\
                    <div class='wheel'>\
                      <button class='wbtn w-up' onclick=\"cmd('/nav/up','Haut')\" aria-label='Haut'>▲</button>\
                      <button class='wbtn w-lt' onclick=\"cmd('/nav/left','Gauche')\" aria-label='Gauche'>◄</button>\
                      <button class='wok' onclick=\"cmd('/nav/ok','OK')\">OK</button>\
                      <button class='wbtn w-rt' onclick=\"cmd('/nav/right','Droite')\" aria-label='Droite'>►</button>\
                      <button class='wbtn w-dn' onclick=\"cmd('/nav/down','Bas')\" aria-label='Bas'>▼</button>\
                    </div>\
                  </div>\
                  <div class='hw-row'>\
                    <button class='hw-key' onclick=\"cmd('/nav/back','Retour')\">↩ Retour</button>\
                    <button class='hw-key' onclick=\"cmd('/nav/home','Accueil')\">⌂ Home</button>\
                    <button class='hw-key accent' onclick=\"cmd('/api/resume','Reprise')\">▶ Reprendre</button>\
                    <button class='hw-key' onclick='voiceCmd()'>🎙 Vocal</button>\
                  </div>\
                  <div class='sec'><span>Audio &amp; Sources HDMI</span></div>\
                  <div class='card'>\
                    <div class='grid3' style='margin-bottom:7px'>\
                      <button class='pill' onclick=\"cmd('/api/vol?pct=0','Son Coupé')\">🔇 Mute</button>\
                      <button class='pill' onclick=\"cmd('/api/vol?pct=35','Volume 35%')\">🔉 35%</button>\
                      <button class='pill' onclick=\"cmd('/api/vol?pct=80','Volume 80%')\">🔊 80%</button>\
                    </div>\
                    <div class='grid3'>\
                      <button class='pill' onclick=\"cmd('/nav/hdmi/1','HDMI 1')\">HDMI 1</button>\
                      <button class='pill' onclick=\"cmd('/nav/hdmi/2','HDMI 2')\">HDMI 2</button>\
                      <button class='pill' onclick=\"cmd('/nav/hdmi/3','HDMI 3 eARC')\">HDMI 3 eARC</button>\
                    </div>\
                  </div>\
                  <div class='sec'><span>VPN WireGuard</span></div>\
                  <div class='card'>\
                    <div class='tip' id='vpnstat' style='margin-bottom:7px'>État : Direct (Off)</div>\
                    <div class='seg'>\
                      <button id='vpn-off' class='pill' onclick=\"switchVpn('off')\">Direct</button>\
                      <button id='vpn-qc' class='pill' onclick=\"switchVpn('qc')\">🇨🇦 CA</button>\
                      <button id='vpn-fr' class='pill' onclick=\"switchVpn('fr')\">🇫🇷 FR</button>\
                    </div>\
                  </div>\
                  <div class='sec'><span>Clavier TV &amp; Cast</span></div>\
                  <div class='card'>\
                    <input id='kbdtxt' class='search' type='text' placeholder='Texte TV, URL YouTube ou flux IPTV...'>\
                    <div class='grid2' style='margin-bottom:7px'>\
                      <button class='pill' onclick='sendKbd()'>📋 Envoyer Texte</button>\
                      <button class='pill' onclick='castUrl()'>🎬 Cast URL</button>\
                    </div>\
                    <div class='grid3' style='margin-bottom:6px'>\
                      <button class='pill' onclick='queueAddUrl()'>➕ File</button>\
                      <button class='pill' onclick='queueNext()'>⏭ Suiv.</button>\
                      <button class='pill' onclick='queueClear()'>🗑️ Vider</button>\
                    </div>\
                    <div id='queuelist' class='tip'>File de lecture vide</div>\
                  </div>\
                  <div class='sec'><span>Raccourcis Vues</span></div>\
                  <div class='grid3'>\
                    <button class='pill' onclick=\"cmd('/nav/globe','Globe 3D')\">🌍 Globe 3D</button>\
                    <button class='pill' onclick=\"cmd('/nav/chalk','Ardoise')\">📰 Ardoise</button>\
                    <button class='pill' onclick=\"cmd('/nav/night','Mode Nuit')\">🌙 Nuit</button>\
                    <button class='pill' onclick=\"cmd('/solar?mode=system','Système')\">🪐 Système</button>\
                    <button class='pill' onclick=\"cmd('/solar?iss=1','ISS Live')\">🛰️ ISS</button>\
                    <button class='pill' onclick=\"cmd('/convar?set=gaia_blackout&val=toggle','Écran Noir Audio')\">◼ Audio Noir</button>\
                  </div>\
                </div>\
                <div id='t-games' class='pane'>\
                  <div class='sec'><span>Catalogue 36 Jeux (1-Clic)</span></div>\
                  <div class='card'>\
                    <input id='gsearch' class='search' type='text' placeholder='Filtrer un jeu (DOOM, Zelda, Mario...)' oninput='filterGames()'>\
                    <div class='grid2'>\
                      <button class='pill' onclick=\"cmd('/nav/doom1','DOOM 1993')\">🔥 DOOM 1993</button>\
                      <button class='pill' onclick=\"cmd('/nav/hub','Hub Jeux')\">🎮 Hub Jeux</button>\
                    </div>\
                    <div class='grid2' style='margin-top:6px'>\
                      <button class='pill' onclick=\"location.href='/gamepad'\">🕹️ Manette P2 (WS)</button>\
                      <button class='pill' onclick='loadSaves()'>💾 Save States</button>\
                    </div>\
                  </div>\
                  <div class='card' id='savesbox' style='display:none;margin-bottom:10px'><div id='saveslist' class='tip'></div></div>\
                  <div class='grid-games' id='ggrid' style='margin-bottom:12px'>{}</div>\
                  <div class='sec'><span>GAIA Open Store</span><button class='mini-off' style='color:#6ee7b7;border-color:rgba(52,211,153,0.45);background:rgba(12,44,36,0.35)' onclick='loadStore()'>Actualiser</button></div>\
                  <div class='card'>\
                    <div class='tip' id='storestat' style='margin-bottom:8px'>GitHub Releases · F-Droid · Freedoom</div>\
                    <div id='storegrid' class='grid2'></div>\
                  </div>\
                  <div class='sec'><span>Envoyer ROM / WAD</span></div>\
                  <div class='card'>\
                    <input id='romfile' type='file' style='width:100%;color:#cbd5e1;font-size:12px;margin-bottom:8px'>\
                    <div class='grid2'>\
                      <button class='pill' onclick='uploadRom()'>📤 Envoyer sur TV</button>\
                      <button class='pill' onclick='scanRoms()'>🔍 Scanner USB / TV</button>\
                    </div>\
                    <div id='romlist' class='grid-games' style='margin-top:8px'></div>\
                  </div>\
                </div>\
                <div id='t-mods' class='pane'>\
                  <div class='sec'><span>Thèmes 4K &amp; Scènes</span></div>\
                  <div class='card'>\
                    <div class='grid3' style='margin-bottom:7px'>\
                      <button class='pill mod' id='thm-0' onclick=\"setTheme(0,'Mont Fuji')\"><span>Fuji</span><span class='st'>OFF</span></button>\
                      <button class='pill mod' id='thm-1' onclick=\"setTheme(1,'Dan Da Dan')\"><span>DDD</span><span class='st'>OFF</span></button>\
                      <button class='pill mod' id='thm-2' onclick=\"setTheme(2,'DDD V2')\"><span>DDD V2</span><span class='st'>OFF</span></button>\
                    </div>\
                    <div id='themepacks' class='tip' style='margin-bottom:7px'>Packs 4K : vérification...</div>\
                    <div class='grid2'>\
                      <button class='pill' onclick=\"applyProfile('cinema')\">🎬 Cinéma</button>\
                      <button class='pill' onclick=\"applyProfile('retro')\">🕹️ Rétro</button>\
                      <button class='pill' onclick=\"applyProfile('night')\">🌙 Nuit Éco</button>\
                      <button class='pill' onclick=\"applyProfile('std')\">♻️ Standard</button>\
                    </div>\
                  </div>\
                  <div class='sec'><span>Audio, Vidéo &amp; Bien-être</span><button class='mini-off' onclick='disableAllModules()'>Tout OFF</button></div>\
                  <div class='grid2' style='margin-bottom:10px'>\
                    <button class='pill mod' data-cvar='gaia_eq' data-on='2' data-off='0' onclick=\"toggleMod(this,'Voix Claires')\"><span>🎙️ Voix Claires</span><span class='st'>OFF</span></button>\
                    <button class='pill mod' data-cvar='gaia_drc' data-on='1' data-off='0' onclick=\"toggleMod(this,'DRC Nuit')\"><span>🔇 DRC Nuit</span><span class='st'>OFF</span></button>\
                    <button class='pill mod' data-cvar='gaia_virtual_bass' data-on='1' data-off='0' onclick=\"toggleMod(this,'V-Bass')\"><span>🔊 V-Bass</span><span class='st'>OFF</span></button>\
                    <button class='pill mod' data-cvar='gaia_music' data-on='1' data-off='0' onclick=\"toggleMod(this,'Génératif')\"><span>🎵 Génératif</span><span class='st'>OFF</span></button>\
                    <button class='pill mod' data-cvar='gaia_binaural' data-on='1' data-off='0' onclick=\"toggleMod(this,'Binaural')\"><span>🧠 Binaural</span><span class='st'>OFF</span></button>\
                    <button class='pill mod' data-cvar='gaia_breath' data-on='1' data-off='0' onclick=\"toggleMod(this,'Respiration')\"><span>🌬️ Respiration</span><span class='st'>OFF</span></button>\
                    <button class='pill mod' data-cvar='gaia_hdr10' data-on='1' data-off='0' onclick=\"toggleMod(this,'HDR10 PQ')\"><span>🌈 HDR10 PQ</span><span class='st'>OFF</span></button>\
                    <button class='pill mod' data-cvar='gaia_crt' data-on='1' data-off='0' onclick=\"toggleMod(this,'CRT PVM')\"><span>📺 CRT PVM</span><span class='st'>OFF</span></button>\
                    <button class='pill mod' data-cvar='gaia_mire' data-on='1' data-off='0' onclick=\"toggleMod(this,'Mire 4K')\"><span>📐 Mire 4K</span><span class='st'>OFF</span></button>\
                    <button class='pill mod' data-cvar='gaia_ambilight' data-on='1' data-off='0' onclick=\"toggleMod(this,'Ambilight')\"><span>💡 Ambilight</span><span class='st'>OFF</span></button>\
                    <button class='pill mod' data-cvar='gaia_zen' data-on='1' data-off='0' onclick=\"toggleMod(this,'Mode Zen')\"><span>🧘 Mode Zen</span><span class='st'>OFF</span></button>\
                    <button class='pill mod' data-cvar='gaia_auto_night' data-on='1' data-off='0' onclick=\"toggleMod(this,'Nuit Auto')\"><span>🌙 Nuit Auto</span><span class='st'>ON</span></button>\
                  </div>\
                  <div class='sec'><span>90 Modules GAIA</span><button class='mini-off' style='color:#e2e8f0;border-color:var(--line2);background:var(--surface2)' onclick='loadMods90()'>Actualiser</button></div>\
                  <div class='card'>\
                    <div class='grid3' style='margin-bottom:8px'>\
                      <button class='pill' onclick='setFam(0)'>🎮 Gaming</button>\
                      <button class='pill' onclick='setFam(1)'>🎵 Audio</button>\
                      <button class='pill' onclick='setFam(2)'>🎬 Vidéo</button>\
                      <button class='pill' onclick='setFam(3)'>📅 Quotidien</button>\
                      <button class='pill' onclick='setFam(4)'>🏠 Domotique</button>\
                      <button class='pill' onclick='setFam(5)'>⚙️ Système</button>\
                    </div>\
                    <div id='mod90grid' class='grid2'></div>\
                  </div>\
                </div>\
                <div id='t-sys' class='pane'>\
                  <div class='sec'><span>Ville, Emplacement &amp; Cycle Solaire</span></div>\
                  <div class='card'>\
                    <div style='display:flex;gap:6px;margin-bottom:7px'>\
                      <input id='cityq' class='search' type='text' placeholder='Rechercher n’importe quelle ville (ex: Marseille, Dakar...)' style='margin:0;flex:1'>\
                      <button class='pill' style='padding:6px 12px' onclick='searchCity()'>🔍</button>\
                    </div>\
                    <div id='cityres' class='grid2' style='margin-bottom:8px'></div>\
                    <select id='citysel' class='search'>\
                      <option value='Qu%C3%A9bec|46.8139|-71.2080|America/Toronto'>Québec (Canada)</option>\
                      <option value='Paris|48.8566|2.3522|Europe/Paris'>Paris (France)</option>\
                      <option value='Montr%C3%A9al|45.5019|-73.5674|America/Toronto'>Montréal (Canada)</option>\
                      <option value='Lyon|45.7640|4.8357|Europe/Paris'>Lyon (France)</option>\
                      <option value='Londres|51.5074|-0.1278|Europe/London'>Londres (UK)</option>\
                      <option value='Tokyo|35.6762|139.6503|Asia/Tokyo'>Tokyo (Japon)</option>\
                      <option value='New York|40.7128|-74.0060|America/New_York'>New York (USA)</option>\
                    </select>\
                    <input id='cityemail' class='search' type='text' placeholder='Courriel affiché (agenda)'>\
                    <button class='pill' style='width:100%' onclick='applyCity()'>📍 Appliquer la ville</button>\
                  </div>\
                  <div class='sec'><span>Configuration WireGuard (.conf QC / FR)</span></div>\
                  <div class='card'>\
                    <select id='vpnreg' class='search'><option value='qc'>🇨🇦 Canada · Québec</option><option value='fr'>🇫🇷 France · Paris</option></select>\
                    <textarea id='vpnconf' class='search' rows='4' placeholder='[Interface]\nPrivateKey = ...\nAddress = 10.x.x.x/32\n\n[Peer]\nPublicKey = ...\nEndpoint = x.x.x.x:51820' style='font-family:monospace;font-size:11px'></textarea>\
                    <button class='pill' style='width:100%' onclick='saveVpnConf()'>💾 Enregistrer .conf</button>\
                  </div>\
                  <div class='sec'><span>Minuterie Veille</span></div>\
                  <div class='card'>\
                    <div class='tip' id='sleepstat' style='margin-bottom:7px'>Désactivée</div>\
                    <div style='display:grid;grid-template-columns:repeat(5,1fr);gap:6px'>\
                      <button class='pill' onclick='setSleep(0)'>Off</button>\
                      <button class='pill' onclick='setSleep(15)'>15m</button>\
                      <button class='pill' onclick='setSleep(30)'>30m</button>\
                      <button class='pill' onclick='setSleep(60)'>60m</button>\
                      <button class='pill' onclick='setSleep(90)'>90m</button>\
                    </div>\
                  </div>\
                  <div class='sec'><span>AirPlay, Calibration &amp; Kiosque</span><button class='mini-off' onclick='loadAirplayKiosk()'>Actualiser</button></div>\
                  <div class='card'>\
                    <div class='tip' id='apstat' style='margin-bottom:4px'>AirPlay : chargement...</div>\
                    <div class='tip' id='raopstat' style='display:flex;align-items:center;gap:8px;margin-bottom:8px'>RAOP Audio : en attente</div>\
                    <div class='grid2' style='margin-bottom:8px'>\
                      <button class='pill' onclick='stopAirplay()'>⏹ Stop AirPlay</button>\
                      <button class='pill' id='kioskbtn' onclick='toggleKiosk()'>🔒 Kiosque : OFF</button>\
                    </div>\
                    <div style='display:flex;gap:6px;align-items:center;margin-bottom:8px'>\
                      <input id='ov_in' class='search' type='number' min='0' max='8' step='0.5' value='0' placeholder='Overscan %' style='margin:0;flex:1'>\
                      <input id='fs_in' class='search' type='number' min='0.85' max='1.35' step='0.05' value='1.18' placeholder='Police' style='margin:0;flex:1'>\
                      <button class='pill' style='padding:6px 12px' onclick='applyCal()'>📐 OK</button>\
                    </div>\
                    <div class='grid2' style='margin-bottom:8px'>\
                      <button class='pill' onclick=\"location.href='/api/backup/export'\">⬇ Exporter Config</button>\
                      <button class='pill' onclick=\"document.getElementById('bakfile').click()\">⬆ Importer Config</button>\
                    </div>\
                    <input id='bakfile' type='file' accept='.json' style='display:none' onchange='importBackup(this)'>\
                    <div style='display:flex;gap:6px;align-items:center;margin-bottom:8px'>\
                      <input id='intent_in' class='search' type='text' placeholder='Ex: thème dan da dan v2, hdmi 2, veille 30...' style='margin:0;flex:1'>\
                      <button class='pill' style='padding:6px 10px' onclick='runIntent()'>⚡</button>\
                      <button class='pill' style='padding:6px 10px' onclick='voiceIntent()'>🎙️</button>\
                    </div>\
                    <div style='display:flex;gap:6px;align-items:center'>\
                      <input id='dropfile' type='file' style='flex:1;color:#cbd5e1;font-size:11px'>\
                      <button class='pill' style='padding:6px 10px' onclick='localDrop()'>📥 Drop</button>\
                      <button class='pill' style='padding:6px 10px' onclick='loadCastHist()'>📜</button>\
                    </div>\
                    <div id='casthist' class='tip' style='margin-top:6px'></div>\
                    <div style='display:flex;gap:6px;align-items:center;margin-top:8px'>\
                      <input id='pin_in' class='search' type='password' placeholder='PIN session (jeton 128b / définir)' style='margin:0;flex:1'>\
                      <button class='pill' style='padding:6px 10px' onclick='pinLogin()' title='Ouvrir session'>🔓</button>\
                      <button class='pill' style='padding:6px 10px' onclick='pinSet()' title='Définir/effacer PIN'>🔑</button>\
                      <button class='pill' style='padding:6px 10px' onclick='pinLogout()' title='Fermer session'>🔒</button>\
                    </div>\
                    <div id='authstat' class='tip' style='margin-top:4px'></div>\
                  </div>\
                  <div class='sec'><span>Home Assistant &amp; Domotique</span></div>\
                  <div class='card'>\
                    <div style='display:flex;gap:6px;margin-bottom:8px'>\
                      <input id='ha_cfg' class='search' type='text' placeholder='http://192.168.2.x:8123|TOKEN_HA' style='margin:0;flex:1'>\
                      <button class='pill' style='padding:6px 12px' onclick='saveHa()'>💾</button>\
                    </div>\
                    <div id='halist' class='grid2'></div>\
                  </div>\
                  <div class='sec'><span>Post-It &amp; Listes Famille</span></div>\
                  <div class='card'>\
                    <input id='postit_txt' class='search' type='text' placeholder='Post-It / Courses sur la TV...'>\
                    <div class='grid2' style='margin-bottom:10px'>\
                      <button class='pill' onclick='savePostit()'>📝 Afficher</button>\
                      <button class='pill' onclick='clearPostit()'>🗑️ Effacer</button>\
                    </div>\
                    <div style='display:flex;gap:6px;margin-bottom:8px'>\
                      <select id='listkind' class='search' style='margin:0;width:120px' onchange='loadFamList()'><option value='shop'>🛒 Courses</option><option value='chores'>✅ Corvées</option></select>\
                      <input id='listitem' class='search' type='text' placeholder='Ajouter...' style='margin:0;flex:1'>\
                      <button class='pill' style='padding:6px 12px' onclick='addFamItem()'>➕</button>\
                    </div>\
                    <div id='famlist' class='tip'>Chargement...</div>\
                  </div>\
                  <div class='sec'><span>Comptes &amp; Calendriers</span></div>\
                  <div class='card'>\
                    <div id='acclist' style='margin-bottom:8px'></div>\
                    <input id='acclbl' class='search' type='text' placeholder='Libellé (Perso, Travail...)'>\
                    <input id='accmail' class='search' type='text' placeholder='Courriel'>\
                    <select id='acckind' class='search'><option value='google_cal'>Google / Android Calendar</option><option value='ics_feed'>Flux iCalendar (.ics URL)</option><option value='email'>Compte Courriel</option></select>\
                    <input id='accurl' class='search' type='text' placeholder='URL .ics ou hôte IMAP'>\
                    <button class='pill' style='width:100%' onclick='addAcc()'>➕ Connecter le compte</button>\
                  </div>\
                  <div class='sec'><span>Calendrier, Météo &amp; Cycle Horaire</span></div>\
                  <div class='card'>\
                    <div class='grid2' style='margin-bottom:7px'>\
                      <button class='pill mod' id='mp-unit' onclick=\"toggleModPref('unit',this)\"><span>🌡️ Unité °F</span><span class='st'>OFF</span></button>\
                      <button class='pill mod' id='mp-wfx' onclick=\"toggleModPref('wfx',this)\"><span>🌧️ Météo Shader</span><span class='st'>ON</span></button>\
                      <button class='pill mod' id='mp-mon' onclick=\"toggleModPref('cal_mon',this)\"><span>📅 Semaine Lundi</span><span class='st'>OFF</span></button>\
                      <button class='pill mod' id='mp-priv' onclick=\"toggleModPref('cal_priv',this)\"><span>🔒 Agenda Privé</span><span class='st'>OFF</span></button>\
                      <button class='pill mod' id='mp-c24' onclick=\"toggleModPref('clock24',this)\"><span>🕒 Horloge 24h</span><span class='st'>ON</span></button>\
                    </div>\
                    <select id='mp-solar' class='search' onchange='setSolarMode(this.value)'>\
                      <option value='0'>Cycle Solaire : Temps Réel</option>\
                      <option value='1'>Cycle Solaire : Aube fixe (06h30)</option>\
                      <option value='2'>Cycle Solaire : Midi fixe (12h30)</option>\
                      <option value='3'>Cycle Solaire : Crépuscule (18h30)</option>\
                      <option value='4'>Cycle Solaire : Nuit fixe (23h30)</option>\
                    </select>\
                    <select id='mp-ss' class='search' style='margin-bottom:0' onchange='setSsMode(this.value)'>\
                      <option value='0'>Veille : Ardoise Washi</option>\
                      <option value='1'>Veille : Horloge OLED (anti-burn-in)</option>\
                      <option value='2'>Veille : Diaporama Photos</option>\
                    </select>\
                  </div>\
                  <div class='sec'><span>Règles Locales Automatiques</span></div>\
                  <div class='card'>\
                    <div id='ruleslist' class='tip' style='margin-bottom:7px'>Chargement...</div>\
                    <div style='display:flex;gap:6px;margin-bottom:7px'>\
                      <select id='rcond' class='search' style='margin:0;flex:1.2'>\
                        <option value='after_hour'>Après heure</option>\
                        <option value='temp_above'>SoC ≥ °C</option>\
                        <option value='media_playing'>Média actif</option>\
                      </select>\
                      <input id='rval' class='search' type='text' value='22' style='margin:0;width:62px'>\
                      <select id='ract' class='search' style='margin:0;flex:1.2'>\
                        <option value='night_drc'>DRC Nuit</option>\
                        <option value='fps30'>30 FPS</option>\
                        <option value='theme_fuji'>Thème Fuji</option>\
                        <option value='theme_ddd'>Thème DDD</option>\
                        <option value='theme_ddd2'>Thème DDD V2</option>\
                      </select>\
                    </div>\
                    <div class='grid3'>\
                      <button class='pill' onclick='addRule()'>➕ Ajouter</button>\
                      <button class='pill' onclick='evalRules()'>▶ Évaluer</button>\
                      <button class='pill' onclick='clearRules()'>🗑️ Vider</button>\
                    </div>\
                  </div>\
                  <div class='sec'><span>Langue, HDMI Multi-Marques &amp; Outils</span></div>\
                  <div class='card'>\
                    <div class='grid2' style='margin-bottom:8px'>\
                      <button class='pill mod' id='lang-fr' onclick=\"setLang('fr')\"><span>🇫🇷 Français</span><span class='st'>ON</span></button>\
                      <button class='pill mod' id='lang-en' onclick=\"setLang('en')\"><span>🇬🇧 English</span><span class='st'>OFF</span></button>\
                    </div>\
                    <select id='hdmibrand' class='search' onchange='setHdmiBrand(this.value)'>\
                      <option value='auto'>HDMI Auto (TvInputManager)</option>\
                      <option value='tcl'>TCL / Realtek</option>\
                      <option value='sony'>Sony Bravia</option>\
                      <option value='philips'>Philips Android TV</option>\
                      <option value='hisense'>Hisense VIDAA / Google TV</option>\
                      <option value='samsung'>Samsung</option>\
                      <option value='generic'>Generic Android TV</option>\
                    </select>\
                    <div class='grid3'>\
                      <button class='pill' onclick=\"location.href='/gamepad'\">🎮 Gamepad</button>\
                      <button class='pill' onclick=\"location.href='/diag'\">🛠️ Boîte Noire</button>\
                      <button class='pill' onclick='scanDlnaQuick()'>📡 Scan DLNA</button>\
                    </div>\
                    <div id='dlnalist' style='margin-top:8px'></div>\
                  </div>\
                  <div class='sec'><span>Boot Direct, Tuiles &amp; Outils</span></div>\
                  <div class='card'>\
                    <select id='bootsel' class='search'><option value='off'>Accueil GAIA-TV</option><option value='HDMI1'>HDMI 1</option><option value='HDMI2'>HDMI 2</option><option value='HDMI3'>HDMI 3</option><option value='org.smarttube.stable'>SmartTube</option><option value='com.netflix.ninja'>Netflix</option><option value='com.google.android.youtube.tv'>YouTube</option><option value='org.jellyfin.androidtv'>Jellyfin</option><option value='org.xbmc.kodi'>Kodi</option></select>\
                    <button class='pill' style='width:100%;margin-bottom:10px' onclick='applyBoot()'>🚀 Appliquer Boot Direct</button>\
                    <div id='tilecfg'></div>\
                    <button class='pill' style='width:100%;margin:8px 0 10px' onclick='resetTiles()'>♻️ Réinitialiser les tuiles</button>\
                    <input id='wolmac' class='search' type='text' placeholder='MAC PC (AA:BB:CC:DD:EE:FF)'>\
                    <div class='grid3'>\
                      <button class='pill' onclick='wakePc()'>⚡ WOL</button>\
                      <button class='pill' onclick='showHealth()'>🩺 Santé</button>\
                      <button class='pill' onclick='runSpeedtest()'>📶 Débit</button>\
                    </div>\
                  </div>\
                  <div class='sec'><span>Ciel &amp; Télémétrie Live</span></div>\
                  <div class='card' id='skycard'>\
                    <div id='tel_txt' style='font-size:11.5px;color:#cbd5e1;margin-bottom:6px'>Chargement...</div>\
                    <svg id='tel_svg' viewBox='0 0 260 44' style='width:100%;height:44px;background:rgba(0,0,0,0.3);border-radius:8px;margin-bottom:8px'></svg>\
                    <div class='tip' id='skysum' style='margin-bottom:8px'>Calcul J2000...</div>\
                    <canvas id='skycanvas' width='240' height='240' style='display:block;margin:0 auto;border-radius:50%;background:#0a0d14;border:1px solid var(--line2)'></canvas>\
                  </div>\
                </div>\
                </div><div id='toast'></div>\
                <script>\
                function switchTab(id,btn){{document.querySelectorAll('.pane').forEach(function(p){{p.classList.remove('active');}});document.querySelectorAll('.tab').forEach(function(b){{b.classList.remove('active');}});var el=document.getElementById(id);if(el)el.classList.add('active');if(btn)btn.classList.add('active');}}\
                function showHealth(){{fetch('/api/health').then(function(r){{return r.json();}}).then(function(d){{toast('PID '+d.pid+' | '+d.vmrss_kb+' Ko | '+d.theme);}});}}\
                function savePostit(){{var v=document.getElementById('postit_txt').value;fetch('/api/postit/set?text='+encodeURIComponent(v)).then(function(){{toast('Post-It mis à jour ✓');}});}}\
                function clearPostit(){{document.getElementById('postit_txt').value='';fetch('/api/postit/set?text=').then(function(){{toast('Post-It effacé ✓');}});}}\
                function loadFamList(){{var k=document.getElementById('listkind').value;fetch('/api/list?kind='+k).then(function(r){{return r.json();}}).then(function(d){{var el=document.getElementById('famlist');if(!el)return;if(!d.items||!d.items.length){{el.innerHTML='Liste vide';return;}}el.innerHTML=d.items.map(function(it){{return '<div onclick=\"toggleFamItem('+it.idx+')\" style=\"cursor:pointer;padding:4px 0;text-decoration:'+(it.done?'line-through':'none')+';opacity:'+(it.done?'0.55':'1')+'\">'+(it.done?'☑️ ':'⬜ ')+it.text+'</div>';}}).join('');}}).catch(function(){{}});}}\
                function addFamItem(){{var k=document.getElementById('listkind').value,v=document.getElementById('listitem').value;if(!v)return;fetch('/api/list/add?kind='+k+'&text='+encodeURIComponent(v)).then(function(){{document.getElementById('listitem').value='';loadFamList();}});}}\
                function toggleFamItem(idx){{var k=document.getElementById('listkind').value;fetch('/api/list/toggle?kind='+k+'&idx='+idx).then(function(){{loadFamList();}});}}\
                function runSpeedtest(){{var t0=performance.now();fetch('/api/speedtest').then(function(r){{return r.arrayBuffer();}}).then(function(b){{var ms=Math.max(1,performance.now()-t0);var mbps=((b.byteLength*8)/(ms*1000)).toFixed(1);toast('Débit LAN TV : '+mbps+' Mbps ✓');}});}}\
                function toast(msg){{var t=document.getElementById('toast');t.textContent=msg;t.style.opacity=1;clearTimeout(window._tt);window._tt=setTimeout(function(){{t.style.opacity=0;}},1600);}}\
                function cmd(u,lbl){{fetch(u).then(function(){{toast(lbl+' ✓');}});}}\
                function setBtnState(el,on){{if(!el)return;el.classList.toggle('on',!!on);var st=el.querySelector('.st');if(st)st.textContent=on?'ON':'OFF';}}\
                function syncState(){{fetch('/api/convars').then(function(r){{return r.json();}}).then(function(d){{setBtnState(document.getElementById('thm-0'),d.gaia_theme===0);setBtnState(document.getElementById('thm-1'),d.gaia_theme===1);setBtnState(document.getElementById('thm-2'),d.gaia_theme===2);var mods=document.querySelectorAll('[data-cvar]');for(var i=0;i<mods.length;i++){{var el=mods[i],k=el.getAttribute('data-cvar'),v=d[k],on=false;if(k==='gaia_eq')on=(v==='Clarté Dialogues');else if(k==='gaia_colorblind')on=(Number(v)>0);else on=!!v;setBtnState(el,on);}}}}).catch(function(){{}});}}\
                function toggleMod(el,lbl){{var next=!el.classList.contains('on'),k=el.getAttribute('data-cvar'),val=el.getAttribute(next?'data-on':'data-off');setBtnState(el,next);fetch('/convar?set='+k+'&val='+val).then(function(){{toast(lbl+(next?' : ON ✓':' : OFF ✓'));syncState();}});}}\
                function setTheme(idx,lbl){{fetch('/convar?set=gaia_theme&val='+idx).then(function(){{toast(lbl+' ✓');syncState();}});}}\
                function disableAllModules(){{var mods=document.querySelectorAll('[data-cvar]');var ps=[];for(var i=0;i<mods.length;i++){{var el=mods[i],k=el.getAttribute('data-cvar'),off=el.getAttribute('data-off');setBtnState(el,false);ps.push(fetch('/convar?set='+k+'&val='+off));}}Promise.all(ps).then(function(){{toast('Tous les modules OFF ✓');syncState();}});}}\
                function applyProfile(p){{var cmds=[];if(p==='cinema'){{cmds=[['/nav/scene/cinema'],['gaia_eq','2'],['gaia_virtual_bass','1'],['gaia_drc','0']];}}else if(p==='retro'){{cmds=[['/nav/scene/retro'],['gaia_target_fps','60'],['gaia_eq','0'],['gaia_drc','0']];}}else if(p==='night'){{cmds=[['/nav/scene/night'],['gaia_drc','1'],['gaia_music','1'],['gaia_target_fps','30']];}}else{{cmds=[['/nav/scene/standard'],['gaia_target_fps','60'],['gaia_eq','0'],['gaia_drc','0'],['gaia_virtual_bass','0'],['gaia_music','0']];}}var ps=cmds.map(function(c){{return c.length===1?fetch(c[0]):fetch('/convar?set='+c[0]+'&val='+c[1]);}});Promise.all(ps).then(function(){{toast('Profil '+p+' appliqué ✓');syncState();}});}}\
                function loadSky(){{fetch('/api/solar/sky').then(function(r){{return r.json();}}).then(function(s){{var vis=s.planets.filter(function(p){{return p.visible;}}).map(function(p){{return p.name+' '+Math.round(p.alt)+'°';}});var txt='🌕 Lune '+s.moon_pct+'% · 🛰️ ISS '+Math.round(s.iss_alt_qc)+'° (+'+s.iss_next_min+'m max '+s.iss_next_elev+'°) · ☀️ '+s.sun_elev_qc+'°';if(vis.length)txt+='<br>🔭 Visibles : <b>'+vis.join(' · ')+'</b>';document.getElementById('skysum').innerHTML=txt;drawSkyPolar(s);}}).catch(function(){{}});}}\
                function drawSkyPolar(s){{var cv=document.getElementById('skycanvas');if(!cv||!cv.getContext)return;var ctx=cv.getContext('2d'),cx=120,cy=120,R=102;ctx.clearRect(0,0,240,240);ctx.strokeStyle='rgba(255,255,255,0.12)';ctx.lineWidth=1;[0.33,0.66,1].forEach(function(k){{ctx.beginPath();ctx.arc(cx,cy,R*k,0,Math.PI*2);ctx.stroke();}});ctx.fillStyle='#8a94a6';ctx.font='10px sans-serif';ctx.fillText('N',cx-4,cy-R-4);ctx.fillText('S',cx-3,cy+R+11);ctx.fillText('E',cx+R+4,cy+4);ctx.fillText('O',cx-R-12,cy+4);s.planets.forEach(function(p){{if(p.alt<=0)return;var r=R*(90-p.alt)/90,th=(p.az-90)*Math.PI/180,px=cx+r*Math.cos(th),py=cy+r*Math.sin(th);ctx.fillStyle='#e5a93c';ctx.beginPath();ctx.arc(px,py,4,0,Math.PI*2);ctx.fill();ctx.fillStyle='#e2e8f0';ctx.fillText(p.name,px+6,py+3);}});}}\
                function voiceCmd(){{fetch('/api/voice').then(function(r){{return r.json();}}).then(function(d){{toast(d.msg+' ✓');}});}}\
                function startSse(){{if(!window.EventSource)return;var es=new EventSource('/api/events');es.onmessage=function(e){{try{{var d=JSON.parse(e.data);var s=document.getElementById('soc_v'),r=document.getElementById('ram_v'),u=document.getElementById('sun_v');if(s)s.textContent=d.temp.toFixed(1)+'°C';if(r)r.textContent=d.ram+' Mo';if(u)u.textContent=d.sun.toFixed(1)+'°';if(d.store&&d.store.id){{var el=document.getElementById('storestat');if(el)el.innerHTML='⏳ <b>'+d.store.id+'</b> : '+d.store.state+' ('+d.store.pct+'%)';}}}}catch(_){{}}}};}}\
                function wakePc(){{var m=document.getElementById('wolmac').value.trim();var u=m?'/api/wol?mac='+encodeURIComponent(m):'/api/wol';fetch(u).then(function(r){{return r.json();}}).then(function(d){{toast(d.msg+' ✓');}});}}\
                function sendKbd(){{var t=document.getElementById('kbdtxt').value.trim();if(!t){{toast('Saisis un texte');return;}}fetch('/api/kbd?text='+encodeURIComponent(t)).then(function(){{toast('Texte envoyé sur TV ✓');}});}}\
                function castUrl(){{var u=document.getElementById('kbdtxt').value.trim();if(!u||u.indexOf('http')!==0){{toast('URL http(s):// requise');return;}}fetch('/api/cast?url='+encodeURIComponent(u)).then(function(){{toast('Cast lancé sur TV ✓');}});}}\
                window._m90=[];window._fam=0;function setFam(f){{window._fam=f;renderMods90();}}\
                function renderMods90(){{var box=document.getElementById('mod90grid');if(!box)return;var list=window._m90.filter(function(m){{return m.fam===window._fam;}});box.innerHTML=list.map(function(m){{var isTog=(m.kind===0);var badge=isTog?(m.active?'ON':'OFF'):'▶';return '<button class=\"pill mod '+(isTog&&m.active?'on':'')+'\" onclick=\"toggleMod90('+m.id+',\\''+m.name.replace(/'/g,'')+'\\')\"><span>'+m.name+'</span><span class=\"st\">'+badge+'</span></button>';}}).join('');}}\
                function loadWolMac(){{fetch('/api/toolbox/diag').then(function(r){{return r.json();}}).then(function(d){{var inp=document.getElementById('wolmac');if(inp&&d.wol_mac&&!inp.value)inp.value=d.wol_mac;}}).catch(function(){{}});}}\
                function loadMods90(){{fetch('/api/modules90').then(function(r){{return r.json();}}).then(function(arr){{window._m90=arr;renderMods90();}}).catch(function(){{}});}}\
                function toggleMod90(id,nm){{fetch('/api/modules90/toggle?id='+id).then(function(){{toast(nm+' ✓');setTimeout(loadMods90,180);}});}}\
                function loadStore(){{fetch('/api/store').then(function(r){{return r.json();}}).then(function(arr){{var box=document.getElementById('storegrid');if(!box)return;box.innerHTML=arr.map(function(a){{var badge=a.installed?'<span class=\"st\">Installé ✓</span>':'<span class=\"st\">⬇ DL</span>';return '<button class=\"pill mod '+(a.installed?'on':'')+'\" onclick=\"dlStore(\\''+a.id+'\\',\\''+a.name+'\\')\"><span><b>'+a.name+'</b><br><small style=\"color:#8a94a6;font-size:10px\">'+a.cat+'</small></span>'+badge+'</button>';}}).join('');}}).catch(function(){{}});}}\
                function dlStore(id,nm){{toast('Téléchargement '+nm+'...');fetch('/api/store/dl?id='+id).then(function(r){{return r.json();}}).then(function(d){{toast(d.msg+' ✓');pollStore();}});}}\
                function pollStore(){{var n=0;var iv=setInterval(function(){{n++;fetch('/api/store/status').then(function(r){{return r.json();}}).then(function(s){{var el=document.getElementById('storestat');if(el&&s.id)el.innerHTML='⏳ <b>'+s.id+'</b> : '+s.state+' ('+s.pct+'%) — '+s.msg;if(s.state==='done'||s.state==='error'||n>40){{clearInterval(iv);loadStore();scanRoms();}}}}).catch(function(){{clearInterval(iv);}});}},1500);}}\
                function scanRoms(){{fetch('/api/roms').then(function(r){{return r.json();}}).then(function(arr){{var box=document.getElementById('romlist');if(!arr.length){{box.innerHTML='<div class=\"tip\">Aucune ROM/WAD détectée</div>';return;}}box.innerHTML=arr.slice(0,12).map(function(x){{return '<button class=\"gbtn\" onclick=\"cmd(\\'/api/launch_path?path='+encodeURIComponent(x.path)+'\\',\\''+x.title+'\\')\"><b>'+x.title+'</b><small>'+x.system+' · '+x.size_kb+' Ko</small></button>';}}).join('');toast(arr.length+' ROMs/WADs détectées ✓');}}).catch(function(){{}});}}\
                function uploadRom(){{var inp=document.getElementById('romfile');if(!inp.files||!inp.files[0]){{toast('Choisis un fichier d\\'abord');return;}}var f=inp.files[0];toast('Envoi de '+f.name+'...');fetch('/api/upload?name='+encodeURIComponent(f.name),{{method:'POST',body:f}}).then(function(r){{return r.json();}}).then(function(d){{if(d.ok){{toast(f.name+' envoyé ('+Math.round(d.bytes/1024)+' Ko) ✓');scanRoms();}}else{{toast('Format non supporté');}}}}).catch(function(){{toast('Erreur transfert');}});}}\
                function filterGames(){{var q=document.getElementById('gsearch').value.toLowerCase();var btns=document.querySelectorAll('#ggrid .gbtn');for(var i=0;i<btns.length;i++){{btns[i].style.display=btns[i].innerText.toLowerCase().indexOf(q)>=0?'flex':'none';}}}}\
                function saveHa(){{var v=document.getElementById('ha_cfg').value.trim();if(!v)return;fetch('/api/ha/config',{{method:'POST',body:v}}).then(function(r){{return r.json();}}).then(function(d){{toast(d.ok?'Home Assistant enregistré ✓':'Format URL|TOKEN requis');loadHa();}});}}\
                function loadHa(){{fetch('/api/ha/entities').then(function(r){{return r.json();}}).then(function(d){{var el=document.getElementById('halist');if(!el)return;if(!d.ok){{el.innerHTML='<div class=\"tip\">'+(d.error||'Configurer URL|TOKEN')+'</div>';return;}}el.innerHTML=(d.entities||[]).map(function(e){{var on=(e.state==='on');return '<button class=\"pill mod '+(on?'on':'')+'\" onclick=\"toggleHa(\\''+e.id+'\\')\"><span>'+e.id.split('.')[1]+'</span><span class=\"st\">'+e.state.toUpperCase()+'</span></button>';}}).join('');}}).catch(function(){{}});}}\
                function toggleHa(id){{fetch('/api/ha/toggle?entity='+encodeURIComponent(id)).then(function(){{toast(id+' basculé ✓');setTimeout(loadHa,300);}});}}\
                function loadAccounts(){{fetch('/api/accounts').then(function(r){{return r.json();}}).then(function(arr){{var box=document.getElementById('acclist');if(!box)return;if(!arr.length){{box.innerHTML='<div class=\"tip\">Aucun compte configuré</div>';return;}}box.innerHTML=arr.map(function(a){{return '<div style=\"display:flex;justify-content:space-between;align-items:center;padding:5px 0;border-bottom:1px solid rgba(255,255,255,0.06)\"><span><b>'+a.label+'</b> · '+a.email+'</span><button class=\"pill\" style=\"padding:3px 8px\" onclick=\"delAcc('+a.id+')\">✕</button></div>';}}).join('');}}).catch(function(){{}});}}\
                function addAcc(){{var l=document.getElementById('acclbl').value,e=document.getElementById('accmail').value,k=document.getElementById('acckind').value,u=document.getElementById('accurl').value;fetch('/api/accounts/add?label='+encodeURIComponent(l)+'&email='+encodeURIComponent(e)+'&kind='+encodeURIComponent(k)+'&url='+encodeURIComponent(u)).then(function(r){{return r.json();}}).then(function(d){{if(d.ok){{toast('Compte connecté ✓');document.getElementById('accmail').value='';document.getElementById('accurl').value='';loadAccounts();}}else toast(d.error||'Erreur');}});}}\
                function delAcc(id){{fetch('/api/accounts/remove?id='+id).then(function(){{toast('Compte supprimé ✓');loadAccounts();}});}}\
                function loadSleep(){{fetch('/api/sleep/status').then(function(r){{return r.json();}}).then(function(d){{var el=document.getElementById('sleepstat');if(el)el.textContent=d.active?('Veille dans '+Math.floor(d.remaining_secs/60)+'m '+(d.remaining_secs%60)+'s'):'Désactivée';}}).catch(function(){{}});}}\
                function setSleep(m){{fetch('/api/sleep?min='+m).then(function(){{toast(m?('Veille dans '+m+' min ✓'):'Minuterie OFF ✓');loadSleep();}});}}\
                function loadVpn(){{fetch('/api/vpn/status').then(function(r){{return r.json();}}).then(function(d){{var el=document.getElementById('vpnstat');if(el){{var ip=d.exit_ip?(' · '+d.exit_ip+' ('+d.exit_location+')'):'';var tr=(d.rx_kb||d.tx_kb)?(' · ↓'+d.rx_kb+'K ↑'+d.tx_kb+'K'):'';el.innerHTML='<b>'+d.label+'</b> ['+d.state+']'+ip+tr+(d.error?' — <span style=\"color:#f87171\">'+d.error+'</span>':'');}}['off','qc','fr'].forEach(function(k){{var b=document.getElementById('vpn-'+k);if(b)b.classList.toggle('on',d.region===k);}});}}).catch(function(){{}});}}\
                function switchVpn(reg){{fetch('/api/vpn/switch?region='+reg).then(function(r){{return r.json();}}).then(function(d){{toast('VPN : '+d.label);loadVpn();}});}}\
                function saveVpnConf(){{var reg=document.getElementById('vpnreg').value,txt=document.getElementById('vpnconf').value;fetch('/api/vpn/config?region='+reg,{{method:'POST',body:txt}}).then(function(r){{return r.json();}}).then(function(d){{if(d.ok){{toast('Config '+reg.toUpperCase()+' enregistrée ✓');loadVpn();}}else toast(d.error||'Config invalide');}});}}\
                function loadBootStatus(){{fetch('/api/boot_status').then(function(r){{return r.json();}}).then(function(d){{var sel=document.getElementById('bootsel');if(sel&&d.boot_target)sel.value=d.boot_target;}}).catch(function(){{}});}}\
                function applyBoot(){{var v=document.getElementById('bootsel').value;fetch('/api/boot?target='+encodeURIComponent(v)).then(function(r){{return r.json();}}).then(function(){{toast('Boot Direct : '+v+' ✓');}});}}\
                function loadTiles(){{fetch('/api/tiles').then(function(r){{return r.json();}}).then(function(arr){{var box=document.getElementById('tilecfg');if(!box)return;box.innerHTML=arr.map(function(t){{var mv=t.dock_pos>=0?'<button class=\"pill\" style=\"padding:4px 8px\" onclick=\"moveTile('+t.id+',-1)\">◀</button><button class=\"pill\" style=\"padding:4px 8px\" onclick=\"moveTile('+t.id+',1)\">▶</button>':'';return '<div style=\"display:flex;gap:6px;align-items:center;margin-bottom:6px\"><input id=\"tn_'+t.id+'\" class=\"search\" style=\"margin:0;flex:1;padding:6px 8px\" value=\"'+t.title.replace(/\"/g,'&quot;')+'\"><button class=\"pill\" style=\"padding:4px 8px\" onclick=\"renameTile('+t.id+')\">💾</button>'+mv+'<button class=\"pill '+(t.hidden?'':'on')+'\" style=\"padding:4px 8px\" onclick=\"toggleTile('+t.id+','+(!t.hidden?1:0)+')\">'+(t.hidden?'Masqué':'Visible')+'</button></div>';}}).join('');}}).catch(function(){{}});}}\
                function renameTile(id){{var v=document.getElementById('tn_'+id).value;fetch('/api/tiles/set?id='+id+'&title='+encodeURIComponent(v)).then(function(){{toast('Tuile renommée ✓');loadTiles();}});}}\
                function toggleTile(id,hid){{fetch('/api/tiles/hide?id='+id+'&hidden='+hid).then(function(r){{return r.json();}}).then(function(d){{if(!d.ok)toast('Au moins 1 tuile requise');else toast(hid?'Tuile masquée ✓':'Tuile affichée ✓');loadTiles();}});}}\
                function moveTile(id,dir){{fetch('/api/tiles/move?id='+id+'&dir='+dir).then(function(){{toast('Ordre mis à jour ✓');loadTiles();}});}}\
                function resetTiles(){{fetch('/api/tiles/reset').then(function(){{toast('Tuiles réinitialisées ✓');loadTiles();}});}}\
                function searchCity(){{var q=document.getElementById('cityq').value.trim();if(q.length<2){{toast('Saisis au moins 2 lettres');return;}}fetch('https://geocoding-api.open-meteo.com/v1/search?name='+encodeURIComponent(q)+'&count=6&language=fr&format=json').then(function(r){{return r.json();}}).then(function(d){{var box=document.getElementById('cityres');if(!box)return;var arr=d.results||[];if(!arr.length){{box.innerHTML='<div class=\"tip\">Aucune ville trouvée</div>';return;}}box.innerHTML=arr.map(function(c){{var cc=c.country_code||'';var tz=c.timezone||'UTC';var nm=c.name;return '<button class=\"pill\" onclick=\"pickCity(\\''+encodeURIComponent(nm)+'\\','+c.latitude+','+c.longitude+',\\''+encodeURIComponent(tz)+'\\')\">📍 '+nm+' ('+cc+')</button>';}}).join('');}}).catch(function(){{toast('Erreur recherche ville');}});}}\
                function pickCity(nmEnc,lat,lon,tzEnc){{var e=document.getElementById('cityemail').value;var u='/city/set?name='+nmEnc+'&lat='+lat+'&lon='+lon+'&tz='+tzEnc+(e?'&email='+encodeURIComponent(e):'');fetch(u).then(function(){{toast('Emplacement : '+decodeURIComponent(nmEnc)+' ✓');document.getElementById('cityres').innerHTML='';loadSky();}});}}\
                function applyCity(){{var p=document.getElementById('citysel').value.split('|'),e=document.getElementById('cityemail').value,u='/city/set?name='+p[0]+'&lat='+p[1]+'&lon='+p[2]+'&tz='+p[3]+(e?'&email='+encodeURIComponent(e):'');fetch(u).then(function(r){{return r.json();}}).then(function(){{toast('Ville : '+decodeURIComponent(p[0])+' ✓');loadSky();}});}}\
                window._fpsH=[];setInterval(function(){{fetch('/api/telemetry').then(function(r){{return r.json();}}).then(function(d){{var el=document.getElementById('tel_txt');if(el)el.textContent=d.fps.toFixed(0)+' FPS (cible '+d.target_fps+') · P99 '+d.p99_ms.toFixed(1)+'ms · '+d.temp_c.toFixed(1)+'°C · RAM '+(d.vmrss_kb/1024).toFixed(1)+' Mo';window._fpsH.push(d.fps);if(window._fpsH.length>30)window._fpsH.shift();var pts=window._fpsH.map(function(v,i){{return (i*9)+','+(42-Math.min(40,v*0.64)).toFixed(1);}}).join(' ');var sv=document.getElementById('tel_svg');if(sv)sv.innerHTML='<polyline fill=\"none\" stroke=\"#e5a93c\" stroke-width=\"2\" points=\"'+pts+'\"/>';}}).catch(function(){{}});}},2000);\
                function loadModPrefs(){{fetch('/api/module_prefs').then(function(r){{return r.json();}}).then(function(d){{setBtnState(document.getElementById('mp-unit'),d.temp_fahrenheit);setBtnState(document.getElementById('mp-wfx'),d.weather_fx_enabled);setBtnState(document.getElementById('mp-mon'),d.week_starts_monday);setBtnState(document.getElementById('mp-priv'),d.calendar_private_mode);setBtnState(document.getElementById('mp-c24'),d.clock_24h);var sm=document.getElementById('mp-solar');if(sm)sm.value=String(d.solar_mode||0);var ss=document.getElementById('mp-ss');if(ss)ss.value=String(d.screensaver_mode||0);}}).catch(function(){{}});}}\
                function toggleModPref(k,el){{var next=!el.classList.contains('on');var val=k==='unit'?(next?'f':'c'):(next?'1':'0');fetch('/api/module_prefs/set?'+k+'='+val).then(function(){{toast('Paramètre mis à jour ✓');loadModPrefs();}});}}\
                function setSolarMode(v){{fetch('/api/module_prefs/set?solar='+v).then(function(){{toast('Cycle solaire mis à jour ✓');loadModPrefs();}});}}\
                function setSsMode(v){{fetch('/api/module_prefs/set?ss='+v).then(function(){{toast('Mode veille mis à jour ✓');loadModPrefs();}});}}\
                function applyUiLang(l){{var en=(l==='en');var tr=function(id,txt){{var e=document.getElementById(id);if(e)e.textContent=txt;}};tr('tab-remote',en?'🎛️ Remote':'🎛️ Remote');tr('tab-games',en?'🎮 Games':'🎮 Jeux');tr('tab-mods',en?'🧩 Modules':'🧩 Modules');tr('tab-sys',en?'⚙️ Settings':'⚙️ Réglages');}}\
                function loadPrefs(){{fetch('/api/prefs').then(function(r){{return r.json();}}).then(function(d){{setBtnState(document.getElementById('lang-fr'),d.lang==='fr');setBtnState(document.getElementById('lang-en'),d.lang==='en');applyUiLang(d.lang);var hb=document.getElementById('hdmibrand');if(hb&&d.hdmi_brand)hb.value=d.hdmi_brand;}}).catch(function(){{}});}}\
                function setLang(v){{fetch('/prefs/lang?v='+v).then(function(){{toast('Langue : '+v.toUpperCase()+' ✓');loadPrefs();}});}}\
                function setHdmiBrand(b){{fetch('/prefs/hdmi?brand='+encodeURIComponent(b)).then(function(){{toast('HDMI : '+b+' ✓');}});}}\
                function scanDlnaQuick(){{toast('Scan SSDP LAN...');fetch('/api/dlna').then(function(r){{return r.json();}}).then(function(d){{var arr=d.servers||[];var box=document.getElementById('dlnalist');if(!arr.length){{toast('Aucun serveur DLNA trouvé');if(box)box.innerHTML='';return;}}toast(arr.length+' serveur(s) DLNA ✓');if(box)box.innerHTML=arr.map(function(s){{return '<button class=\"pill\" style=\"width:100%;margin-top:4px\" onclick=\"browseDlna(\\''+encodeURIComponent(s.location)+'\\',\\'0\\')\">📂 '+s.server.split(' ')[0]+'</button>';}}).join('');}}).catch(function(){{toast('Erreur scan DLNA');}});}}\
                function browseDlna(uEnc,id){{fetch('/api/dlna/browse?url='+uEnc+'&id='+encodeURIComponent(id)).then(function(r){{return r.json();}}).then(function(d){{var box=document.getElementById('dlnalist');if(!box)return;var arr=d.items||[];if(!arr.length){{box.innerHTML='<div class=\"tip\">'+(d.error||'Dossier vide')+'</div>';return;}}box.innerHTML=arr.slice(0,20).map(function(it){{return it.is_container?('<button class=\"pill\" style=\"width:100%;margin-top:4px\" onclick=\"browseDlna(\\''+uEnc+'\\',\\''+encodeURIComponent(it.url)+'\\')\">📁 '+it.title+'</button>'):('<button class=\"pill\" style=\"width:100%;margin-top:4px\" onclick=\"cmd(\\'/api/cast?url='+encodeURIComponent(it.url)+'\\',\\'Cast DLNA\\')\">▶ '+it.title+'</button>');}}).join('');}});}}\
                var _kioskOn=false;\
                function loadAirplayKiosk(){{fetch('/api/airplay/status').then(function(r){{return r.json();}}).then(function(d){{var el=document.getElementById('apstat');if(el)el.textContent='AirPlay :'+(d.port||7100)+' · '+(d.playing?(d.kind+' actif'):'En attente');}}).catch(function(){{}});fetch('/api/raop/status').then(function(r){{return r.json();}}).then(function(d){{var rel=document.getElementById('raopstat');if(!rel)return;var txt=d.active?('RAOP '+d.codec+' · '+(d.artist?d.artist+' - ':'')+(d.title||'Actif')):('RAOP Audio : en attente ('+d.codec+')');var img=d.has_artwork?('<img src=\"/api/raop/artwork?t='+Date.now()+'\" style=\"width:36px;height:36px;border-radius:6px;object-fit:cover\">'):'';rel.innerHTML=img+'<span>'+txt+'</span>';}}).catch(function(){{}});fetch('/api/kiosk/status').then(function(r){{return r.json();}}).then(function(d){{_kioskOn=!!d.kiosk;var b=document.getElementById('kioskbtn');if(b){{b.textContent='🔒 Kiosque : '+(_kioskOn?'ON':'OFF');b.classList.toggle('on',_kioskOn);}}}}).catch(function(){{}});fetch('/api/display/calibration').then(function(r){{return r.json();}}).then(function(d){{var ov=document.getElementById('ov_in'),fs=document.getElementById('fs_in');if(ov)ov.value=d.overscan_pct;if(fs)fs.value=d.font_scale;}}).catch(function(){{}});}}\
                function loadAuthStatus(){{fetch('/api/auth/status').then(function(r){{return r.json();}}).then(function(d){{var el=document.getElementById('authstat');if(!el)return;el.textContent=d.pin_enabled?(d.authenticated?'Session jeton : déverrouillée ✓':'Session PIN : verrouillée (401 si mutation)'):'Session PIN : désactivée (libre LAN)';}}).catch(function(){{}});}}\
                function pinLogin(){{var p=document.getElementById('pin_in').value.trim();fetch('/api/auth/login',{{method:'POST',body:JSON.stringify({{pin:p}})}}).then(function(r){{if(r.status===429){{toast('Trop d\\'essais (429 — attendre 60s)');return {{ok:false,rl:1}};}}return r.json();}}).then(function(d){{if(!d.rl)toast(d.ok?'Session déverrouillée ✓':'PIN invalide');loadAuthStatus();}}).catch(function(){{toast('Erreur PIN');}});}}\
                function pinSet(){{var p=document.getElementById('pin_in').value.trim();fetch('/api/pin',{{method:'POST',body:JSON.stringify({{pin:p}})}}).then(function(r){{if(r.status===401){{toast('Session requise (401)');return null;}}return r.json();}}).then(function(d){{if(d)toast(d.pin_enabled?'PIN haché activé ✓':'PIN désactivé ✓');loadAuthStatus();}}).catch(function(){{toast('Erreur /api/pin');}});}}\
                function pinLogout(){{fetch('/api/auth/logout',{{method:'POST'}}).then(function(){{toast('Session révoquée ✓');loadAuthStatus();}});}}\
                function stopAirplay(){{fetch('/api/airplay/stop').then(function(){{toast('AirPlay arrêté ✓');loadAirplayKiosk();}});}}\
                function toggleKiosk(){{fetch('/api/kiosk?on='+(_kioskOn?0:1)).then(function(){{toast('Mode Kiosque : '+(!_kioskOn?'ON':'OFF'));loadAirplayKiosk();}});}}\
                function applyCal(){{var ov=document.getElementById('ov_in').value,fs=document.getElementById('fs_in').value;fetch('/api/display/calibration?overscan='+encodeURIComponent(ov)+'&font_scale='+encodeURIComponent(fs)).then(function(){{toast('Calibration appliquée ✓');}});}}\
                function runIntent(){{var q=document.getElementById('intent_in').value;if(!q)return;fetch('/api/intent?q='+encodeURIComponent(q)).then(function(r){{return r.json();}}).then(function(d){{toast(d.ok?('Action : '+d.action+' ✓'):'Commande non reconnue');}});}}\
                function voiceIntent(){{var SR=window.SpeechRecognition||window.webkitSpeechRecognition;if(!SR){{toast('Micro non supporté sur ce navigateur');return;}}var rec=new SR();rec.lang='fr-FR';rec.onresult=function(e){{var t=e.results[0][0].transcript;document.getElementById('intent_in').value=t;runIntent();}};rec.start();}}\
                function loadSaves(){{var box=document.getElementById('savesbox'),lst=document.getElementById('saveslist');if(!box||!lst)return;box.style.display='block';fetch('/api/saves').then(function(r){{return r.json();}}).then(function(arr){{lst.innerHTML=arr.length?arr.map(function(s){{var tp=s.thumb_path||'';var fn=tp?tp.split('/').pop():'';var img=fn?('<img src=\"/api/saves/thumb?name='+encodeURIComponent(fn)+'\" style=\"width:56px;height:36px;object-fit:cover;border-radius:6px;margin-right:8px;vertical-align:middle\">'):'💾 ';return '<div style=\"display:flex;align-items:center;padding:4px 0\">'+img+'<span>'+(s.title||s.state_path)+'</span></div>';}}).join(''):'Aucun save state RetroArch détecté';}}).catch(function(){{lst.textContent='Erreur lecture saves';}});}}\
                function localDrop(){{var f=document.getElementById('dropfile').files[0];if(!f){{toast('Choisis un fichier');return;}}toast('Local Drop...');fetch('/api/drop?name='+encodeURIComponent(f.name),{{method:'POST',body:f}}).then(function(r){{return r.json();}}).then(function(d){{toast(d.ok?('Déposé ('+d.kind+(d.exif_scrubbed?' · EXIF purgé':'')+') ✓'):(d.error||'Refusé'));}}).catch(function(){{toast('Erreur Drop');}});}}\
                function loadCastHist(){{fetch('/api/cast/history').then(function(r){{return r.json();}}).then(function(arr){{var el=document.getElementById('casthist');if(!el)return;el.innerHTML=arr.length?arr.map(function(x){{return '<div>• ['+x.kind+'] '+x.url+'</div>';}}).join(''):'Historique Cast/AirPlay vide';}}).catch(function(){{}});}}\
                function loadQueue(){{fetch('/api/queue').then(function(r){{return r.json();}}).then(function(arr){{var el=document.getElementById('queuelist');if(!el)return;el.innerHTML=arr.length?arr.map(function(it){{return '<div style=\"display:flex;justify-content:space-between;align-items:center;padding:2px 0\"><span style=\"overflow:hidden;text-overflow:ellipsis;white-space:nowrap;max-width:85%\">['+it.source+'] '+it.url+'</span><button class=\"pill\" style=\"padding:2px 7px;min-height:24px\" onclick=\"queueRemove('+it.idx+')\">✕</button></div>';}}).join(''):'File de lecture vide';}}).catch(function(){{}});}}\
                function queueAddUrl(){{var u=document.getElementById('kbdtxt').value.trim();if(!u){{toast('Saisis une URL http(s)://');return;}}fetch('/api/queue/add?source=web&url='+encodeURIComponent(u)).then(function(r){{return r.json();}}).then(function(d){{toast(d.ok?('Ajouté (file: '+d.len+') ✓'):'URL refusée');loadQueue();}});}}\
                function queueNext(){{fetch('/api/queue/next').then(function(r){{return r.json();}}).then(function(d){{toast(d.ok?'Lecture suivante ✓':'File vide');loadQueue();}});}}\
                function queueRemove(idx){{fetch('/api/queue/remove?idx='+idx).then(function(){{loadQueue();}});}}\
                function queueClear(){{fetch('/api/queue/clear').then(function(){{toast('File vidée ✓');loadQueue();}});}}\
                function loadThemePacks(){{fetch('/api/themes/packs').then(function(r){{return r.json();}}).then(function(d){{var el=document.getElementById('themepacks');if(!el||!d.packs)return;el.innerHTML=d.packs.map(function(p){{return (p.id===d.active?'<b>':'')+p.name+': '+p.ktx+'/52 ('+p.mb+' Mo)'+(p.id===d.active?'</b>':'');}}).join(' · ')+(d.slate_ok?' · Veille ✓':'');}}).catch(function(){{}});}}\
                function importBackup(inp){{if(!inp.files||!inp.files[0])return;var r=new FileReader();r.onload=function(){{fetch('/api/backup/import',{{method:'POST',body:r.result}}).then(function(res){{return res.json();}}).then(function(d){{toast(d.ok?'Config importée ✓':'JSON invalide');syncState();loadAirplayKiosk();loadModPrefs();loadThemePacks();}});inp.value='';}};r.readAsText(inp.files[0]);}}\
                function loadRules(){{fetch('/api/rules').then(function(r){{return r.json();}}).then(function(arr){{var el=document.getElementById('ruleslist');if(!el)return;el.innerHTML=arr.map(function(x){{return '<div>• '+(x.default?'[Defaut] ':'[Custom] ')+x.cond+' → <b>'+x.action+'</b></div>';}}).join('');}}).catch(function(){{}});}}\
                function addRule(){{var c=document.getElementById('rcond').value,v=document.getElementById('rval').value.trim(),a=document.getElementById('ract').value;fetch('/api/rules/add?cond='+encodeURIComponent(c)+'&val='+encodeURIComponent(v)+'&action='+encodeURIComponent(a)).then(function(r){{return r.json();}}).then(function(d){{toast(d.ok?'Règle ajoutée ✓':'Règle invalide');loadRules();}});}}\
                function evalRules(){{fetch('/api/rules/eval').then(function(r){{return r.json();}}).then(function(d){{toast('Évalué : '+(d.triggered&&d.triggered.length?d.triggered.join(','):'aucune'));}});}}\
                function clearRules(){{fetch('/api/rules/clear').then(function(){{toast('Règles custom vidées ✓');loadRules();}});}}\
                syncState();loadPrefs();loadModPrefs();loadSky();scanRoms();loadMods90();loadStore();loadWolMac();loadBootStatus();loadTiles();loadFamList();loadHa();loadVpn();loadSleep();loadAirplayKiosk();loadAuthStatus();loadAccounts();loadQueue();loadThemePacks();loadRules();setInterval(loadVpn,4000);setInterval(loadSleep,5000);startSse();\
                </script></body></html>",
                h, m, temp, free_ram, sun_el, rec_title, rec_sub, tv_ip, game_buttons
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_render_remote_page_contains_lot4_controls() {
        let html = render_remote_page(19, 45, 44.0, 820, 12.5, "Soirée", "Films", "192.168.2.16", "");
        assert!(!html.contains("</div>\\\\"));
        assert!(html.contains("/api/queue"));
        assert!(html.contains("/api/backup/export"));
        assert!(html.contains("/api/backup/import"));
        assert!(html.contains("/api/rules"));
        assert!(html.contains("/api/saves/thumb"));
        assert!(html.contains("/api/themes/packs"));
        assert!(html.contains("/api/auth/login"));
        assert!(html.contains("/api/auth/logout"));
        assert!(html.contains("fetch('/api/pin'"));
        assert!(html.contains("/api/raop/status"));
        assert!(html.contains("/api/raop/artwork"));
        assert!(html.contains("applyUiLang"));
        assert!(html.contains("id='mp-ss'"));
    }
}
