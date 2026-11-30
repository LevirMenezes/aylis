//! O deslize da roda (o `ScrollBox` e o `Memo`), com a curva da rolagem nativa do navegador.
//! Medido no Edge com a roda de verdade (29/11, 160 Hz): um dente anda 100 pixels em ~190 ms,
//! começando devagar, acelerando e freando (1, 1, 1, 2, 2, 3... até 6 por quadro e de volta a
//! 1); com a roda girada sem parar, a velocidade sobe aos poucos e fica constante. Antes, o
//! Aylis começava cada dente na velocidade cheia e freava (10, 9, 9, 8... por quadro), e a roda
//! girada sem parar dava um tranco a cada dente (de 6 a 16 por quadro).
//!
//! A curva é a de Hermite cúbica: começa na velocidade `v0` e para no destino. Sem deslize em
//! andamento, `v0` é zero (a curva em S, como a do navegador); um dente no meio do caminho
//! muda o destino na velocidade de agora, limitada para não passar do destino.

/// Um deslize em andamento.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WheelGlide {
    from: f32,
    /// O destino.
    pub(crate) to: f32,
    /// Quando começou (o `Ui::time`, em segundos).
    at: f64,
    /// A velocidade no começo, em pontos por segundo.
    v0: f32,
    /// A duração, em segundos.
    secs: f32,
}

impl WheelGlide {
    /// Um deslize novo, de `from` a `to`, saindo do repouso (a curva em S).
    pub(crate) fn start(from: f32, to: f32, now: f64, ms: f32) -> Self {
        let secs = (ms / 1000.0).max(0.001);
        Self { from, to, at: now, v0: 0.0, secs }
    }

    /// O destino mudou para `to` agora: a curva recomeça de onde está, na velocidade de agora
    /// (no mesmo sentido do destino e sem passar dele; ao inverter o sentido, parte do zero).
    pub(crate) fn retarget(self, to: f32, now: f64, ms: f32) -> Self {
        let secs = (ms / 1000.0).max(0.001);
        let (from, _) = self.position(now);
        let v = self.velocity(now);
        let d = to - from;
        let most = 3.0 * d.abs() / secs;
        let v0 = if v * d > 0.0 { v.abs().min(most) * d.signum() } else { 0.0 };
        Self { from, to, at: now, v0, secs }
    }

    fn progress(&self, now: f64) -> f32 {
        (((now - self.at) as f32) / self.secs).clamp(0.0, 1.0)
    }

    /// A posição em `now` e se o deslize acabou.
    pub(crate) fn position(&self, now: f64) -> (f32, bool) {
        let k = self.progress(now);
        if k >= 1.0 {
            return (self.to, true);
        }
        let (k2, k3) = (k * k, k * k * k);
        let p = self.from * (2.0 * k3 - 3.0 * k2 + 1.0) + self.secs * self.v0 * (k3 - 2.0 * k2 + k) + self.to * (3.0 * k2 - 2.0 * k3);
        (p, false)
    }

    /// A velocidade em `now`, em pontos por segundo.
    pub(crate) fn velocity(&self, now: f64) -> f32 {
        let k = self.progress(now);
        if k >= 1.0 {
            return 0.0;
        }
        let k2 = k * k;
        (self.from * (6.0 * k2 - 6.0 * k) + self.to * (6.0 * k - 6.0 * k2)) / self.secs + self.v0 * (3.0 * k2 - 4.0 * k + 1.0)
    }
}

/// `y` no pixel da tela mais perto (a escala da janela do form vezes o zoom dele). Só um
/// deslocamento em pixels inteiros vira a cópia da rolagem (`FrameDamage::snapped`); com 1,5
/// pixel por ponto, uma posição fracionária fazia cada quadro do deslize repintar a área inteira
/// (numa tela 4K no navegador, ~17 ms por quadro em vez de ~6).
pub(crate) fn snap_to_pixel(ui: &aylis_core::Ui, id: aylis_core::ComponentId, y: f32) -> f32 {
    let form = ui.root_of(id);
    let scale = ui.form_scale(form) * ui.form_zoom(form);
    if scale > 0.0 && scale.is_finite() { (y * scale).round() / scale } else { y.round() }
}

#[cfg(test)]
mod tests {
    use super::WheelGlide;

    #[test]
    fn a_new_glide_starts_slow_and_stops_slow_like_the_browser() {
        // A curva em S (`3k² - 2k³`): devagar no começo e no fim, mais rápida no meio, como a
        // rolagem nativa medida no Edge.
        let g = WheelGlide::start(0.0, 100.0, 0.0, 180.0);
        for i in 0..=10 {
            let k = i as f32 / 10.0;
            let (p, _) = g.position(k as f64 * 0.18);
            assert!((p - 100.0 * (3.0 * k * k - 2.0 * k * k * k)).abs() < 0.01, "k {k}: {p}");
        }
        assert!(g.velocity(0.0).abs() < 0.01 && g.velocity(0.1799).abs() < 20.0, "parte e chega parado");
        assert_eq!(g.position(0.2), (100.0, true));
    }

    #[test]
    fn a_notch_in_the_middle_keeps_the_speed_and_never_passes_the_target() {
        let g = WheelGlide::start(0.0, 100.0, 0.0, 180.0);
        let now = 0.06;
        let before = g.velocity(now);
        let next = g.retarget(200.0, now, 180.0);
        assert!((next.velocity(now) - before).abs() < 0.5, "a velocidade continua ({before} → {})", next.velocity(now));
        assert!((next.position(now).0 - g.position(now).0).abs() < 0.01, "sem salto de posição");
        let mut last = next.position(now).0;
        for i in 1..=40 {
            let (p, _) = next.position(now + i as f64 * 0.005);
            assert!(p >= last - 0.001 && p <= 200.0 + 0.001, "sem voltar nem passar: {p}");
            last = p;
        }
        assert_eq!(next.position(now + 0.2), (200.0, true));
    }

    #[test]
    fn turning_the_wheel_without_stopping_has_no_jolt() {
        // Um dente a cada 50 ms (a roda girada sem parar), num monitor de 160 Hz: o salto da
        // velocidade de um quadro ao seguinte fica pequeno (antes, a cada dente a velocidade
        // voltava ao máximo).
        let (ms, step) = (180.0, 100.0);
        let mut g = WheelGlide::start(0.0, step, 0.0, ms);
        let (mut t, mut last_v, mut worst) = (0.0f64, g.velocity(0.0), 0.0f32);
        let mut next_notch = 0.05;
        while t < 0.6 {
            t += 1.0 / 160.0;
            if t >= next_notch {
                g = g.retarget(g.to + step, t, ms);
                next_notch += 0.05;
            }
            let v = g.velocity(t);
            if t > 0.02 {
                worst = worst.max((v - last_v).abs());
            }
            last_v = v;
        }
        // A velocidade de cruzeiro fica perto de 2000 pontos/s (100 a cada 50 ms); entre dois
        // quadros, ela muda pouco (antes, a cada dente saltava ~1300).
        assert!(worst < 150.0, "salto de velocidade entre quadros: {worst}");
    }
}
