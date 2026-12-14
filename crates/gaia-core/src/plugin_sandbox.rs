//! GAIA-TV OS — Sandbox de Plugins / Widgets à budget de fuel strict (Lot 19.3)
//! Garantit qu'un widget tiers ne peut dépasser son budget RAM (<= 4 Mio), ne peut accéder
//! au système de fichiers / réseau brut, et est interrompu immédiatement si son fuel s'épuise.

pub const PLUGIN_MAX_MEM_KB: u32 = 4096;
pub const PLUGIN_MAX_FUEL: u64 = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginPermission {
    ReadClock,
    ReadWeather,
    RenderWidget,
    FsWrite,
    RawNetwork,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginManifest {
    pub id: String,
    pub mem_limit_kb: u32,
    pub fuel_budget: u64,
    pub permissions: Vec<PluginPermission>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SandboxError {
    InvalidId,
    MemoryLimitExceeded,
    FuelBudgetExceeded,
    ForbiddenPermission(PluginPermission),
    FuelExhausted,
    StackUnderflow,
}

pub fn validate_plugin_manifest(m: &PluginManifest) -> Result<(), SandboxError> {
    if m.id.is_empty() || m.id.len() > 48 {
        return Err(SandboxError::InvalidId);
    }
    if m.mem_limit_kb == 0 || m.mem_limit_kb > PLUGIN_MAX_MEM_KB {
        return Err(SandboxError::MemoryLimitExceeded);
    }
    if m.fuel_budget == 0 || m.fuel_budget > PLUGIN_MAX_FUEL {
        return Err(SandboxError::FuelBudgetExceeded);
    }
    for &perm in &m.permissions {
        if matches!(perm, PluginPermission::FsWrite | PluginPermission::RawNetwork) {
            return Err(SandboxError::ForbiddenPermission(perm));
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidgetOp {
    Push(i32),
    Add,
    Sub,
    JumpIfPos(usize),
    Halt,
}

/// Exécute un micro-programme widget dans un bac à sable borné en fuel (0 alloc illimitée).
pub fn execute_widget_sandbox(ops: &[WidgetOp], mut fuel: u64) -> Result<i32, SandboxError> {
    let mut stack: Vec<i32> = Vec::with_capacity(32);
    let mut pc = 0usize;
    while pc < ops.len() {
        if fuel == 0 {
            return Err(SandboxError::FuelExhausted);
        }
        fuel -= 1;
        match ops[pc] {
            WidgetOp::Push(v) => {
                if stack.len() < 64 {
                    stack.push(v);
                }
                pc += 1;
            }
            WidgetOp::Add => {
                let b = stack.pop().ok_or(SandboxError::StackUnderflow)?;
                let a = stack.pop().ok_or(SandboxError::StackUnderflow)?;
                stack.push(a.wrapping_add(b));
                pc += 1;
            }
            WidgetOp::Sub => {
                let b = stack.pop().ok_or(SandboxError::StackUnderflow)?;
                let a = stack.pop().ok_or(SandboxError::StackUnderflow)?;
                stack.push(a.wrapping_sub(b));
                pc += 1;
            }
            WidgetOp::JumpIfPos(target) => {
                let top = *stack.last().ok_or(SandboxError::StackUnderflow)?;
                if top > 0 && target < ops.len() {
                    pc = target;
                } else {
                    pc += 1;
                }
            }
            WidgetOp::Halt => break,
        }
    }
    Ok(stack.pop().unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sandbox_rejects_dangerous_permissions_and_halts_infinite_loop_by_fuel() {
        let bad = PluginManifest {
            id: "evil".into(),
            mem_limit_kb: 512,
            fuel_budget: 1000,
            permissions: vec![PluginPermission::RenderWidget, PluginPermission::FsWrite],
        };
        assert_eq!(
            validate_plugin_manifest(&bad),
            Err(SandboxError::ForbiddenPermission(PluginPermission::FsWrite))
        );

        let good = PluginManifest {
            id: "transit-qc".into(),
            mem_limit_kb: 1024,
            fuel_budget: 5000,
            permissions: vec![PluginPermission::ReadClock, PluginPermission::RenderWidget],
        };
        assert!(validate_plugin_manifest(&good).is_ok());

        // Calcul valide : 10 + 32 = 42
        let ok_prog = [WidgetOp::Push(10), WidgetOp::Push(32), WidgetOp::Add, WidgetOp::Halt];
        assert_eq!(execute_widget_sandbox(&ok_prog, 100), Ok(42));

        // Boucle infinie -> tuée par FuelExhausted sans bloquer le thread 60 FPS
        let inf_loop = [WidgetOp::Push(1), WidgetOp::JumpIfPos(0)];
        assert_eq!(execute_widget_sandbox(&inf_loop, 250), Err(SandboxError::FuelExhausted));
    }
}
