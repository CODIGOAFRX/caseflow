//! Generador pseudoaleatorio con semilla (SplitMix64): la misma semilla produce el mismo caos.
//! No sirve para nada que tenga que ser secreto, y aquí no hace falta.

pub struct Azar(u64);

impl Azar {
    pub fn nuevo(semilla: u64) -> Self {
        Self(semilla)
    }

    pub fn siguiente(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Un índice entre 0 y `tope - 1`; con tope 0 devuelve 0.
    pub fn indice(&mut self, tope: usize) -> usize {
        (self.siguiente() % (tope.max(1) as u64)) as usize
    }

    /// Un entero entre `desde` y `hasta`, ambos incluidos.
    pub fn entre(&mut self, desde: i64, hasta: i64) -> i64 {
        let ancho = usize::try_from(hasta - desde + 1).unwrap_or(1);
        desde + self.indice(ancho) as i64
    }

    pub fn barajar<T>(&mut self, lista: &mut [T]) {
        for i in (1..lista.len()).rev() {
            lista.swap(i, self.indice(i + 1));
        }
    }
}
