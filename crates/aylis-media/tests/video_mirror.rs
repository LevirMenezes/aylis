//! O `mirror` do `VideoPlayer`: o quadro é desenhado virado na horizontal em volta do controle,
//! como no `CameraView`; desligado (o padrão), como antes.

use aylis_controls::Form;
use aylis_core::*;
use aylis_media::*;

/// Canvas que anota a escala em vigor quando cada imagem é desenhada.
#[derive(Default)]
struct Probe {
    stack: Vec<(f32, f32)>,
    scale: (f32, f32),
    translate: f32,
    drawn: Vec<((f32, f32), f32)>,
}

impl Canvas for Probe {
    fn save(&mut self) {
        self.stack.push((self.scale.0, self.translate));
    }
    fn restore(&mut self) {
        if let Some((s, t)) = self.stack.pop() {
            self.scale.0 = s;
            self.translate = t;
        }
    }
    fn translate(&mut self, x: f32, _: f32) {
        self.translate += x;
    }
    fn scale(&mut self, x: f32, y: f32) {
        self.scale = (self.scale.0 * x, self.scale.1 * y);
    }
    fn rotate(&mut self, _: f32) {}
    fn clip_rect(&mut self, _: RectF) {}
    fn save_layer(&mut self, _: f32) {}
    fn fill_rect(&mut self, _: RectF, _: f32, _: &Brush) {}
    fn stroke_rect(&mut self, _: RectF, _: f32, _: &Stroke) {}
    fn fill_ellipse(&mut self, _: RectF, _: &Brush) {}
    fn stroke_ellipse(&mut self, _: RectF, _: &Stroke) {}
    fn draw_line(&mut self, _: PointF, _: PointF, _: &Stroke) {}
    fn draw_text(&mut self, _: &str, _: RectF, _: &TextStyle) {}
    fn measure_text(&mut self, _: &str, _: &TextStyle) -> SizeF {
        SizeF::new(0.0, 0.0)
    }
    fn draw_image(&mut self, _: &Image, _: RectF, _: RectF, _: f32) {
        self.drawn.push((self.scale, self.translate));
    }
}

fn paint(ui: &mut Ui, form: ComponentId) -> Vec<((f32, f32), f32)> {
    let mut probe = Probe { scale: (1.0, 1.0), ..Default::default() };
    ui.request_repaint();
    ui.paint(form, &mut probe);
    probe.drawn
}

#[test]
fn mirror_flips_the_video_like_the_camera() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    register(&mut ui);
    let form = ui.add_root(Form::new("v", 200.0, 120.0));
    let player = ui.add(VideoPlayer::default(), form);
    ui.control_mut(player).unwrap().set_rect(10.0, 0.0, 200.0, 120.0);
    let sink = VideoPlayer::sink(&ui, player).unwrap();
    sink.push_frame(Frame::rgba(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255], 0.0));
    ui.process_posted();
    assert_eq!(ui.get_prop(player, "mirror").unwrap(), PropValue::Bool(false), "nasce desligado");
    let plain = paint(&mut ui, form);
    assert_eq!(plain.len(), 1);
    assert_eq!(plain[0].0, (1.0, 1.0), "sem espelho");
    ui.set_prop(player, "mirror", true).unwrap();
    let flipped = paint(&mut ui, form);
    assert_eq!(flipped.len(), 1);
    assert_eq!(flipped[0].0, (-1.0, 1.0), "virado na horizontal");
    // Em volta do controle: o eixo é o meio dele (2 x a esquerda + a largura, na coordenada em
    // que o controle pinta).
    let shift = flipped[0].1 - plain[0].1;
    assert!((shift - 220.0).abs() < 1e-3 || (shift - 200.0).abs() < 1e-3, "{flipped:?}");
}
