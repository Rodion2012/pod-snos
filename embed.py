"""Складывает шейдеры в shaders.h."""
import os
d = os.path.join(os.path.dirname(os.path.abspath(__file__)), "shaders")
read = lambda n: open(os.path.join(d, n), encoding="utf-8").read()
parts = {
    "screen_vs": ["screen.vert"], "scene_fs": ["scene.frag"],
    "temporal_fs": ["camera.glsl", "temporal.frag"], "smooth_fs": ["camera.glsl", "smooth.frag"],
    "compose_fs": ["camera.glsl", "compose.frag"], "taa_fs": ["camera.glsl", "taa.frag"],
    "copy_fs": ["copy.frag"], "particle_vs": ["particle.vert"], "particle_fs": ["particle.frag"],
    "down_fs": ["down.frag"], "blur_fs": ["blur.frag"], "final_fs": ["final.frag"],
    "figure_fs": ["camera.glsl", "figure.frag"],
}
out = []
for name, files in parts.items():
    text = read("common.glsl") + "".join(read(f) for f in files)
    lines = []
    for line in text.splitlines():
        if line.strip().startswith(("/*", "//")) and line.strip().endswith("*/"): continue
        line = line.encode("ascii", "ignore").decode() if "/*" in line else line
        lines.append('"' + line.replace("\\", "\\\\").replace('"', '\\"') + '\\n"')
    out.append(f"static const char {name}[] =\n" + "\n".join(lines) + ";\n")
# то же для Rust: строки с нулём на конце
rs = ["// Создано embed.py из shaders/*: не править руками.\n"]
for name, files in parts.items():
    text = read("common.glsl") + "".join(read(f) for f in files)
    lines = []
    for line in text.splitlines():
        if line.strip().startswith(("/*", "//")) and line.strip().endswith("*/"): continue
        line = line.encode("ascii", "ignore").decode() if "/*" in line else line
        lines.append(line)
    body = "\n".join(lines) + "\n"
    esc = body.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n")
    rs.append(f'pub static {name.upper()}: &str = "{esc}\\0";\n')
open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "rs", "src", "shaders.rs"), "w").write("".join(rs))
