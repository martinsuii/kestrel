//! Experimental Python-turtle style mouse painter.
//!
//! The model writes a short Python script using a small `turtle` module. The
//! script is executed by python3 to produce a JSON list of normalised cursor
//! operations; Rust then drives the real mouse through the configured input
//! backend (so the "turtle" is literally the mouse pointer). When the pen is
//! down, Rust holds the left mouse button and interpolates the path, which lets
//! Kestrel draw circles, squares and arbitrary shapes in paint programs.

use crate::capture;
use crate::input;
use serde_json::Value;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

const TURTLE_PY: &str = r#"
import sys, math, json
_OPS = []
class Turtle:
    def __init__(self, x=None, y=None):
        try:
            sx = float(sys.argv[4]) if len(sys.argv) > 4 else 500.0
            sy = float(sys.argv[5]) if len(sys.argv) > 5 else 500.0
        except Exception:
            sx, sy = 500.0, 500.0
        self.x = float(sx if x is None else x)
        self.y = float(sy if y is None else y)
        self.heading = 0.0
        self.pen = False
    def _emit(self):
        _OPS.append({"op": "goto", "x": round(self.x, 2), "y": round(self.y, 2), "down": bool(self.pen)})
    def penup(self): self.pen = False
    def pu(self): self.penup()
    def up(self): self.penup()
    def pendown(self): self.pen = True
    def pd(self): self.pendown()
    def down(self): self.pendown()
    def goto(self, x, y=None):
        if y is None and isinstance(x, (tuple, list)) and len(x) >= 2:
            x, y = x[0], x[1]
        self.x, self.y = float(x), float(y)
        self._emit()
    def setpos(self, x, y=None): self.goto(x, y)
    def setposition(self, x, y=None): self.goto(x, y)
    def forward(self, d):
        r = math.radians(self.heading)
        self.x += math.cos(r) * float(d)
        self.y += math.sin(r) * float(d)
        self._emit()
    def fd(self, d): self.forward(d)
    def backward(self, d): self.forward(-float(d))
    def back(self, d): self.backward(d)
    def bk(self, d): self.backward(d)
    def left(self, a): self.heading -= float(a)
    def lt(self, a): self.left(a)
    def right(self, a): self.heading += float(a)
    def rt(self, a): self.right(a)
    def setheading(self, a): self.heading = float(a)
    def seth(self, a): self.setheading(a)
    def circle(self, radius, extent=360, steps=None):
        radius = float(radius); extent = float(extent)
        if radius == 0 or extent == 0: return
        side = 1.0 if radius > 0 else -1.0
        r = abs(radius)
        h = math.radians(self.heading)
        cx = self.x + math.cos(h - side * math.pi / 2.0) * r
        cy = self.y + math.sin(h - side * math.pi / 2.0) * r
        start = math.atan2(self.y - cy, self.x - cx)
        sweep = math.radians(extent) * side
        n = int(steps) if steps else max(8, int(abs(extent) / 360.0 * 44))
        for i in range(1, n + 1):
            ang = start - sweep * (i / n)
            self.x = cx + math.cos(ang) * r
            self.y = cy + math.sin(ang) * r
            self._emit()
        self.heading = math.degrees(start - sweep) + 90.0 * side
    def square(self, size):
        for _ in range(4):
            self.forward(size); self.left(90)
    def rectangle(self, w, h=None):
        if h is None: h = w
        for d, a in ((w, 90), (h, 90), (w, 90), (h, 90)):
            self.forward(d); self.left(a)
    def dot(self, size=10):
        _OPS.append({"op": "click", "x": round(self.x, 2), "y": round(self.y, 2)})
    def click(self, x=None, y=None):
        if x is not None:
            self.goto(x, y)
        _OPS.append({"op": "click", "x": round(self.x, 2), "y": round(self.y, 2)})
    def sleep(self, ms):
        _OPS.append({"op": "sleep", "ms": max(0, min(float(ms), 2000.0))})
    def speed(self, *a): pass
    def pensize(self, *a): pass
    def width(self, *a): pass
    def color(self, *a): pass
    def pencolor(self, *a): pass
    def fillcolor(self, *a): pass
    def begin_fill(self): pass
    def end_fill(self): pass
    def home(self): self.goto(500.0, 500.0)
    def position(self): return (self.x, self.y)
    def pos(self): return (self.x, self.y)
_default = Turtle()
def penup(): _default.penup()
def pu(): _default.pu()
def up(): _default.up()
def pendown(): _default.pendown()
def pd(): _default.pd()
def down(): _default.down()
def goto(x, y=None): _default.goto(x, y)
def setpos(x, y=None): _default.setpos(x, y)
def setposition(x, y=None): _default.setposition(x, y)
def forward(d): _default.forward(d)
def fd(d): _default.fd(d)
def backward(d): _default.backward(d)
def back(d): _default.back(d)
def bk(d): _default.bk(d)
def left(a): _default.left(a)
def lt(a): _default.lt(a)
def right(a): _default.right(a)
def rt(a): _default.rt(a)
def setheading(a): _default.setheading(a)
def seth(a): _default.seth(a)
def circle(r, extent=360, steps=None): _default.circle(r, extent, steps)
def square(s): _default.square(s)
def rectangle(w, h=None): _default.rectangle(w, h)
def dot(s=10): _default.dot(s)
def click(x=None, y=None): _default.click(x, y)
def sleep(ms): _default.sleep(ms)
def speed(*a): pass
def pensize(*a): pass
def width(*a): pass
def color(*a): pass
def pencolor(*a): pass
def fillcolor(*a): pass
def begin_fill(): pass
def end_fill(): pass
def home(): _default.home()
def position(): return _default.position()
def pos(): return _default.pos()
def _flush(path):
    with open(path, "w", encoding="utf-8") as f:
        json.dump(_OPS, f)
"#;

const RUN_PY: &str = r#"
import sys
sys.path.insert(0, sys.argv[1])
import turtle
code = open(sys.argv[2], "r", encoding="utf-8").read()
ns = {"__name__": "__main__", "turtle": turtle}
exec(compile(code, "mouse_code.py", "exec"), ns)
turtle._flush(sys.argv[3])
"#;

pub async fn execute(code: &str, start_norm: (f64, f64)) -> Result<String, String> {
    let code = code.trim();
    if code.is_empty() { return Err("Mouse script is empty.".into()); }
    let Some(python) = crate::util::which("python3").or_else(|| crate::util::which("python")) else {
        return Err("Python 3 is not installed (needed for the experimental mouse-code painter).".into());
    };
    let dir = std::env::temp_dir().join(format!("kestrel-turtle-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create temp dir: {}", e))?;
    let turtle_path = dir.join("turtle.py");
    let run_path = dir.join("run.py");
    let code_path = dir.join("mouse_code.py");
    let out_path = dir.join("ops.json");
    let cleanup = |dir: &std::path::Path| { let _ = std::fs::remove_dir_all(dir); };
    if let Err(e) = std::fs::write(&turtle_path, TURTLE_PY)
        .and_then(|_| std::fs::write(&run_path, RUN_PY))
        .and_then(|_| std::fs::write(&code_path, code))
    {
        cleanup(&dir);
        return Err(format!("Could not prepare mouse script: {}", e));
    }

    let mut child = match Command::new(&python)
        .args([
            run_path.to_string_lossy().as_ref(),
            dir.to_string_lossy().as_ref(),
            code_path.to_string_lossy().as_ref(),
            out_path.to_string_lossy().as_ref(),
            &format!("{:.2}", start_norm.0),
            &format!("{:.2}", start_norm.1),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
    {
        Ok(c) => c,
        Err(e) => { cleanup(&dir); return Err(format!("Could not start Python: {}", e)); }
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(b"").await;
        drop(stdin);
    }
    let output = match tokio::time::timeout(Duration::from_secs(6), child.wait_with_output()).await {
        Ok(Ok(out)) => out,
        Ok(Err(e)) => { cleanup(&dir); return Err(format!("Python failed: {}", e)); }
        Err(_) => { cleanup(&dir); return Err("Mouse script timed out (keep it short).".into()); }
    };
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        let err: String = err.trim().chars().rev().take(600).collect::<Vec<_>>().into_iter().rev().collect();
        cleanup(&dir);
        return Err(format!("Mouse script error: {}", if err.is_empty() { "Python exited with an error".into() } else { err }));
    }
    let raw = std::fs::read_to_string(&out_path).unwrap_or_default();
    cleanup(&dir);
    let ops: Vec<Value> = serde_json::from_str(&raw).map_err(|e| format!("Mouse script produced invalid operations: {}", e))?;
    if ops.is_empty() { return Ok("Mouse script ran (no drawing moves)".into()); }

    let d = capture::primary_display();
    let to_phys = move |nx: f64, ny: f64| -> (f64, f64) {
        (d.x as f64 + nx.clamp(0.0, 1000.0) / 1000.0 * d.width as f64,
         d.y as f64 + ny.clamp(0.0, 1000.0) / 1000.0 * d.height as f64)
    };
    let mut cursor = start_norm;
    let mut is_down = false;
    let mut moves: usize = 0;
    let mut total_sleep: u64 = 0;
    let mut result: Result<(), String> = Ok(());

    for op in ops.iter().take(1200) {
        let kind = op.get("op").and_then(|v| v.as_str()).unwrap_or("");
        match kind {
            "goto" => {
                let x = op.get("x").and_then(|v| v.as_f64()).unwrap_or(cursor.0).clamp(0.0, 1000.0);
                let y = op.get("y").and_then(|v| v.as_f64()).unwrap_or(cursor.1).clamp(0.0, 1000.0);
                let down = op.get("down").and_then(|v| v.as_bool()).unwrap_or(false);
                if down && !is_down {
                    if let Err(e) = input::mouse_button("left", true) { result = Err(e); break; }
                    is_down = true;
                } else if !down && is_down {
                    if let Err(e) = input::mouse_button("left", false) { result = Err(e); break; }
                    is_down = false;
                }
                if down {
                    let dx = x - cursor.0; let dy = y - cursor.1;
                    let dist = (dx * dx + dy * dy).sqrt();
                    let steps = ((dist / 2.2).ceil() as usize).clamp(1, 90);
                    for i in 1..=steps {
                        let t = i as f64 / steps as f64;
                        let nx = cursor.0 + dx * t;
                        let ny = cursor.1 + dy * t;
                        let (px, py) = to_phys(nx, ny);
                        if let Err(e) = input::move_mouse_abs(px, py) { result = Err(e); break; }
                        moves += 1;
                        if moves >= 1100 { break; }
                        if steps > 1 { tokio::time::sleep(Duration::from_millis(2)).await; }
                    }
                    if result.is_err() { break; }
                } else {
                    let (px, py) = to_phys(x, y);
                    if let Err(e) = input::move_mouse_abs(px, py) { result = Err(e); break; }
                    moves += 1;
                }
                cursor = (x, y);
                if moves >= 1100 { break; }
            }
            "click" => {
                if is_down {
                    if let Err(e) = input::mouse_button("left", false) { result = Err(e); break; }
                    is_down = false;
                }
                let x = op.get("x").and_then(|v| v.as_f64()).unwrap_or(cursor.0).clamp(0.0, 1000.0);
                let y = op.get("y").and_then(|v| v.as_f64()).unwrap_or(cursor.1).clamp(0.0, 1000.0);
                let (px, py) = to_phys(x, y);
                if let Err(e) = input::click(px, py, "left", 1) { result = Err(e); break; }
                cursor = (x, y);
                moves += 1;
                tokio::time::sleep(Duration::from_millis(60)).await;
            }
            "sleep" => {
                let ms = op.get("ms").and_then(|v| v.as_f64()).unwrap_or(0.0).clamp(0.0, 2000.0) as u64;
                let take = ms.min(6000u64.saturating_sub(total_sleep));
                if take > 0 {
                    total_sleep += take;
                    tokio::time::sleep(Duration::from_millis(take)).await;
                }
            }
            _ => {}
        }
    }
    if is_down { let _ = input::mouse_button("left", false); }
    match result {
        Ok(()) => Ok(format!("Drew with mouse code ({} moves)", moves)),
        Err(e) => Err(format!("Mouse drawing failed: {}", e)),
    }
}
