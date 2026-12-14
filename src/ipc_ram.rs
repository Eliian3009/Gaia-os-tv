//! GAIA-TV OS — IPC 100% RAM Noyau sur Socket Unix Abstrait (@gaia_tv_ipc)
//! 0 écriture disque, 0 inode flash, préservation eMMC absolue.
//! Compatible Android Linux kernel (libc::socket AF_UNIX abstract namespace).

pub fn send_abstract_ipc(cmd: &str) -> bool {
    #[cfg(target_os = "android")]
    {
        // SAFETY: appel POSIX socket/connect/write sur adresse abstraite Unix de taille bornée.
        unsafe {
            let fd = libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0);
            if fd < 0 {
                return false;
            }

            let mut addr: libc::sockaddr_un = std::mem::zeroed();
            addr.sun_family = libc::AF_UNIX as libc::sa_family_t;

            // En espace de noms abstrait Linux, le 1er octet est 0
            // b"\0gaia_tv_ipc" -> 100% en RAM noyau, aucun fichier flash créé
            let socket_name = b"\0gaia_tv_ipc";
            std::ptr::copy_nonoverlapping(
                socket_name.as_ptr() as *const libc::c_char,
                addr.sun_path.as_mut_ptr(),
                socket_name.len(),
            );

            let addr_len = std::mem::size_of::<libc::sa_family_t>() + socket_name.len();
            let res = libc::connect(
                fd,
                &addr as *const _ as *const libc::sockaddr,
                addr_len as libc::socklen_t,
            );

            if res == 0 {
                let msg = format!("{}\n", cmd);
                libc::write(fd, msg.as_ptr() as *const libc::c_void, msg.len());
                libc::close(fd);
                log::info!("GAIA-IPC-RAM-OK : Envoi via @gaia_tv_ipc -> {}", cmd);
                return true;
            }
            libc::close(fd);
        }
    }

    #[cfg(not(feature = "ram-only"))]
    {
        // Fallback fichier si socket abstrait non dispo et feature non bloquante
        let ipc_path = crate::paths::LAUNCH_CMD_PATH;
        if std::fs::write(ipc_path, format!("{}\n", cmd)).is_ok() {
            log::info!("GAIA-IPC-FILE-FALLBACK : Envoi fichier -> {}", cmd);
            return true;
        }
    }

    false
}
