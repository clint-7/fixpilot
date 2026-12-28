// GPU benchmark: a heavy WebGL fragment shader rendered in the app window.
// It is non-destructive: it only draws to an off-screen canvas and never touches system settings.

export interface GpuBenchmarkOutcome {
  frames: number;
  seconds: number;
  fps: number;
  gops: number;
  renderer: string;
  vendor: string;
  width: number;
  height: number;
  iterationsPerPixel: number;
  stopped: boolean;
}

const WIDTH = 640;
const HEIGHT = 360;
const ITERATIONS = 300;

const VERTEX = `
attribute vec2 aPos;
void main() {
  gl_Position = vec4(aPos, 0.0, 1.0);
}
`;

// GLSL ES 1.00 is accepted by both WebGL 1 and WebGL 2 contexts.
const FRAGMENT = `
precision highp float;
uniform float uTime;
uniform vec2 uRes;
void main() {
  vec2 uv = (gl_FragCoord.xy - 0.5 * uRes) / uRes.y;
  float zr = uv.x * 1.3;
  float zi = uv.y * 1.3;
  vec3 acc = vec3(0.0);
  for (int i = 0; i < ${ITERATIONS}; i++) {
    float fi = float(i);
    float r = zr * zr - zi * zi + uv.x + 0.11 * sin(uTime * 0.05 + fi * 0.03);
    float im = 2.0 * zr * zi + uv.y + 0.07 * cos(uTime * 0.04 + fi * 0.02);
    zr = r;
    zi = im;
    acc += vec3(0.0007 + 0.0001 * fi, 0.0004, 0.0002 + 0.0001 * abs(zr));
  }
  vec3 col = 0.5 + 0.5 * cos(vec3(acc.x, acc.y, acc.z) * 0.25 + uv.xyx * 2.0);
  gl_FragColor = vec4(col, 1.0);
}
`;

function compile(gl: WebGLRenderingContext, type: number, source: string): WebGLShader {
  const shader = gl.createShader(type);
  if (!shader) throw new Error("WebGL could not create a shader.");
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
    const log = gl.getShaderInfoLog(shader) ?? "unknown error";
    gl.deleteShader(shader);
    throw new Error(`The GPU benchmark shader did not compile: ${log}`);
  }
  return shader;
}

export function runGpuBenchmark(options: { durationMs?: number; signal?: { cancelled: boolean }; onProgress?: (frames: number, elapsedMs: number) => void }): Promise<GpuBenchmarkOutcome> {
  const durationMs = options.durationMs ?? 7000;
  const signal = options.signal ?? { cancelled: false };
  return new Promise((resolve, reject) => {
    const canvas = document.createElement("canvas");
    canvas.width = WIDTH;
    canvas.height = HEIGHT;
    canvas.style.cssText = "position:fixed;left:-10000px;top:0;width:640px;height:360px;pointer-events:none;opacity:0";
    document.body.appendChild(canvas);
    const cleanup = () => {
      try {
        gl?.getExtension("WEBGL_lose_context")?.loseContext();
      } catch {
        /* ignore */
      }
      canvas.remove();
    };
    const gl = (canvas.getContext("webgl2", { antialias: false, depth: false, stencil: false, powerPreference: "high-performance" }) ||
      canvas.getContext("webgl", { antialias: false, depth: false, stencil: false, powerPreference: "high-performance" })) as WebGLRenderingContext | null;
    if (!gl) {
      cleanup();
      reject(new Error("WebGL is not available in this app window, so the GPU benchmark cannot run on this computer."));
      return;
    }
    let program: WebGLProgram | null = null;
    let buffer: WebGLBuffer | null = null;
    try {
      const vs = compile(gl, gl.VERTEX_SHADER, VERTEX);
      const fs = compile(gl, gl.FRAGMENT_SHADER, FRAGMENT);
      program = gl.createProgram();
      if (!program) throw new Error("WebGL could not create a program.");
      gl.attachShader(program, vs);
      gl.attachShader(program, fs);
      gl.linkProgram(program);
      gl.deleteShader(vs);
      gl.deleteShader(fs);
      if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
        throw new Error(`The GPU benchmark program did not link: ${gl.getProgramInfoLog(program) ?? "unknown error"}`);
      }
      gl.useProgram(program);
      buffer = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
      const loc = gl.getAttribLocation(program, "aPos");
      gl.enableVertexAttribArray(loc);
      gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
      gl.viewport(0, 0, WIDTH, HEIGHT);
    } catch (e) {
      if (program) gl.deleteProgram(program);
      if (buffer) gl.deleteBuffer(buffer);
      cleanup();
      reject(e instanceof Error ? e : new Error(String(e)));
      return;
    }

    const uTime = gl.getUniformLocation(program, "uTime");
    const uRes = gl.getUniformLocation(program, "uRes");
    const debugInfo = gl.getExtension("WEBGL_debug_renderer_info");
    const renderer = String(debugInfo ? gl.getParameter(debugInfo.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER));
    const vendor = String(debugInfo ? gl.getParameter(debugInfo.UNMASKED_VENDOR_WEBGL) : gl.getParameter(gl.VENDOR));

    let frames = 0;
    const start = performance.now();
    let finished = false;

    const finish = (stopped: boolean) => {
      if (finished) return;
      finished = true;
      try {
        gl.finish();
      } catch {
        /* ignore */
      }
      if (program) gl.deleteProgram(program);
      if (buffer) gl.deleteBuffer(buffer);
      cleanup();
      const seconds = Math.max(0.001, (performance.now() - start) / 1000);
      const fps = frames / seconds;
      const totalOps = frames * WIDTH * HEIGHT * ITERATIONS;
      resolve({
        frames,
        seconds,
        fps,
        gops: totalOps / 1e9 / seconds,
        renderer,
        vendor,
        width: WIDTH,
        height: HEIGHT,
        iterationsPerPixel: ITERATIONS,
        stopped,
      });
    };

    const frame = () => {
      if (finished) return;
      if (signal.cancelled) {
        finish(true);
        return;
      }
      const elapsed = performance.now() - start;
      gl.uniform1f(uTime, elapsed * 0.001);
      gl.uniform2f(uRes, WIDTH, HEIGHT);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      // Wait for the frame to complete so the measured rate reflects real GPU throughput.
      gl.finish();
      frames++;
      options.onProgress?.(frames, performance.now() - start);
      if (performance.now() - start >= durationMs) {
        finish(false);
        return;
      }
      requestAnimationFrame(frame);
    };
    requestAnimationFrame(frame);
  });
}
