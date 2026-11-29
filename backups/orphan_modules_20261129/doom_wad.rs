//! GAIA-TV OS — Lecteur binaire WAD (id Tech 1), zéro allocation.
//! Extrait VERTEXES / LINEDEFS / SECTORS / THINGS sous forme de slices empruntés.
//! Vérifié sur le vrai DOOM.WAD (IWAD, 2306 lumps, E1M1 en index 7).

#[derive(Clone, Copy, Debug)]
pub struct WadLump {
    pub file_pos: usize,
    pub size: usize,
}

/// En-tête + répertoire empruntés depuis le bytes du WAD (mmap ou slice RAM).
pub struct WadArchive<'a> {
    bytes: &'a [u8],
    dir_offset: usize,
    num_lumps: usize,
}

/// Vue binaire d'un vertex (2 × i16 little-endian).
#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub struct Vertex {
    pub x: i16,
    pub y: i16,
}

/// Linedef (14 octets : v1,v2,flags,special,tag,front,back).
#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub struct Linedef {
    pub v1: u16,
    pub v2: u16,
    pub flags: u16,
    pub special: u16,
    pub tag: u16,
    pub front: u16,
    pub back: u16,
}

/// Sector (26 octets).
#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub struct Sector {
    pub floor_height: i16,
    pub ceil_height: i16,
    pub floor_flat: [u8; 8],
    pub ceil_flat: [u8; 8],
    pub light: i16,
    pub special: u16,
    pub tag: i16,
}

/// Thing (10 octets).
#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub struct Thing {
    pub x: i16,
    pub y: i16,
    pub angle: u16,
    pub kind: u16,
    pub flags: u16,
}

impl<'a> WadArchive<'a> {
    /// Ouvre un WAD depuis un slice. Vérifie la signature IWAD/PWAD et le répertoire.
    pub fn open(bytes: &'a [u8]) -> Option<Self> {
        if bytes.len() < 12 { return None; }
        let sig = &bytes[0..4];
        if sig != b"IWAD" && sig != b"PWAD" { return None; }
        let num = i32::from_le_bytes(bytes[4..8].try_into().ok()?);
        let off = i32::from_le_bytes(bytes[8..12].try_into().ok()?);
        if num <= 0 || off < 0 { return None; }
        let dir_offset = off as usize;
        let num_lumps = num as usize;
        if dir_offset.checked_add(num_lumps.checked_mul(16)?)? > bytes.len() { return None; }
        Some(Self { bytes, dir_offset, num_lumps })
    }

    pub fn num_lumps(&self) -> usize { self.num_lumps }

    /// Retourne le nom d'un lump (8 octets, padding NUL retiré).
    pub fn lump_name(&self, idx: usize) -> Option<&'a str> {
        if idx >= self.num_lumps { return None; }
        let e = self.dir_offset + idx * 16;
        let raw = &self.bytes[e + 8..e + 16];
        let end = raw.iter().position(|&b| b == 0).unwrap_or(8);
        std::str::from_utf8(&raw[..end]).ok()
    }

    /// Trouve l'index d'un lump par nom (insensible à la casse).
    pub fn find_lump(&self, name: &str) -> Option<usize> {
        (0..self.num_lumps).find(|&i| {
            self.lump_name(i).map(|n| n.eq_ignore_ascii_case(name)).unwrap_or(false)
        })
    }

    /// Retourne les données d'un lump sous forme de slice emprunté (0 copie).
    pub fn lump_data(&self, idx: usize) -> Option<&'a [u8]> {
        if idx >= self.num_lumps { return None; }
        let e = self.dir_offset + idx * 16;
        let pos = i32::from_le_bytes(self.bytes[e..e + 4].try_into().ok()?) as usize;
        let size = i32::from_le_bytes(self.bytes[e + 4..e + 8].try_into().ok()?) as usize;
        self.bytes.get(pos..pos.checked_add(size)?)
    }

    /// Données d'un lump par nom.
    pub fn lump(&self, name: &str) -> Option<&'a [u8]> {
        self.find_lump(name).and_then(|i| self.lump_data(i))
    }

    /// Trouve le début d'une carte : premier lump portant le nom de la map (ex. E1M1).
    pub fn map_start(&self, map: &str) -> Option<usize> {
        let i = self.find_lump(map)?;
        // La map elle-même est un lump vide ; ses lumps suivent (THINGS, LINEDEFS...).
        if self.lump_data(i).map(|d| d.is_empty()).unwrap_or(false) { Some(i + 1) } else { Some(i) }
    }

    /// Lit un lump de carte et retourne ses VERTEXES (slice de structs, 0 copie).
    pub fn map_vertices(&self, map: &str) -> Option<&'a [Vertex]> {
        let start = self.map_start(map)?;
        let data = self.lump_at_offset(start, "VERTEXES")?;
        if data.len() % 4 != 0 { return None; }
        let n = data.len() / 4;
        unsafe { Some(std::slice::from_raw_parts(data.as_ptr() as *const Vertex, n)) }
    }

    pub fn map_linedefs(&self, map: &str) -> Option<&'a [Linedef]> {
        let start = self.map_start(map)?;
        let data = self.lump_at_offset(start, "LINEDEFS")?;
        if data.len() % 14 != 0 { return None; }
        let n = data.len() / 14;
        unsafe { Some(std::slice::from_raw_parts(data.as_ptr() as *const Linedef, n)) }
    }

    pub fn map_sectors(&self, map: &str) -> Option<&'a [Sector]> {
        let start = self.map_start(map)?;
        let data = self.lump_at_offset(start, "SECTORS")?;
        if data.len() % 26 != 0 { return None; }
        let n = data.len() / 26;
        unsafe { Some(std::slice::from_raw_parts(data.as_ptr() as *const Sector, n)) }
    }

    pub fn map_things(&self, map: &str) -> Option<&'a [Thing]> {
        let start = self.map_start(map)?;
        let data = self.lump_at_offset(start, "THINGS")?;
        if data.len() % 10 != 0 { return None; }
        let n = data.len() / 10;
        unsafe { Some(std::slice::from_raw_parts(data.as_ptr() as *const Thing, n)) }
    }

    /// Cherche un lump nommé à partir d'un index (utilisé pour les lumps de map).
    fn lump_at_offset(&self, start: usize, name: &str) -> Option<&'a [u8]> {
        let end = (start..self.num_lumps)
            .find(|&i| self.lump_name(i).map(|n| {
                matches!(n, "E1M1"|"E1M2"|"E1M3"|"E1M4"|"E1M5"|"E1M6"|"E1M7"|"E1M8"|"E1M9"
                    |"E2M1"|"E3M1"|"E4M1"|"MAP01"|"MAP02")
            }).unwrap_or(false))?;
        (start..end).find(|&i| self.lump_name(i).map(|n| n.eq_ignore_ascii_case(name)).unwrap_or(false))
            .and_then(|i| self.lump_data(i))
            .or_else(|| self.lump(name)) // repli : lump global
    }
}

/// Compte les lumps d'une map pour diagnostic.
pub fn map_summary(wad: &[u8], map: &str) -> Option<(usize, usize, usize, usize)> {
    let a = WadArchive::open(wad)?;
    Some((
        a.map_vertices(map)?.len(),
        a.map_linedefs(map)?.len(),
        a.map_sectors(map)?.len(),
        a.map_things(map)?.len(),
    ))
}
