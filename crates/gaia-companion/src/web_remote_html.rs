//! GAIA-TV OS — Interface Web Compagnon (:8080)
//! Extrait de `lib.rs` pour alléger la boucle principale.

#[cfg(target_os = "android")]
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
                "<!DOCTYPE html><html><head><meta charset='utf-8'><meta name='viewport' content='width=device-width,initial-scale=1,user-scalable=no'>\
                <title>GAIA-TV OS · Télécommande Salon</title>\
                <style>\
                *{{box-sizing:border-box;-webkit-tap-highlight-color:transparent}}\
                body{{background:radial-gradient(circle at 18% 8%,rgba(56,189,248,0.18),transparent 42%),radial-gradient(circle at 84% 16%,rgba(192,132,252,0.16),transparent 45%),linear-gradient(180deg,#080e1c 0%,#050912 100%);color:#f1f5f9;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;margin:0;padding:14px 12px 28px;min-height:100vh}}\
                .wrap{{max-width:460px;margin:0 auto}}\
                .hdr{{display:flex;align-items:center;justify-content:space-between;padding:10px 14px;background:rgba(15,24,42,0.72);backdrop-filter:blur(16px);border:1px solid rgba(148,197,255,0.22);border-radius:18px;box-shadow:0 8px 24px rgba(0,0,0,0.45),inset 0 1px 0 rgba(255,255,255,0.12);margin-bottom:10px}}\
                .brand{{font-weight:700;font-size:1rem;letter-spacing:0.6px;color:#fff}}\
                .brand span{{color:#38bdf8}}\
                .clock-pill{{font-weight:700;font-size:0.95rem;color:#fde68a;background:rgba(255,255,255,0.07);padding:4px 10px;border-radius:999px;border:1px solid rgba(253,230,138,0.25)}}\
                .glass{{background:rgba(15,24,42,0.68);backdrop-filter:blur(16px);border:1px solid rgba(148,197,255,0.20);border-radius:18px;padding:12px 14px;margin-bottom:12px;box-shadow:0 8px 28px rgba(0,0,0,0.40),inset 0 1px 0 rgba(255,255,255,0.10);text-align:left}}\
                .meta{{display:grid;grid-template-columns:repeat(3,1fr);gap:8px;margin-bottom:8px}}\
                .stat{{background:rgba(255,255,255,0.04);border:1px solid rgba(255,255,255,0.08);border-radius:12px;padding:6px 8px;text-align:center}}\
                .stat small{{display:block;font-size:10px;color:#94a3b8;text-transform:uppercase;letter-spacing:0.5px}}\
                .stat b{{font-size:13px;color:#e2e8f0}}\
                .rec{{font-size:12px;color:#cbd5e1;padding-top:6px;border-top:1px solid rgba(255,255,255,0.08);line-height:1.35}}\
                .rec b{{color:#7dd3fc}}\
                .sec-title{{font-size:11px;font-weight:700;letter-spacing:1.1px;color:#94a3b8;text-transform:uppercase;margin:14px 4px 8px;text-align:left}}\
                .dpad{{max-width:300px;margin:4px auto 12px}}\
                .drow{{display:flex;gap:8px;margin-bottom:8px}}\
                .btn{{flex:1;height:52px;background:rgba(24,37,64,0.78);color:#f8fafc;border:1px solid rgba(148,197,255,0.26);border-radius:16px;font-size:15px;font-weight:600;cursor:pointer;box-shadow:0 4px 14px rgba(0,0,0,0.35),inset 0 1px 0 rgba(255,255,255,0.12);transition:transform 0.1s,border-color 0.15s}}\
                .btn:active{{transform:scale(0.95);border-color:#38bdf8;background:rgba(56,189,248,0.22)}}\
                .btn-ok{{background:linear-gradient(135deg,#fbbf24,#f59e0b);color:#0f172a;border-color:rgba(254,240,138,0.7);font-weight:800;box-shadow:0 6px 20px rgba(245,158,11,0.35)}}\
                .grid3{{display:grid;grid-template-columns:repeat(3,1fr);gap:8px}}\
                .grid2{{display:grid;grid-template-columns:repeat(2,1fr);gap:8px}}\
                .sec-row{{display:flex;align-items:center;justify-content:space-between;margin:14px 4px 8px}}\
                .sec-row .sec-title{{margin:0}}\
                .mini-off{{background:rgba(248,113,113,0.14);color:#fca5a5;border:1px solid rgba(248,113,113,0.38);border-radius:999px;padding:3px 10px;font-size:10px;font-weight:700;cursor:pointer;letter-spacing:0.4px}}\
                .mini-off:active{{transform:scale(0.95);background:rgba(248,113,113,0.28)}}\
                .pill{{min-height:42px;padding:6px 10px;background:rgba(19,30,52,0.76);color:#e2e8f0;border:1px solid rgba(148,197,255,0.20);border-radius:14px;font-size:12px;font-weight:600;cursor:pointer;display:flex;align-items:center;justify-content:center;gap:6px;text-align:center;line-height:1.15;box-shadow:inset 0 1px 0 rgba(255,255,255,0.08);transition:transform 0.1s,border-color 0.15s,background 0.15s,box-shadow 0.15s}}\
                .pill.mod{{justify-content:space-between}}\
                .pill .st{{font-size:9px;font-weight:800;padding:2px 6px;border-radius:999px;background:rgba(255,255,255,0.08);color:#94a3b8;letter-spacing:0.4px}}\
                .pill.on{{border-color:rgba(56,189,248,0.85);color:#ffffff;background:rgba(14,116,144,0.46);box-shadow:0 0 14px rgba(56,189,248,0.28),inset 0 1px 0 rgba(255,255,255,0.22)}}\
                .pill.on .st{{background:rgba(52,211,153,0.26);color:#6ee7b7;border:1px solid rgba(52,211,153,0.45)}}\
                .pill:active{{transform:scale(0.95);border-color:#38bdf8}}\
                .p-cyan{{border-color:rgba(56,189,248,0.45);color:#7dd3fc;background:rgba(14,40,68,0.65)}}\
                .p-gold{{border-color:rgba(251,191,36,0.45);color:#fde68a;background:rgba(48,36,14,0.60)}}\
                .p-purp{{border-color:rgba(192,132,252,0.45);color:#e9d5ff;background:rgba(38,20,58,0.62)}}\
                .p-mint{{border-color:rgba(52,211,153,0.45);color:#6ee7b7;background:rgba(12,44,36,0.60)}}\
                .search{{width:100%;padding:10px 12px;border-radius:12px;border:1px solid rgba(148,197,255,0.28);background:rgba(6,10,20,0.75);color:#fff;font-size:14px;outline:none;margin-bottom:6px}}\
                .search:focus{{border-color:#38bdf8}}\
                .tip{{color:#94a3b8;font-size:11px;line-height:1.35}}\
                .grid-games{{display:grid;grid-template-columns:1fr 1fr;gap:8px}}\
                .gbtn{{background:rgba(15,24,42,0.74);color:#f1f5f9;border:1px solid rgba(148,197,255,0.18);border-radius:14px;padding:9px 10px;text-align:left;cursor:pointer;display:flex;flex-direction:column;gap:2px;box-shadow:inset 0 1px 0 rgba(255,255,255,0.06)}}\
                .gbtn b{{color:#f8fafc;font-size:12.5px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}}\
                .gbtn small{{color:#94a3b8;font-size:10px}}\
                .gbtn:active{{transform:scale(0.96);border-color:#38bdf8}}\
                #toast{{position:fixed;bottom:14px;left:50%;transform:translateX(-50%);background:rgba(15,24,42,0.92);color:#7dd3fc;border:1px solid rgba(56,189,248,0.45);padding:7px 14px;border-radius:999px;font-size:12px;font-weight:600;opacity:0;pointer-events:none;transition:opacity 0.2s;backdrop-filter:blur(12px)}}\
                </style></head>\
                <body><div class='wrap'>\
                <div class='hdr'><div class='brand'>🌳 GAIA-<span>TV OS</span></div><div class='clock-pill'>{:02}:{:02} · Québec</div></div>\
                <div class='glass'>\
                  <div class='meta'>\
                    <div class='stat'><small>SoC</small><b id='soc_v'>{:.1}°C</b></div>\
                    <div class='stat'><small>RAM Libre</small><b id='ram_v'>{} Mo</b></div>\
                    <div class='stat'><small>Soleil</small><b id='sun_v'>{:.1}°</b></div>\
                  </div>\
                  <div class='rec'><b>Pour vous ({}) :</b> {} · <span style='color:#64748b'>IP {}</span></div>\
                </div>\
                <div class='dpad'>\
                  <div class='drow'><button class='btn' onclick=\"cmd('/nav/up','Haut')\">▲</button></div>\
                  <div class='drow'>\
                    <button class='btn' onclick=\"cmd('/nav/left','Gauche')\">◄</button>\
                    <button class='btn btn-ok' onclick=\"cmd('/nav/ok','OK')\">OK / A</button>\
                    <button class='btn' onclick=\"cmd('/nav/right','Droite')\">►</button>\
                  </div>\
                  <div class='drow'>\
                    <button class='btn' onclick=\"cmd('/nav/back','Retour')\">↩ Retour</button>\
                    <button class='btn' onclick=\"cmd('/nav/down','Bas')\">▼</button>\
                  </div>\
                </div>\
                <div class='grid3' style='margin-bottom:12px'>\
                  <button class='pill' onclick=\"cmd('/api/vol?pct=0','Son Coupé')\">🔇 Mute</button>\
                  <button class='pill' onclick=\"cmd('/api/vol?pct=35','Volume 35%')\">🔉 35%</button>\
                  <button class='pill' onclick=\"cmd('/api/vol?pct=80','Volume 80%')\">🔊 80%</button>\
                  <button class='pill p-gold' onclick=\"cmd('/nav/hdmi/1','HDMI 1')\">📺 HDMI 1</button>\
                  <button class='pill p-gold' onclick=\"cmd('/nav/hdmi/2','HDMI 2')\">📺 HDMI 2</button>\
                  <button class='pill p-gold' onclick=\"cmd('/nav/hdmi/3','HDMI 3 eARC')\">📺 HDMI 3</button>\
                </div>\
                <div class='glass'>\
                  <input id='kbdtxt' class='search' type='text' placeholder='⌨️ Texte TV, URL YouTube ou flux IPTV/RTSP...' style='margin-bottom:8px'>\
                  <div class='grid3'>\
                    <button class='pill p-cyan' onclick='sendKbd()'>📋 Texte</button>\
                    <button class='pill p-purp' onclick='castUrl()'>🎬 Cast</button>\
                    <button class='pill p-gold' onclick='voiceCmd()'>🎙️ Vocal</button>\
                  </div>\
                </div>\
                <div class='sec-title'>Vues &amp; Système</div>\
                <div class='grid3'>\
                  <button class='pill p-cyan' onclick=\"cmd('/nav/globe','Globe 3D')\">🌍 Globe 3D</button>\
                  <button class='pill p-cyan' onclick=\"cmd('/solar?mode=system','Système')\">🪐 Système</button>\
                  <button class='pill p-cyan' onclick=\"cmd('/solar?iss=1','ISS Live')\">🛰️ ISS</button>\
                  <button class='pill p-purp' onclick=\"cmd('/nav/radial','Anneau')\">🔮 Anneau</button>\
                  <button class='pill p-mint' onclick=\"cmd('/nav/chalk','Ardoise')\">📰 Ardoise</button>\
                  <button class='pill p-gold' onclick=\"cmd('/nav/hub','Hub Jeux')\">🎮 Hub Jeux</button>\
                  <button class='pill p-gold' onclick=\"cmd('/nav/lib','Biblio ROMs')\">📁 ROMs</button>\
                  <button class='pill p-mint' onclick=\"cmd('/nav/filter','Filtre')\">🔍 Filtre</button>\
                  <button class='pill' onclick=\"cmd('/nav/menu','90 Modules')\">🧩 Modules</button>\
                  <button class='pill' onclick=\"cmd('/nav/quality','HQ / Eco')\">⚡ HQ / Eco</button>\
                  <button class='pill p-purp' onclick=\"cmd('/nav/night','Mode Nuit')\">🌙 Nuit</button>\
                  <button class='pill p-cyan' onclick=\"cmd('/nav/doom1','DOOM 1993')\">🔥 DOOM</button>\
                </div>\
                <div class='sec-title'>Thèmes 4K &amp; Ambiances</div>\
                <div class='grid2'>\
                  <button class='pill p-cyan mod' id='thm-0' onclick=\"setTheme(0,'Thème Mont Fuji')\"><span>🏔️ Mont Fuji 4K</span><span class='st'>OFF</span></button>\
                  <button class='pill p-purp mod' id='thm-1' onclick=\"setTheme(1,'Thème Dan Da Dan')\"><span>🛸 Dan Da Dan 4K</span><span class='st'>OFF</span></button>\
                  <button class='pill p-gold mod' id='thm-2' onclick=\"setTheme(2,'Thème Dan Da Dan V2')\"><span>👽 Dan Da Dan V2</span><span class='st'>OFF</span></button>\
                </div>\
                <div class='grid2' style='margin-top:8px'>\
                  <button class='pill p-gold' onclick=\"cmd('/nav/scene/retro','Scène Rétro')\">🕹️ Rétro</button>\
                  <button class='pill p-cyan' onclick=\"cmd('/nav/scene/cinema','Scène Cinéma')\">🎬 Cinéma</button>\
                  <button class='pill p-purp' onclick=\"cmd('/nav/scene/night','Scène Nuit')\">🌙 Nuit QC</button>\
                  <button class='pill' onclick=\"cmd('/nav/scene/standard','Standard')\">📺 Standard</button>\
                </div>\
                <div class='sec-row'><div class='sec-title'>Audio, Bien-être &amp; Accessibilité</div><button class='mini-off' onclick='disableAllModules()'>Tout OFF</button></div>\
                <div class='grid2'>\
                  <button class='pill mod' data-cvar='gaia_eq' data-on='2' data-off='0' onclick=\"toggleMod(this,'Voix Claires')\"><span>🎙️ Voix Claires</span><span class='st'>OFF</span></button>\
                  <button class='pill mod' data-cvar='gaia_drc' data-on='1' data-off='0' onclick=\"toggleMod(this,'DRC Nuit')\"><span>🔇 DRC Nuit</span><span class='st'>OFF</span></button>\
                  <button class='pill mod' data-cvar='gaia_virtual_bass' data-on='1' data-off='0' onclick=\"toggleMod(this,'V-Bass')\"><span>🔊 V-Bass</span><span class='st'>OFF</span></button>\
                  <button class='pill mod' data-cvar='gaia_ducking' data-on='1' data-off='0' onclick=\"toggleMod(this,'Ducking Audio')\"><span>🎛️ Ducking</span><span class='st'>OFF</span></button>\
                  <button class='pill mod' data-cvar='gaia_music' data-on='1' data-off='0' onclick=\"toggleMod(this,'Génératif')\"><span>🎵 Génératif</span><span class='st'>OFF</span></button>\
                  <button class='pill mod p-purp' data-cvar='gaia_binaural' data-on='1' data-off='0' onclick=\"toggleMod(this,'Binaural')\"><span>🧠 Binaural</span><span class='st'>OFF</span></button>\
                  <button class='pill mod p-mint' data-cvar='gaia_breath' data-on='1' data-off='0' onclick=\"toggleMod(this,'Respiration')\"><span>🌬️ Respiration</span><span class='st'>OFF</span></button>\
                  <button class='pill mod p-gold' data-cvar='gaia_pomo' data-on='1' data-off='0' onclick=\"toggleMod(this,'Pomodoro')\"><span>⏱️ Pomodoro</span><span class='st'>OFF</span></button>\
                  <button class='pill mod' data-cvar='gaia_colorblind' data-on='1' data-off='0' onclick=\"toggleMod(this,'Daltonisme')\"><span>👁️ Daltonisme</span><span class='st'>OFF</span></button>\
                  <button class='pill mod' data-cvar='gaia_mod' data-on='1' data-off='0' onclick=\"toggleMod(this,'Tracker MOD')\"><span>🎼 Tracker MOD</span><span class='st'>OFF</span></button>\
                  <button class='pill mod p-purp' data-cvar='gaia_auto_night' data-on='1' data-off='0' onclick=\"toggleMod(this,'Nuit Auto')\"><span>🌙 Nuit Auto</span><span class='st'>ON</span></button>\
                  <button class='pill mod p-gold' data-cvar='gaia_hdr10' data-on='1' data-off='0' onclick=\"toggleMod(this,'HDR10 PQ')\"><span>🌈 HDR10 PQ</span><span class='st'>OFF</span></button>\
                  <button class='pill mod p-mint' data-cvar='gaia_zen' data-on='1' data-off='0' onclick=\"toggleMod(this,'Mode Zen')\"><span>🧘 Mode Zen</span><span class='st'>OFF</span></button>\
                  <button class='pill mod p-purp' data-cvar='gaia_crt' data-on='1' data-off='0' onclick=\"toggleMod(this,'CRT PVM')\"><span>📺 CRT PVM</span><span class='st'>OFF</span></button>\
                  <button class='pill mod p-cyan' data-cvar='gaia_mire' data-on='1' data-off='0' onclick=\"toggleMod(this,'Mire 4K')\"><span>📐 Mire 4K</span><span class='st'>OFF</span></button>\
                  <button class='pill mod p-gold' data-cvar='gaia_ambilight' data-on='1' data-off='0' onclick=\"toggleMod(this,'Ambilight WLED')\"><span>💡 Ambilight</span><span class='st'>OFF</span></button>\
                  <button class='pill mod p-cyan' data-cvar='gaia_links' data-on='1' data-off='0' onclick=\"toggleMod(this,'Synergies')\"><span>🔗 Synergies</span><span class='st'>ON</span></button>\
                  <button class='pill mod p-purp' data-cvar='gaia_auto_rules' data-on='1' data-off='0' onclick=\"toggleMod(this,'Règles Auto')\"><span>🤖 Règles Auto</span><span class='st'>OFF</span></button>\
                </div>\
                <div class='sec-title'>🌌 Ciel Québec (Temps Réel · Carte Polaire)</div>\
                <div class='glass' id='skycard'>\
                  <div class='tip' id='skysum' style='margin-bottom:8px'>Calcul des éphémérides J2000...</div>\
                  <canvas id='skycanvas' width='260' height='260' style='display:block;margin:0 auto;border-radius:50%;background:radial-gradient(circle,rgba(14,30,60,0.85),rgba(4,9,20,0.95));border:1px solid rgba(56,189,248,0.3)'></canvas>\
                </div>\
                <div class='sec-title'>🧰 GAIA Toolbox (Profils &amp; Transfert)</div>\
                <div class='grid2'>\
                  <button class='pill p-cyan' onclick=\"applyProfile('cinema')\">🎬 Soirée Cinéma</button>\
                  <button class='pill p-gold' onclick=\"applyProfile('retro')\">🕹️ Session Rétro</button>\
                  <button class='pill p-mint' onclick=\"showHealth()\">🩺 État TV</button>\
                  <button class='pill p-purp' onclick=\"applyProfile('night')\">🌙 Nuit Éco</button>\
                  <button class='pill' onclick=\"applyProfile('std')\">♻️ Standard</button>\
                  <button class='pill p-gold' onclick=\"toggleCalib()\">🎯 Mire 4K/HDR</button>\
                  <button class='pill p-cyan' onclick=\"runSpeedtest()\">📶 Test Débit</button>\
                </div>\
                <div class='sec-title'>⏲️ Minuterie Veille (Sleep Timer)</div>\
                <div class='glass' style='margin-top:8px'>\
                  <div class='tip' id='sleepstat' style='margin-bottom:8px'>Désactivée</div>\
                  <div style='display:grid;grid-template-columns:repeat(5,1fr);gap:6px'>\
                    <button class='pill' onclick='setSleep(0)'>Off</button>\
                    <button class='pill p-cyan' onclick='setSleep(15)'>15m</button>\
                    <button class='pill p-cyan' onclick='setSleep(30)'>30m</button>\
                    <button class='pill p-purp' onclick='setSleep(60)'>60m</button>\
                    <button class='pill p-gold' onclick='setSleep(90)'>90m</button>\
                  </div>\
                </div>\
                <div class='sec-title'>🛡️ VPN Natif (Pur Rust WireGuard · Québec ↔ Paris)</div>\
                <div class='glass' style='margin-top:8px'>\
                  <div class='tip' id='vpnstat' style='margin-bottom:8px'>État : Direct (Off)</div>\
                  <div class='grid3' style='margin-bottom:8px'>\
                    <button id='vpn-off' class='pill' onclick=\"switchVpn('off')\">🔓 Direct</button>\
                    <button id='vpn-qc' class='pill p-cyan' onclick=\"switchVpn('qc')\">🇨🇦 Québec</button>\
                    <button id='vpn-fr' class='pill p-purp' onclick=\"switchVpn('fr')\">🇫🇷 Paris</button>\
                  </div>\
                  <details style='font-size:12px;color:#cbd5e1'>\
                    <summary style='cursor:pointer'>⚙️ Configurer WireGuard (.conf QC / FR)</summary>\
                    <select id='vpnreg' class='search' style='margin:6px 0'><option value='qc'>🇨🇦 Canada · Québec</option><option value='fr'>🇫🇷 France · Paris</option></select>\
                    <textarea id='vpnconf' class='search' rows='4' placeholder='[Interface]\nPrivateKey = ...\nAddress = 10.x.x.x/32\n\n[Peer]\nPublicKey = ...\nEndpoint = x.x.x.x:51820' style='font-family:monospace;font-size:11px;margin-bottom:6px'></textarea>\
                    <button class='pill p-mint' onclick='saveVpnConf()'>💾 Enregistrer .conf</button>\
                  </details>\
                </div>\
                <div class='sec-title'>🚀 Boot Direct (Démarrage TV)</div>\
                <div class='glass' style='margin-top:8px'>\
                  <select id='bootsel' class='search' style='margin-bottom:8px'>\
                    <option value='off'>Désactivé (Accueil GAIA-TV)</option>\
                    <option value='HDMI1'>HDMI 1</option>\
                    <option value='HDMI2'>HDMI 2</option>\
                    <option value='HDMI3'>HDMI 3</option>\
                    <option value='org.smarttube.stable'>SmartTube</option>\
                    <option value='com.netflix.ninja'>Netflix</option>\
                    <option value='com.google.android.youtube.tv'>YouTube</option>\
                    <option value='org.jellyfin.androidtv'>Jellyfin</option>\
                    <option value='org.xbmc.kodi'>Kodi</option>\
                    <option value='com.stremio.one'>Stremio</option>\
                  </select>\
                  <button class='pill p-gold' onclick='applyBoot()'>🚀 Appliquer Boot Direct</button>\
                </div>\
                <div class='sec-title'>🧩 Tuiles HomeGrid (Masquer · Renommer · Réordonner)</div>\
                <div class='glass' style='margin-top:8px'>\
                  <div id='tilecfg'></div>\
                  <button class='pill' style='margin-top:8px;width:100%' onclick='resetTiles()'>♻️ Réinitialiser les tuiles</button>\
                </div>\
                <div class='sec-title'>👥 Comptes, Calendriers &amp; Courriels (Multi-Comptes)</div>\
                <div class='glass' style='margin-top:8px'>\
                  <div id='acclist' style='margin-bottom:8px'></div>\
                  <input id='acclbl' class='search' type='text' placeholder='Libellé (ex: Perso, Travail, Famille)' style='margin-bottom:6px'>\
                  <input id='accmail' class='search' type='text' placeholder='Courriel (ex: nom@exemple.com)' style='margin-bottom:6px'>\
                  <select id='acckind' class='search' style='margin-bottom:6px'>\
                    <option value='google_cal'>Google / Android Calendar</option>\
                    <option value='ics_feed'>Flux iCalendar (.ics URL)</option>\
                    <option value='email'>Compte Courriel (IMAP/Résumé)</option>\
                  </select>\
                  <input id='accurl' class='search' type='text' placeholder='URL .ics ou hôte IMAP (optionnel)' style='margin-bottom:8px'>\
                  <button class='pill p-cyan' onclick='addAcc()'>➕ Connecter le compte</button>\
                </div>\
                <div class='glass' style='margin-top:8px'>\
                  <input id='postit_txt' class='search' type='text' placeholder='📝 Post-It / Courses sur la TV...' style='margin-bottom:8px'>\
                  <div class='grid2'>\
                    <button class='pill p-gold' onclick='savePostit()'>📝 Afficher sur TV</button>\
                    <button class='pill' onclick='clearPostit()'>🗑️ Effacer Post-It</button>\
                  </div>\
                </div>\
                <div class='sec-title'>🛒 Courses &amp; ✅ Corvées Famille</div>\
                <div class='glass' style='margin-top:8px'>\
                  <div style='display:flex;gap:6px;margin-bottom:8px'>\
                    <select id='listkind' class='search' style='margin:0;width:130px' onchange='loadFamList()'><option value='shop'>🛒 Courses</option><option value='chores'>✅ Corvées</option></select>\
                    <input id='listitem' class='search' type='text' placeholder='Ajouter un élément...' style='margin:0;flex:1'>\
                    <button class='pill p-mint' style='padding:6px 12px' onclick='addFamItem()'>➕</button>\
                  </div>\
                  <div id='famlist' class='tip'>Chargement...</div>\
                </div>\
                <div class='sec-title'>🎙️ Commande Vocale / Gemini Rapide</div>\
                <div class='glass' style='margin-top:8px'>\
                  <div style='display:flex;gap:6px'>\
                    <input id='gem_q' class='search' type='text' placeholder='Ex: mets le mode cinéma et ambilight...' style='margin:0;flex:1'>\
                    <button class='pill p-purp' style='padding:6px 12px' onclick='sendGemini()'>🎙️</button>\
                  </div>\
                </div>\
                <div class='sec-title'>🔗 Scènes &amp; Synergies Modules</div>\
                <div class='glass' style='margin-top:8px'>\
                  <div class='grid2' style='margin-bottom:8px'>\
                    <button class='pill p-cyan' onclick=\"runScene('cinema')\">🎬 Cinéma</button>\
                    <button class='pill p-gold' onclick=\"runScene('gaming')\">🕹️ Gaming</button>\
                    <button class='pill p-mint' onclick=\"runScene('zen')\">🧘 Zen Pur</button>\
                    <button class='pill p-purp' onclick=\"runScene('night')\">🌙 Nuit</button>\
                  </div>\
                  <div id='linklist' class='tip'>Chargement synergies...</div>\
                </div>\
                <div class='sec-title'>🏠 Home Assistant (Salon)</div>\
                <div class='glass' style='margin-top:8px'>\
                  <div style='display:flex;gap:6px;margin-bottom:8px'>\
                    <input id='ha_cfg' class='search' type='text' placeholder='http://192.168.2.x:8123|TOKEN_HA' style='margin:0;flex:1'>\
                    <button class='pill p-cyan' style='padding:6px 10px' onclick='saveHa()'>💾</button>\
                  </div>\
                  <div id='halist' class='grid2'></div>\
                </div>\
                <div class='sec-title'>📱 Compagnon Zéro-Friction (PhoneBox)</div>\
                <div class='glass' style='margin-top:8px'>\
                  <div class='grid2' style='margin-bottom:8px'>\
                    <button class='pill p-gold' onclick=\"cmd('/api/resume','Reprise rapide')\">▶ Reprendre</button>\
                    <button class='pill p-purp' onclick=\"cmd('/convar?set=gaia_blackout&val=toggle','Écran Noir Audio')\">🌙 Écran Noir Audio</button>\
                  </div>\
                  <div style='display:flex;gap:6px;margin-bottom:8px'>\
                    <input id='handoff_url' class='search' type='text' placeholder='https://youtube.com/... (Hand-off TV)' style='margin:0;flex:1'>\
                    <button class='pill p-cyan' style='padding:6px 10px' onclick=\"fetch('/api/handoff',{{method:'POST',body:JSON.stringify({{url:document.getElementById('handoff_url').value}})}}).then(function(){{toast('Lien envoyé sur TV ✓');}})\">📲 TV</button>\
                  </div>\
                  <div style='display:flex;gap:6px;margin-bottom:8px'>\
                    <input id='wled_ip' class='search' type='text' placeholder='IP WLED (ex: 192.168.2.50 ou broadcast)' style='margin:0;flex:1'>\
                    <button class='pill p-gold' style='padding:6px 10px' onclick=\"fetch('/api/wled/ip?ip='+encodeURIComponent(document.getElementById('wled_ip').value)).then(function(r){{return r.json();}}).then(function(d){{toast(d.ok?'WLED → '+d.ip:'IP invalide');}})\">💡 IP</button>\
                  </div>\
                  <label class='pill p-mint' style='cursor:pointer;margin-bottom:8px'>🖼️ Envoyer Photo TV<input type='file' accept='image/*' style='display:none' onchange=\"var f=this.files[0];if(f){{fetch('/api/upload?name='+encodeURIComponent(f.name),{{method:'POST',body:f}}).then(function(r){{return r.json();}}).then(function(d){{toast(d.ok?'Cadre Photo affiché ✓':'Erreur photo');}});}}\"></label>\
                  <div style='display:flex;gap:6px'>\
                    <input id='clip_txt' class='search' type='text' placeholder='Presse-papiers LAN (code, URL...)' style='margin:0;flex:1'>\
                    <button class='pill p-cyan' style='padding:6px 10px' onclick=\"fetch('/api/clipboard',{{method:'POST',body:JSON.stringify({{text:document.getElementById('clip_txt').value}})}}).then(function(){{toast('Copié sur TV ✓');}})\">📋</button>\
                  </div>\
                </div>\
                <div class='sec-title'>📊 Télémétrie Live (FPS · P99 · SoC · RAM)</div>\
                <div class='glass' style='margin-top:8px'>\
                  <div id='tel_txt' style='font-size:12px;color:#cbd5e1;margin-bottom:6px'>Chargement...</div>\
                  <svg id='tel_svg' viewBox='0 0 260 44' style='width:100%;height:44px;background:rgba(0,0,0,0.28);border-radius:8px'></svg>\
                </div>\
                <script>window._fpsH=[];setInterval(function(){{fetch('/api/telemetry').then(function(r){{return r.json();}}).then(function(d){{var el=document.getElementById('tel_txt');if(el)el.textContent=d.fps.toFixed(0)+' FPS (cible '+d.target_fps+') · P99 '+d.p99_ms.toFixed(1)+'ms · '+d.temp_c.toFixed(1)+'°C · RAM '+(d.vmrss_kb/1024).toFixed(1)+' Mo';window._fpsH.push(d.fps);if(window._fpsH.length>30)window._fpsH.shift();var pts=window._fpsH.map(function(v,i){{return (i*9)+','+(42-Math.min(40,v*0.64)).toFixed(1);}}).join(' ');var sv=document.getElementById('tel_svg');if(sv)sv.innerHTML='<polyline fill=\"none\" stroke=\"#38bdf8\" stroke-width=\"2\" points=\"'+pts+'\"/>';}}).catch(function(){{}});}},2000);</script>\
                <div class='sec-title'>🌦️ Ambiance Météo Live / Test</div>\
                <div class='glass' style='margin-top:8px'>\
                  <div class='grid3'>\
                    <button class='pill p-cyan' onclick=\"cmd('/convar?set=gaia_weather_fx&val=0','Météo Auto')\">🛰️ Auto</button>\
                    <button class='pill' onclick=\"cmd('/convar?set=gaia_weather_fx&val=2','Brouillard')\">🌫️ Brouillard</button>\
                    <button class='pill p-cyan' onclick=\"cmd('/convar?set=gaia_weather_fx&val=3','Pluie')\">🌧️ Pluie</button>\
                    <button class='pill p-mint' onclick=\"cmd('/convar?set=gaia_weather_fx&val=4','Neige')\">❄️ Neige</button>\
                    <button class='pill p-purp' onclick=\"cmd('/convar?set=gaia_weather_fx&val=5','Orage')\">⛈️ Orage</button>\
                    <button class='pill p-gold' onclick=\"cmd('/convar?set=gaia_weather_fx&val=1','Ciel Clair')\">🌌 Clair</button>\
                  </div>\
                </div>\
                <div class='sec-title'>📍 Ville, météo &amp; agenda</div>\
                <div class='glass' style='margin-top:8px'>\
                  <select id='citysel' class='search' style='margin-bottom:8px'>\
                    <option value='Qu%C3%A9bec|46.8139|-71.2080|America/Toronto'>Québec (Canada)</option>\
                    <option value='Paris|48.8566|2.3522|Europe/Paris'>Paris (France)</option>\
                    <option value='Montr%C3%A9al|45.5019|-73.5674|America/Toronto'>Montréal (Canada)</option>\
                    <option value='Lyon|45.7640|4.8357|Europe/Paris'>Lyon (France)</option>\
                    <option value='Londres|51.5074|-0.1278|Europe/London'>Londres (UK)</option>\
                    <option value='Tokyo|35.6762|139.6503|Asia/Tokyo'>Tokyo (Japon)</option>\
                    <option value='New York|40.7128|-74.0060|America/New_York'>New York (USA)</option>\
                  </select>\
                  <input id='cityemail' class='search' type='text' placeholder='Courriel affiché (agenda)' style='margin-bottom:8px'>\
                  <button class='pill p-mint' onclick='applyCity()'>📍 Appliquer la ville</button>\
                </div>\
                <div class='glass' style='margin-top:8px'>\
                  <input id='wolmac' class='search' type='text' placeholder='MAC PC (ex: AA:BB:CC:DD:EE:FF)' style='margin-bottom:8px'>\
                  <div class='grid2' style='margin-bottom:8px'>\
                    <button class='pill p-gold' onclick='wakePc()'>⚡ Réveiller PC (WOL)</button>\
                    <button class='pill p-cyan' onclick='runDiag()'>🩺 Diag Live</button>\
                  </div>\
                  <div class='tip' style='margin-bottom:8px'><b>Envoyer un WAD / ROM vers la TV :</b> (.wad, .nes, .sfc, .gba, .md, .zip)</div>\
                  <input id='romfile' type='file' style='width:100%;color:#cbd5e1;font-size:12px;margin-bottom:8px'>\
                  <div class='grid2'>\
                    <button class='pill p-mint' onclick='uploadRom()'>📤 Envoyer sur TV</button>\
                    <button class='pill p-cyan' onclick='scanRoms()'>🔍 Scanner USB / TV</button>\
                  </div>\
                  <div id='romlist' class='grid-games' style='margin-top:8px'></div>\
                </div>\
                <div class='sec-row'><div class='sec-title'>🛍️ GAIA Open Store (Apps &amp; Packs Libres)</div><button class='mini-off' style='color:#6ee7b7;border-color:rgba(52,211,153,0.45);background:rgba(12,44,36,0.35)' onclick='loadStore()'>Actualiser</button></div>\
                <div class='glass'>\
                  <div class='tip' id='storestat' style='margin-bottom:8px'>Catalogue Open-Source (GitHub Releases · F-Droid · Freedoom)</div>\
                  <div id='storegrid' class='grid2'></div>\
                </div>\
                <div class='sec-row'><div class='sec-title'>🧩 90 Modules GAIA</div><button class='mini-off' style='color:#7dd3fc;border-color:rgba(56,189,248,0.45);background:rgba(14,116,144,0.22)' onclick='loadMods90()'>Actualiser</button></div>\
                <div class='glass'>\
                  <div class='grid3' style='margin-bottom:8px'>\
                    <button class='pill p-gold' onclick='setFam(0)'>🎮 Gaming</button>\
                    <button class='pill p-mint' onclick='setFam(1)'>🎵 Audio</button>\
                    <button class='pill p-cyan' onclick='setFam(2)'>🎬 Vidéo</button>\
                    <button class='pill p-gold' onclick='setFam(3)'>📅 Quotidien</button>\
                    <button class='pill p-purp' onclick='setFam(4)'>🏠 Domotique</button>\
                    <button class='pill p-cyan' onclick='setFam(5)'>⚙️ Système</button>\
                  </div>\
                  <div id='mod90grid' class='grid2'></div>\
                </div>\
                <div class='sec-title'>🎮 Catalogue 36 Jeux (1-Clic)</div>\
                <div class='glass'>\
                  <input id='gsearch' class='search' type='text' placeholder='🔍 Filtrer un jeu (DOOM, Zelda, Mario...)' oninput='filterGames()'>\
                  <div class='tip'>💡 <b>Compagnon Jeux :</b> DOOM (IDDQD / IDKFA) · RétroArch (Select+Start = Menu) · HDMI 1 (4K 144Hz VRR)</div>\
                </div>\
                <div class='grid-games' id='ggrid'>{}</div>\
                </div><div id='toast'></div>\
                <script>function showHealth(){{fetch('/api/health').then(function(r){{return r.json();}}).then(function(d){{toast('PID '+d.pid+' | '+d.vmrss_kb+' Ko | '+d.theme+(d.ktx_dir?' | KTX OK':' | KTX MANQUANT'));}});}}function savePostit(){{var v=document.getElementById('postit_txt').value;fetch('/api/postit/set?text='+encodeURIComponent(v)).then(function(){{toast('Post-It mis à jour ✓');}});}}function clearPostit(){{document.getElementById('postit_txt').value='';fetch('/api/postit/set?text=').then(function(){{toast('Post-It effacé ✓');}});}}function loadFamList(){{var k=document.getElementById('listkind').value;fetch('/api/list?kind='+k).then(function(r){{return r.json();}}).then(function(d){{var el=document.getElementById('famlist');if(!el)return;if(!d.items||!d.items.length){{el.innerHTML='Liste vide';return;}}el.innerHTML=d.items.map(function(it){{return '<div onclick=\"toggleFamItem('+it.idx+')\" style=\"cursor:pointer;padding:4px 0;text-decoration:'+(it.done?'line-through':'none')+';opacity:'+(it.done?'0.55':'1')+'\">'+(it.done?'☑️ ':'⬜ ')+it.text+'</div>';}}).join('');}}).catch(function(){{}});}}function addFamItem(){{var k=document.getElementById('listkind').value,v=document.getElementById('listitem').value;if(!v)return;fetch('/api/list/add?kind='+k+'&text='+encodeURIComponent(v)).then(function(){{document.getElementById('listitem').value='';loadFamList();}});}}function toggleFamItem(idx){{var k=document.getElementById('listkind').value;fetch('/api/list/toggle?kind='+k+'&idx='+idx).then(function(){{loadFamList();}});}}function sendGemini(){{var v=document.getElementById('gem_q').value;if(!v)return;fetch('/api/gemini/cmd?q='+encodeURIComponent(v)).then(function(r){{return r.json();}}).then(function(d){{toast(d.msg||'Exécuté ✓');syncState();}});}}function runScene(n){{fetch('/api/scene?name='+n).then(function(r){{return r.json();}}).then(function(d){{toast(d.msg||'Scène activée ✓');syncState();}});}}function loadLinks(){{fetch('/api/links').then(function(r){{return r.json();}}).then(function(d){{var el=document.getElementById('linklist');if(!el)return;el.innerHTML=(d.rules||[]).map(function(r){{return '<div>⚡ Module <b>#'+r.trigger+'</b> → '+r.targets.map(function(t){{return '#'+t;}}).join(', ')+'</div>';}}).join('');}}).catch(function(){{}});}}function toggleCalib(){{fetch('/calib/toggle').then(function(r){{return r.json();}}).then(function(d){{toast('Mire : '+d.label);}});}}function runSpeedtest(){{var t0=performance.now();fetch('/api/speedtest').then(function(r){{return r.arrayBuffer();}}).then(function(b){{var ms=Math.max(1,performance.now()-t0);var mbps=((b.byteLength*8)/(ms*1000)).toFixed(1);toast('Débit LAN TV : '+mbps+' Mbps ✓');}});}}function toast(msg){{var t=document.getElementById('toast');t.textContent=msg;t.style.opacity=1;clearTimeout(window._tt);window._tt=setTimeout(function(){{t.style.opacity=0;}},1600);}}function cmd(u,lbl){{fetch(u).then(function(){{toast(lbl+' ✓');}});}}function setBtnState(el,on){{if(!el)return;el.classList.toggle('on',!!on);var st=el.querySelector('.st');if(st)st.textContent=on?'ON':'OFF';}}function syncState(){{fetch('/api/convars').then(function(r){{return r.json();}}).then(function(d){{setBtnState(document.getElementById('thm-0'),d.gaia_theme===0);setBtnState(document.getElementById('thm-1'),d.gaia_theme===1);setBtnState(document.getElementById('thm-2'),d.gaia_theme===2);var mods=document.querySelectorAll('[data-cvar]');for(var i=0;i<mods.length;i++){{var el=mods[i],k=el.getAttribute('data-cvar'),v=d[k],on=false;if(k==='gaia_eq')on=(v==='Clarté Dialogues');else if(k==='gaia_colorblind')on=(Number(v)>0);else on=!!v;setBtnState(el,on);}}}}).catch(function(){{}});}}function toggleMod(el,lbl){{var next=!el.classList.contains('on'),k=el.getAttribute('data-cvar'),val=el.getAttribute(next?'data-on':'data-off');setBtnState(el,next);fetch('/convar?set='+k+'&val='+val).then(function(){{toast(lbl+(next?' : ON ✓':' : OFF ✓'));syncState();}});}}function setTheme(idx,lbl){{fetch('/convar?set=gaia_theme&val='+idx).then(function(){{toast(lbl+' ✓');syncState();}});}}function disableAllModules(){{var mods=document.querySelectorAll('[data-cvar]');var ps=[];for(var i=0;i<mods.length;i++){{var el=mods[i],k=el.getAttribute('data-cvar'),off=el.getAttribute('data-off');setBtnState(el,false);ps.push(fetch('/convar?set='+k+'&val='+off));}}Promise.all(ps).then(function(){{toast('Tous les modules OFF ✓');syncState();}});}}function applyProfile(p){{var cmds=[];if(p==='cinema'){{cmds=[['/nav/scene/cinema'],['gaia_eq','2'],['gaia_virtual_bass','1'],['gaia_drc','0']];}}else if(p==='retro'){{cmds=[['/nav/scene/retro'],['gaia_target_fps','60'],['gaia_eq','0'],['gaia_drc','0']];}}else if(p==='night'){{cmds=[['/nav/scene/night'],['gaia_drc','1'],['gaia_music','1'],['gaia_target_fps','30']];}}else{{cmds=[['/nav/scene/standard'],['gaia_eq','0'],['gaia_drc','0'],['gaia_virtual_bass','0'],['gaia_music','0']];}}var ps=cmds.map(function(c){{return c.length===1?fetch(c[0]):fetch('/convar?set='+c[0]+'&val='+c[1]);}});Promise.all(ps).then(function(){{toast('Profil '+p+' appliqué ✓');syncState();}});}}function loadSky(){{fetch('/api/solar/sky').then(function(r){{return r.json();}}).then(function(s){{var vis=s.planets.filter(function(p){{return p.visible;}}).map(function(p){{return p.name+' '+Math.round(p.alt)+'°';}});var txt='🌕 Lune '+s.moon_pct+'% · 🛰️ ISS '+Math.round(s.iss_alt_qc)+'° (+'+s.iss_next_min+'m max '+s.iss_next_elev+'°) · ☀️ '+s.sun_elev_qc+'°';if(vis.length)txt+='<br>🔭 Visibles ce soir : <b>'+vis.join(' · ')+'</b>';else txt+='<br>🔭 Planètes majeures sous l\\'horizon actuellement';document.getElementById('skysum').innerHTML=txt;drawSkyPolar(s);}}).catch(function(){{}});}}function drawSkyPolar(s){{var cv=document.getElementById('skycanvas');if(!cv||!cv.getContext)return;var ctx=cv.getContext('2d'),cx=130,cy=130,R=112;ctx.clearRect(0,0,260,260);ctx.strokeStyle='rgba(148,197,255,0.22)';ctx.lineWidth=1;[0.33,0.66,1].forEach(function(k){{ctx.beginPath();ctx.arc(cx,cy,R*k,0,Math.PI*2);ctx.stroke();}});ctx.fillStyle='#94a3b8';ctx.font='10px sans-serif';ctx.fillText('N',cx-4,cy-R-4);ctx.fillText('S',cx-3,cy+R+11);ctx.fillText('E',cx+R+4,cy+4);ctx.fillText('O',cx-R-12,cy+4);s.planets.forEach(function(p){{if(p.alt<=0)return;var r=R*(90-p.alt)/90,th=(p.az-90)*Math.PI/180,px=cx+r*Math.cos(th),py=cy+r*Math.sin(th);ctx.fillStyle='#fde68a';ctx.beginPath();ctx.arc(px,py,4,0,Math.PI*2);ctx.fill();ctx.fillStyle='#e2e8f0';ctx.fillText(p.name,px+6,py+3);}});}}function voiceCmd(){{fetch('/api/voice').then(function(r){{return r.json();}}).then(function(d){{toast(d.msg+' ✓');}});}}function startSse(){{if(!window.EventSource)return;var es=new EventSource('/api/events');es.onmessage=function(e){{try{{var d=JSON.parse(e.data);var s=document.getElementById('soc_v'),r=document.getElementById('ram_v'),u=document.getElementById('sun_v');if(s)s.textContent=d.temp.toFixed(1)+'°C';if(r)r.textContent=d.ram+' Mo';if(u)u.textContent=d.sun.toFixed(1)+'°';if(d.store&&d.store.id){{var el=document.getElementById('storestat');if(el)el.innerHTML='⏳ <b>'+d.store.id+'</b> : '+d.store.state+' ('+d.store.pct+'%)';}}}}catch(_){{}}}};}}function wakePc(){{var m=document.getElementById('wolmac').value.trim();var u=m?'/api/wol?mac='+encodeURIComponent(m):'/api/wol';fetch(u).then(function(r){{return r.json();}}).then(function(d){{toast(d.msg+' ✓');}});}}function sendKbd(){{var t=document.getElementById('kbdtxt').value.trim();if(!t){{toast('Saisis un texte');return;}}fetch('/api/kbd?text='+encodeURIComponent(t)).then(function(){{toast('Texte envoyé sur TV ✓');}});}}function castUrl(){{var u=document.getElementById('kbdtxt').value.trim();if(!u||u.indexOf('http')!==0){{toast('URL http(s):// requise');return;}}fetch('/api/cast?url='+encodeURIComponent(u)).then(function(){{toast('Cast lancé sur TV ✓');}});}}function runDiag(){{fetch('/api/toolbox/diag').then(function(r){{return r.json();}}).then(function(d){{toast('SoC '+d.temp_c+'°C · RAM '+d.ram_mb+' Mo · '+d.roms+' ROMs ✓');}});}}window._m90=[];window._fam=0;function setFam(f){{window._fam=f;renderMods90();}}function renderMods90(){{var box=document.getElementById('mod90grid');if(!box)return;var list=window._m90.filter(function(m){{return m.fam===window._fam;}});box.innerHTML=list.map(function(m){{var isTog=(m.kind===0);var badge=isTog?(m.active?'ON':'OFF'):'▶';return '<button class=\"pill mod '+(isTog&&m.active?'on':'')+'\" onclick=\"toggleMod90('+m.id+',\\''+m.name.replace(/'/g,'')+'\\')\"><span>'+m.name+'</span><span class=\"st\">'+badge+'</span></button>';}}).join('');}}function loadWolMac(){{fetch('/api/toolbox/diag').then(function(r){{return r.json();}}).then(function(d){{var inp=document.getElementById('wolmac');if(inp&&d.wol_mac&&!inp.value)inp.value=d.wol_mac;}}).catch(function(){{}});}}function loadMods90(){{fetch('/api/modules90').then(function(r){{return r.json();}}).then(function(arr){{window._m90=arr;renderMods90();}}).catch(function(){{}});}}function toggleMod90(id,nm){{fetch('/api/modules90/toggle?id='+id).then(function(){{toast(nm+' ✓');setTimeout(loadMods90,180);}});}}function loadStore(){{fetch('/api/store').then(function(r){{return r.json();}}).then(function(arr){{var box=document.getElementById('storegrid');if(!box)return;box.innerHTML=arr.map(function(a){{var badge=a.installed?'<span class=\"st\">Installé ✓</span>':'<span class=\"st\">⬇ DL</span>';return '<button class=\"pill mod '+(a.installed?'on':'p-cyan')+'\" onclick=\"dlStore(\\''+a.id+'\\',\\''+a.name+'\\')\"><span><b>'+a.name+'</b><br><small style=\"color:#94a3b8;font-size:10px\">'+a.cat+'</small></span>'+badge+'</button>';}}).join('');}}).catch(function(){{}});}}function dlStore(id,nm){{toast('Téléchargement '+nm+'...');fetch('/api/store/dl?id='+id).then(function(r){{return r.json();}}).then(function(d){{toast(d.msg+' ✓');pollStore();}});}}function pollStore(){{var n=0;var iv=setInterval(function(){{n++;fetch('/api/store/status').then(function(r){{return r.json();}}).then(function(s){{var el=document.getElementById('storestat');if(el&&s.id)el.innerHTML='⏳ <b>'+s.id+'</b> : '+s.state+' ('+s.pct+'%) — '+s.msg;if(s.state==='done'||s.state==='error'||n>40){{clearInterval(iv);loadStore();scanRoms();}}}}).catch(function(){{clearInterval(iv);}});}},1500);}}function scanRoms(){{fetch('/api/roms').then(function(r){{return r.json();}}).then(function(arr){{var box=document.getElementById('romlist');if(!arr.length){{box.innerHTML='<div class=\"tip\">Aucune ROM/WAD détectée</div>';return;}}box.innerHTML=arr.slice(0,12).map(function(x){{return '<button class=\"gbtn\" style=\"border-left:4px solid #38bdf8\" onclick=\"cmd(\\'/api/launch_path?path='+encodeURIComponent(x.path)+'\\',\\''+x.title+'\\')\"><b>'+x.title+'</b><small>'+x.system+' · '+x.size_kb+' Ko</small></button>';}}).join('');toast(arr.length+' ROMs/WADs détectées ✓');}}).catch(function(){{}});}}function uploadRom(){{var inp=document.getElementById('romfile');if(!inp.files||!inp.files[0]){{toast('Choisis un fichier d\\'abord');return;}}var f=inp.files[0];toast('Envoi de '+f.name+'...');fetch('/api/upload?name='+encodeURIComponent(f.name),{{method:'POST',body:f}}).then(function(r){{return r.json();}}).then(function(d){{if(d.ok){{toast(f.name+' envoyé ('+Math.round(d.bytes/1024)+' Ko) ✓');scanRoms();}}else{{toast('Format non supporté');}}}}).catch(function(){{toast('Erreur transfert');}});}}function filterGames(){{var q=document.getElementById('gsearch').value.toLowerCase();var btns=document.querySelectorAll('#ggrid .gbtn');for(var i=0;i<btns.length;i++){{btns[i].style.display=btns[i].innerText.toLowerCase().indexOf(q)>=0?'flex':'none';}}}}function saveHa(){{var v=document.getElementById('ha_cfg').value.trim();if(!v)return;fetch('/api/ha/config',{{method:'POST',body:v}}).then(function(r){{return r.json();}}).then(function(d){{toast(d.ok?'Home Assistant enregistré ✓':'Format URL|TOKEN requis');loadHa();}});}}function loadHa(){{fetch('/api/ha/entities').then(function(r){{return r.json();}}).then(function(d){{var el=document.getElementById('halist');if(!el)return;if(!d.ok){{el.innerHTML='<div class=\"tip\">'+(d.error||'Configurer URL|TOKEN')+'</div>';return;}}el.innerHTML=(d.entities||[]).map(function(e){{var on=(e.state==='on');return '<button class=\"pill mod '+(on?'on':'')+'\" onclick=\"toggleHa(\\''+e.id+'\\')\"><span>'+e.id.split('.')[1]+'</span><span class=\"st\">'+e.state.toUpperCase()+'</span></button>';}}).join('');}}).catch(function(){{}});}}function toggleHa(id){{fetch('/api/ha/toggle?entity='+encodeURIComponent(id)).then(function(){{toast(id+' basculé ✓');setTimeout(loadHa,300);}});}}syncState();loadSky();scanRoms();loadMods90();loadStore();loadWolMac();loadBootStatus();loadTiles();loadFamList();loadLinks();loadHa();loadVpn();loadSleep();loadAccounts();setInterval(loadVpn,4000);setInterval(loadSleep,5000);startSse();function loadAccounts(){{fetch('/api/accounts').then(function(r){{return r.json();}}).then(function(arr){{var box=document.getElementById('acclist');if(!box)return;if(!arr.length){{box.innerHTML='<div class=\"tip\">Aucun compte configuré (utilise le calendrier local TV)</div>';return;}}box.innerHTML=arr.map(function(a){{return '<div style=\"display:flex;justify-content:space-between;align-items:center;padding:6px 0;border-bottom:1px solid rgba(255,255,255,0.08)\"><span><b>'+a.label+'</b> · '+a.email+' <small style=\"color:#94a3b8\">['+a.kind+']</small></span><button class=\"pill\" style=\"padding:3px 8px\" onclick=\"delAcc('+a.id+')\">✕</button></div>';}}).join('');}}).catch(function(){{}});}}function addAcc(){{var l=document.getElementById('acclbl').value;var e=document.getElementById('accmail').value;var k=document.getElementById('acckind').value;var u=document.getElementById('accurl').value;fetch('/api/accounts/add?label='+encodeURIComponent(l)+'&email='+encodeURIComponent(e)+'&kind='+encodeURIComponent(k)+'&url='+encodeURIComponent(u)).then(function(r){{return r.json();}}).then(function(d){{if(d.ok){{toast('Compte connecté ✓');document.getElementById('accmail').value='';document.getElementById('accurl').value='';loadAccounts();}}else toast(d.error||'Erreur');}});}}function delAcc(id){{fetch('/api/accounts/remove?id='+id).then(function(){{toast('Compte supprimé ✓');loadAccounts();}});}}function loadSleep(){{fetch('/api/sleep/status').then(function(r){{return r.json();}}).then(function(d){{var el=document.getElementById('sleepstat');if(el)el.textContent=d.active?('Veille dans '+Math.floor(d.remaining_secs/60)+'m '+(d.remaining_secs%60)+'s'):'Désactivée';}}).catch(function(){{}});}}function setSleep(m){{fetch('/api/sleep?min='+m).then(function(){{toast(m?('Veille dans '+m+' min ✓'):'Minuterie OFF ✓');loadSleep();}});}}function loadVpn(){{fetch('/api/vpn/status').then(function(r){{return r.json();}}).then(function(d){{var el=document.getElementById('vpnstat');if(el){{var ip=d.exit_ip?(' · '+d.exit_ip+' ('+d.exit_location+')'):'';var tr=(d.rx_kb||d.tx_kb)?(' · ↓'+d.rx_kb+'K ↑'+d.tx_kb+'K'):'';el.innerHTML='<b>'+d.label+'</b> ['+d.state+']'+ip+tr+(d.error?' — <span style=\"color:#f87171\">'+d.error+'</span>':'');}}['off','qc','fr'].forEach(function(k){{var b=document.getElementById('vpn-'+k);if(b)b.classList.toggle('on',d.region===k);}});}}).catch(function(){{}});}}function switchVpn(reg){{fetch('/api/vpn/switch?region='+reg).then(function(r){{return r.json();}}).then(function(d){{toast('VPN : '+d.label);loadVpn();}});}}function saveVpnConf(){{var reg=document.getElementById('vpnreg').value;var txt=document.getElementById('vpnconf').value;fetch('/api/vpn/config?region='+reg,{{method:'POST',body:txt}}).then(function(r){{return r.json();}}).then(function(d){{if(d.ok){{toast('Config '+reg.toUpperCase()+' enregistrée ✓');loadVpn();}}else toast(d.error||'Config invalide');}});}}function loadBootStatus(){{fetch('/api/boot_status').then(function(r){{return r.json();}}).then(function(d){{var sel=document.getElementById('bootsel');if(sel&&d.boot_target)sel.value=d.boot_target;}}).catch(function(){{}});}}function applyBoot(){{var v=document.getElementById('bootsel').value;fetch('/api/boot?target='+encodeURIComponent(v)).then(function(r){{return r.json();}}).then(function(){{toast('Boot Direct : '+v+' ✓');}});}}function loadTiles(){{fetch('/api/tiles').then(function(r){{return r.json();}}).then(function(arr){{var box=document.getElementById('tilecfg');if(!box)return;box.innerHTML=arr.map(function(t){{var mv=t.dock_pos>=0?'<button class=\"pill\" style=\"padding:4px 8px\" onclick=\"moveTile('+t.id+',-1)\">◀</button><button class=\"pill\" style=\"padding:4px 8px\" onclick=\"moveTile('+t.id+',1)\">▶</button>':'';return '<div style=\"display:flex;gap:6px;align-items:center;margin-bottom:6px\"><input id=\"tn_'+t.id+'\" class=\"search\" style=\"margin:0;flex:1;padding:6px 8px\" value=\"'+t.title.replace(/\"/g,'&quot;')+'\"><button class=\"pill p-cyan\" style=\"padding:4px 8px\" onclick=\"renameTile('+t.id+')\">💾</button>'+mv+'<button class=\"pill '+(t.hidden?'':'on')+'\" style=\"padding:4px 8px\" onclick=\"toggleTile('+t.id+','+(!t.hidden?1:0)+')\">'+(t.hidden?'Masqué':'Visible')+'</button></div>';}}).join('');}}).catch(function(){{}});}}function renameTile(id){{var v=document.getElementById('tn_'+id).value;fetch('/api/tiles/set?id='+id+'&title='+encodeURIComponent(v)).then(function(){{toast('Tuile renommée ✓');loadTiles();}});}}function toggleTile(id,hid){{fetch('/api/tiles/hide?id='+id+'&hidden='+hid).then(function(r){{return r.json();}}).then(function(d){{if(!d.ok)toast('Au moins 1 tuile requise');else toast(hid?'Tuile masquée ✓':'Tuile affichée ✓');loadTiles();}});}}function moveTile(id,dir){{fetch('/api/tiles/move?id='+id+'&dir='+dir).then(function(){{toast('Ordre mis à jour ✓');loadTiles();}});}}function resetTiles(){{fetch('/api/tiles/reset').then(function(){{toast('Tuiles réinitialisées ✓');loadTiles();}});}}function applyCity(){{var p=document.getElementById('citysel').value.split('|');var e=document.getElementById('cityemail').value;var u='/city/set?name='+p[0]+'&lat='+p[1]+'&lon='+p[2]+'&tz='+p[3]+(e?'&email='+encodeURIComponent(e):'');fetch(u).then(function(r){{return r.json();}}).then(function(d){{toast('Ville : '+p[0]+' ✓');}});}}</script>\
                </body></html>",
                h, m, temp, free_ram, sun_el, rec_title, rec_sub, tv_ip, game_buttons
    )
}
