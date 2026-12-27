import { weaponFields } from "./weapons";

type WebGpu = {
  requestAdapter?: () => Promise<unknown>;
};

const vertexSource = `#version 300 es
in vec2 a_position;
uniform float u_mode;
uniform float u_bank;
uniform float u_aspect;
uniform float u_scale;
out vec2 v_uv;

void main() {
  vec2 position = a_position;
  if (u_mode > 1.5) {
    float c = cos(u_bank);
    float s = sin(u_bank);
    position = vec2(
      (position.x * c - position.y * s) * u_scale / u_aspect,
      (position.x * s + position.y * c) * u_scale
    );
  }
  gl_Position = vec4(position, 0.0, 1.0);
  v_uv = a_position * 0.5 + 0.5;
}`;

const fragmentSource = `#version 300 es
precision highp float;

in vec2 v_uv;
uniform float u_mode;
uniform float u_horizon;
uniform float u_time;
uniform float u_altitude;
uniform float u_speed;
out vec4 color;

void main() {
  if (u_mode < 0.5) {
    float horizon = clamp(u_horizon, 0.16, 0.84);
    if (v_uv.y > horizon) {
      float sky = (v_uv.y - horizon) / (1.0 - horizon);
      vec3 zenith = mix(
        vec3(0.08, 0.24, 0.48),
        vec3(0.02, 0.08, 0.2),
        clamp(u_altitude / 12000.0, 0.0, 1.0)
      );
      vec3 horizonColor = vec3(0.52, 0.68, 0.79);
      color = vec4(mix(horizonColor, zenith, sky * sky), 1.0);
    } else {
      float depth = (horizon - v_uv.y) / horizon;
      vec3 ocean = mix(
        vec3(0.025, 0.11, 0.16),
        vec3(0.035, 0.17, 0.23),
        clamp(u_speed / 300.0, 0.0, 1.0)
      );
      vec3 land = vec3(0.17, 0.18, 0.12);
      float shoreline = smoothstep(0.08, 0.82, depth + 0.12 * sin(u_time * 0.12));
      color = vec4(mix(ocean, land, shoreline), 1.0);
    }
    return;
  }

  if (u_mode < 1.5) {
    float horizon = clamp(u_horizon, 0.16, 0.84);
    if (v_uv.y > horizon) {
      discard;
    }
    float depth = (horizon - v_uv.y) / horizon;
    float waves = abs(
      sin(v_uv.x * 180.0 + u_time * 1.4 + depth * 8.0 + u_speed * 0.01)
    );
    float grid = smoothstep(0.94, 1.0, waves) * (1.0 - depth);
    float terrain = smoothstep(0.18, 0.86, depth);
    vec3 base = mix(vec3(0.025, 0.13, 0.18), vec3(0.18, 0.17, 0.11), terrain);
    color = vec4(base + vec3(0.12, 0.16, 0.13) * grid, 1.0);
    return;
  }

  if (u_mode < 2.5) {
    color = vec4(0.93, 0.66, 0.18, 1.0);
    return;
  }

  float horizon = clamp(u_horizon, 0.16, 0.84);
  float distance = abs(v_uv.y - horizon);
  if (distance > 0.012) {
    discard;
  }
  float line = 1.0 - smoothstep(0.0, 0.012, distance);
  color = vec4(vec3(0.72, 0.83, 0.84) * line, 1.0);
}`;

const fullscreen = new Float32Array([
  -1, -1, 1, -1, -1, 1,
  -1, 1, 1, -1, 1, 1,
]);
const jet = new Float32Array([
  0, 0.24, -0.025, 0.05, 0.025, 0.05,
  -0.025, 0.05, -0.17, -0.035, 0.17, -0.035,
  -0.17, -0.035, -0.055, -0.055, -0.055, -0.11,
  0.17, -0.035, 0.055, -0.055, 0.055, -0.11,
  -0.055, -0.055, 0.055, -0.055, 0.055, -0.11,
  -0.055, -0.055, 0.055, -0.11, -0.055, -0.11,
]);

function shader(
  gl: WebGL2RenderingContext,
  type: number,
  source: string,
) {
  const result = gl.createShader(type);
  if (!result) throw new Error("Unable to create WebGL shader");
  gl.shaderSource(result, source);
  gl.compileShader(result);
  if (!gl.getShaderParameter(result, gl.COMPILE_STATUS)) {
    const log = gl.getShaderInfoLog(result) || "unknown shader error";
    gl.deleteShader(result);
    throw new Error(`Unable to compile WebGL shader: ${log}`);
  }
  return result;
}

function program(gl: WebGL2RenderingContext) {
  const result = gl.createProgram();
  if (!result) throw new Error("Unable to create WebGL program");
  const vertex = shader(gl, gl.VERTEX_SHADER, vertexSource);
  const fragment = shader(gl, gl.FRAGMENT_SHADER, fragmentSource);
  gl.attachShader(result, vertex);
  gl.attachShader(result, fragment);
  gl.linkProgram(result);
  gl.deleteShader(vertex);
  gl.deleteShader(fragment);
  if (!gl.getProgramParameter(result, gl.LINK_STATUS)) {
    const log = gl.getProgramInfoLog(result) || "unknown program error";
    gl.deleteProgram(result);
    throw new Error(`Unable to link WebGL program: ${log}`);
  }
  return result;
}

export async function webGpuAvailable() {
  const gpu = (navigator as Navigator & { gpu?: WebGpu }).gpu;
  if (!gpu?.requestAdapter) return false;
  try {
    return !!(await gpu.requestAdapter());
  } catch {
    return false;
  }
}

export class WebGLCompatEngine {
  private readonly canvas: HTMLCanvasElement;
  private readonly gl: WebGL2RenderingContext;
  private readonly program: WebGLProgram;
  private readonly buffer: WebGLBuffer;
  private readonly position: number;
  private readonly uniforms: {
    mode: WebGLUniformLocation;
    bank: WebGLUniformLocation;
    aspect: WebGLUniformLocation;
    scale: WebGLUniformLocation;
    horizon: WebGLUniformLocation;
    time: WebGLUniformLocation;
    altitude: WebGLUniformLocation;
    speed: WebGLUniformLocation;
  };
  private readonly frameData = new Float32Array(5 + weaponFields);
  private readonly pose = new Float32Array(22);
  private east = 0;
  private north = 0;
  private altitude = 0;
  private elapsed = 0;
  private armed = true;
  private heading = 0;
  private pitch = 0;
  private bank = 0;
  private aim?: Float32Array;

  constructor(canvas: HTMLCanvasElement) {
    const gl = canvas.getContext("webgl2", {
      alpha: false,
      antialias: true,
      powerPreference: "high-performance",
    });
    if (!gl) throw new Error("WebGL 2 is unavailable in this browser.");
    this.canvas = canvas;
    this.gl = gl;
    this.program = program(gl);
    const buffer = gl.createBuffer();
    if (!buffer) throw new Error("Unable to create WebGL geometry buffer");
    this.buffer = buffer;
    this.position = gl.getAttribLocation(this.program, "a_position");
    const uniform = (name: string) => {
      const value = gl.getUniformLocation(this.program, name);
      if (!value) throw new Error(`Unable to find WebGL uniform ${name}`);
      return value;
    };
    this.uniforms = {
      mode: uniform("u_mode"),
      bank: uniform("u_bank"),
      aspect: uniform("u_aspect"),
      scale: uniform("u_scale"),
      horizon: uniform("u_horizon"),
      time: uniform("u_time"),
      altitude: uniform("u_altitude"),
      speed: uniform("u_speed"),
    };
    gl.useProgram(this.program);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buffer);
    gl.enableVertexAttribArray(this.position);
    gl.vertexAttribPointer(this.position, 2, gl.FLOAT, false, 0, 0);
    gl.disable(gl.DEPTH_TEST);
    gl.disable(gl.BLEND);
    this.resize(canvas.width, canvas.height);
  }

  free() {
    this.gl.deleteBuffer(this.buffer);
    this.gl.deleteProgram(this.program);
  }

  private draw(vertices: Float32Array, mode: number, scale = 1) {
    const gl = this.gl;
    gl.useProgram(this.program);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buffer);
    gl.bufferData(gl.ARRAY_BUFFER, vertices, gl.DYNAMIC_DRAW);
    gl.uniform1f(this.uniforms.mode, mode);
    gl.uniform1f(this.uniforms.bank, this.bank);
    gl.uniform1f(this.uniforms.aspect, this.canvas.width / this.canvas.height);
    gl.uniform1f(this.uniforms.scale, scale);
    gl.uniform1f(
      this.uniforms.horizon,
      0.56 - Math.max(-1.2, Math.min(1.2, this.pitch)) * 0.2,
    );
    gl.uniform1f(this.uniforms.time, this.elapsed);
    gl.uniform1f(this.uniforms.altitude, this.altitude);
    gl.uniform1f(this.uniforms.speed, this.pose[4]);
    gl.drawArrays(gl.TRIANGLES, 0, vertices.length / 2);
  }

  private render() {
    const gl = this.gl;
    gl.viewport(0, 0, this.canvas.width, this.canvas.height);
    gl.clearColor(0.05, 0.12, 0.18, 1);
    gl.clear(gl.COLOR_BUFFER_BIT);
    this.draw(fullscreen, 0);
    this.draw(fullscreen, 1);
    this.draw(jet, 2, 0.42);
    this.draw(fullscreen, 3);
  }

  advanceCrash(dt: number) {
    this.elapsed += Math.max(0, dt);
    return 0;
  }

  carrierFix() {
    return Float32Array.of(0, 0, 1000, 2.6);
  }

  carrierImpact() {
    return false;
  }

  caughtWire() {
    return 0;
  }

  damage() {
    return 0;
  }

  fire() {
    return false;
  }

  freeRoam(_enemies: boolean) {}

  frame(
    _view: number,
    _surfaces: Float32Array | number[],
    _fraction: number,
    _audio: boolean,
  ) {
    this.elapsed += 1 / 60;
    this.frameData.fill(0, 5);
    this.frameData[0] = 0.5;
    this.frameData[1] = 0.5;
    this.frameData[2] = this.bank;
    this.frameData[3] = 0.5;
    this.frameData[4] = 0.72;
    this.render();
    return this.frameData;
  }

  gpuTime() {
    return 0;
  }

  groundAlert() {
    return 0;
  }

  groundHeight() {
    return 0;
  }

  integrity() {
    return 100;
  }

  mouseAim(x: number, y: number, relative: boolean) {
    const heading = this.heading + (relative ? x * 5 : (x - 0.5) * 2.5);
    const pitch = Math.max(
      -1.35,
      Math.min(1.35, this.pitch - (relative ? y * 5 : (y - 0.5) * 2.5)),
    );
    return Float32Array.of(heading, pitch);
  }

  nearNorthDeck() {
    return false;
  }

  nextSection() {}

  nextStation() {
    return 0;
  }

  release(_chaff: boolean) {
    return false;
  }

  relaunch(): number | undefined {
    return undefined;
  }

  releaseAim() {
    this.aim = undefined;
  }

  reset(_windEast?: number, _windNorth?: number) {}

  resize(_width: number, _height: number) {
    const rect = this.canvas.getBoundingClientRect();
    this.canvas.width = Math.max(1, Math.round(rect.width));
    this.canvas.height = Math.max(1, Math.round(rect.height));
    this.gl.viewport(0, 0, this.canvas.width, this.canvas.height);
  }

  ridgeWind() {
    return 0;
  }

  scramble() {}

  setAim(heading: number, pitch: number) {
    this.aim = Float32Array.of(heading, pitch);
  }

  setArmed(armed: boolean) {
    this.armed = armed;
  }

  setQuality(
    _cloudWidth?: number,
    _reflectionSteps?: number,
    _probeHz?: number,
    _raindrops?: number,
    _epic?: boolean,
  ) {}

  setWeather(
    _cover: number,
    _rain: number,
    _wet: number,
    _windEast: number,
    _windNorth: number,
    _cut: boolean,
  ) {}

  strike(_offset: number, _distance: number) {}

  setRenderScale(_scale?: number) {}

  startAirfield(_approach?: boolean) {
    return 0;
  }

  startCarrier(_north?: boolean, _approach?: boolean) {
    return 0;
  }

  toggleLock() {}

  track(
    _dt: number,
    east: number,
    north: number,
    altitude: number,
    pose: Float32Array | number[],
  ) {
    this.east = east;
    this.north = north;
    this.altitude = altitude;
    this.pose.set(pose);
    this.heading = this.pose[0];
    this.pitch = this.pose[1];
    this.bank = this.pose[2];
    return altitude < -4;
  }

  trafficAlert() {
    return undefined;
  }

  trigger(_down?: boolean) {}

  waterImpact() {
    return false;
  }
}
