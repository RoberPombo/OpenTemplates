//! Navegación circular entre workspaces, portada de
//! `OpenConfApp/src/domain/workspace/navigation.ts`.
//!
//! `current` puede ser -1 (ninguno seleccionado): avanzar empieza por el
//! primero y retroceder por el último.

pub fn cycle_workspace_index(current: i32, count: i32, delta: i32) -> i32 {
    if count <= 0 || delta == 0 {
        return -1;
    }
    let base = if current < 0 {
        if delta > 0 { -1 } else { 0 }
    } else {
        let remainder = current % count;
        if remainder < 0 {
            remainder + count
        } else {
            remainder
        }
    };
    (base + delta + count).rem_euclid(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avanza_y_retrocede_en_circulo() {
        assert_eq!(cycle_workspace_index(0, 3, 1), 1);
        assert_eq!(cycle_workspace_index(2, 3, 1), 0);
        assert_eq!(cycle_workspace_index(0, 3, -1), 2);
    }

    #[test]
    fn sin_seleccion_empieza_por_extremos() {
        assert_eq!(cycle_workspace_index(-1, 3, 1), 0);
        assert_eq!(cycle_workspace_index(-1, 3, -1), 2);
    }

    #[test]
    fn indice_fuera_de_rango_se_normaliza() {
        assert_eq!(cycle_workspace_index(9, 3, 1), 1);
        assert_eq!(cycle_workspace_index(-9, 3, -1), 2);
    }

    #[test]
    fn sin_workspaces_o_sin_delta_devuelve_menos_uno() {
        assert_eq!(cycle_workspace_index(0, 0, 1), -1);
        assert_eq!(cycle_workspace_index(0, 3, 0), -1);
        assert_eq!(cycle_workspace_index(0, -2, 1), -1);
    }
}
