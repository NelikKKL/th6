// WebGL2 emulation of the Direct3D 8 subset used by th06.
//
// Coordinate conventions:
//  * D3DCOLOR is 0xAARRGGBB, stored in vertices as BGRA bytes.
//  * XYZRHW vertices are in screen pixels, y grows downwards.
//  * D3DX matrices are row-major and are applied as row-vector * matrix.
//  * Textures are uploaded flipped so that v=0 is the top row (D3D convention).

const FVF_XYZ = 0x002;
const FVF_XYZRHW = 0x004;
const FVF_DIFFUSE = 0x040;
const FVF_SPECULAR = 0x080;
const FVF_TEX1 = 0x100;

const D3DPT_POINTLIST = 1;
const D3DPT_LINELIST = 2;
const D3DPT_LINESTRIP = 3;
const D3DPT_TRIANGLELIST = 4;
const D3DPT_TRIANGLESTRIP = 5;
const D3DPT_TRIANGLEFAN = 6;

const D3DRS_ZENABLE = 7;
const D3DRS_SHADEMODE = 9;
const D3DRS_FOGENABLE = 28;
const D3DRS_FOGCOLOR = 34;
const D3DRS_FOGTABLEMODE = 35;
const D3DRS_FOGSTART = 36;
const D3DRS_FOGEND = 37;
const D3DRS_ZWRITEENABLE = 14;
const D3DRS_ALPHATESTENABLE = 15;
const D3DRS_SRCBLEND = 19;
const D3DRS_DESTBLEND = 20;
const D3DRS_ZFUNC = 23;
const D3DRS_ALPHAREF = 24;
const D3DRS_ALPHABLENDENABLE = 27;
const D3DRS_TEXTUREFACTOR = 60;

const D3DBLEND_ONE = 2;
const D3DBLEND_SRCALPHA = 5;
const D3DBLEND_INVSRCALPHA = 6;

const D3DCMP_NEVER = 1;
const D3DCMP_LESS = 2;
const D3DCMP_EQUAL = 3;
const D3DCMP_LESSEQUAL = 4;
const D3DCMP_GREATER = 5;
const D3DCMP_NOTEQUAL = 6;
const D3DCMP_GREATEREQUAL = 7;
const D3DCMP_ALWAYS = 8;

const D3DTOP_SELECTARG1 = 2;
const D3DTOP_MODULATE = 4;
const D3DTOP_ADD = 7;

const D3DTSS_COLOROP = 1;
const D3DTSS_COLORARG1 = 2;
const D3DTSS_COLORARG2 = 3;
const D3DTSS_ALPHAOP = 4;
const D3DTSS_ALPHAARG1 = 5;
const D3DTSS_ALPHAARG2 = 6;
const D3DTSS_TEXTURETRANSFORMFLAGS = 24;
const D3DTSS_ADDRESSU = 13;
const D3DTSS_ADDRESSV = 14;
const D3DTSS_MAGFILTER = 17;
const D3DTSS_MINFILTER = 18;

const D3DTS_VIEW = 2;
const D3DTS_PROJECTION = 3;
const D3DTS_TEXTURE0 = 16;
const D3DTS_WORLD = 256;

const D3DSHADE_FLAT = 1;
const D3DFOG_LINEAR = 3;

const D3DFMT_R8G8B8 = 20;
const D3DFMT_A8R8G8B8 = 21;
const D3DFMT_X8R8G8B8 = 22;
const D3DFMT_R5G6B5 = 23;
const D3DFMT_X1R5G5B5 = 24;
const D3DFMT_A1R5G5B5 = 25;
const D3DFMT_A4R4G4B4 = 26;

const D3DCLEAR_TARGET = 0x1;
const D3DCLEAR_ZBUFFER = 0x2;

const VERTEX_SHADER = `#version 300 es
layout(location = 0) in vec4 aPos; // w = rhw for XYZRHW vertices
layout(location = 1) in vec2 aUV;
layout(location = 2) in vec4 aDiffuse;

uniform int uIsRHW;
uniform mat4 uMVP;
uniform mat4 uTexMat;
uniform int uUseTexMat;
uniform int uYFlip;
uniform vec4 uViewport;
uniform int uFogUseW;

out vec2 vUV;
out vec4 vDiffuse;
out highp float vFogDist;

void main() {
    vUV = aUV;
    vDiffuse = aDiffuse.bgra;

    vec2 uv = aUV;
    if (uUseTexMat == 1) {
        uv = (uTexMat * vec4(aUV, 1.0, 0.0)).xy;
    }

    vec4 p;
    if (uIsRHW == 1) {
        // XYZRHW coordinates are absolute render-target pixels and are
        // clipped to the current D3D viewport (gameplay uses the playfield
        // viewport; GUI/ending switch to 640x480). D3D8 rasterizes XYZRHW
        // with pixel centers at integer coordinates; OpenGL uses
        // half-integer pixel centers, so shift by +0.5 pixels to keep 1:1
        // sprites texel-aligned/crisp.
        vec2 ndc = vec2(
            ((aPos.x + 0.5 - uViewport.x) / uViewport.z) * 2.0 - 1.0,
            1.0 - ((aPos.y + 0.5 - uViewport.y) / uViewport.w) * 2.0
        );
        p = vec4(ndc, aPos.z * 2.0 - 1.0, 1.0);
        vFogDist = uFogUseW == 1 ? 1.0 / max(aPos.w, 1e-6) : aPos.z;
    } else {
        p = uMVP * vec4(aPos.xyz, 1.0);
        vFogDist = uFogUseW == 1 ? p.w : p.z / p.w;
        p.z = p.z * 2.0 - p.w;
    }
    if (uYFlip == 1) {
        p.y = -p.y;
    }
    vUV = uv;
    gl_Position = p;
}`;

const FRAGMENT_SHADER = `#version 300 es
precision mediump float;

in vec2 vUV;
in vec4 vDiffuse;
in highp float vFogDist;

uniform int uFog;
uniform vec3 uFogColor;
uniform highp vec2 uFogRange; // FOGSTART, FOGEND

uniform sampler2D uTex;
uniform int uHasTexture;
uniform int uColorOp;
uniform int uAlphaOp;
uniform int uColorArg1;
uniform int uColorArg2;
uniform int uAlphaArg1;
uniform int uAlphaArg2;
uniform vec4 uTFactor;
uniform int uAlphaTest;
uniform float uAlphaRef;
uniform int uFlipV;

out vec4 fragColor;

vec4 getArg(int arg, vec4 tex, vec4 diffuse, vec4 tf) {
    int sel = arg & 0xf;
    vec4 v;
    if (sel == 0 || sel == 1) { // DIFFUSE; CURRENT is DIFFUSE on stage 0
        v = diffuse;
    } else if (sel == 2) {
        v = tex;
    } else if (sel == 3) {
        v = tf;
    } else if (sel == 4) {
        v = diffuse;
    } else {
        v = tex;
    }
    if ((arg & 0x10) != 0) v = vec4(1.0) - v;
    if ((arg & 0x20) != 0) v = vec4(v.a);
    return v;
}

void main() {
    vec2 uv = vUV;
    if (uFlipV == 1) uv.y = 1.0 - uv.y;
    vec4 tex = uHasTexture == 1 ? texture(uTex, uv) : vec4(1.0);

    vec4 c1 = getArg(uColorArg1, tex, vDiffuse, uTFactor);
    vec4 c2 = getArg(uColorArg2, tex, vDiffuse, uTFactor);
    vec3 rgb;
    if (uColorOp == 2) {
        rgb = c1.rgb;
    } else if (uColorOp == 3) {
        rgb = c2.rgb;
    } else if (uColorOp == 7) {
        rgb = clamp(c1.rgb + c2.rgb, 0.0, 1.0);
    } else {
        rgb = c1.rgb * c2.rgb;
    }

    vec4 a1 = getArg(uAlphaArg1, tex, vDiffuse, uTFactor);
    vec4 a2 = getArg(uAlphaArg2, tex, vDiffuse, uTFactor);
    float a;
    if (uAlphaOp == 1) {
        a = 1.0;
    } else if (uAlphaOp == 2) {
        a = a1.a;
    } else if (uAlphaOp == 3) {
        a = a2.a;
    } else if (uAlphaOp == 7) {
        a = clamp(a1.a + a2.a, 0.0, 1.0);
    } else {
        a = a1.a * a2.a;
    }
    if (uAlphaTest == 1 && a < uAlphaRef) discard;
    // D3D8 linear table fog: blends RGB only, before the frame buffer blend.
    if (uFog == 1) {
        highp float f = uFogRange.y > uFogRange.x
            ? clamp((uFogRange.y - vFogDist) / (uFogRange.y - uFogRange.x), 0.0, 1.0)
            : step(vFogDist, uFogRange.y);
        rgb = mix(uFogColor, rgb, f);
    }
    fragColor = vec4(rgb, a);
}`;

const BLIT_VERTEX_SHADER = `#version 300 es
layout(location = 0) in vec2 aPos;
layout(location = 1) in vec2 aUV;
uniform int uYFlip;
uniform vec4 uViewport;
out vec2 vUV;
void main() {
    vec2 ndc = vec2(
        ((aPos.x - uViewport.x) / uViewport.z) * 2.0 - 1.0,
        1.0 - ((aPos.y - uViewport.y) / uViewport.w) * 2.0
    );
    if (uYFlip == 1) ndc.y = -ndc.y;
    vUV = aUV;
    gl_Position = vec4(ndc, 0.0, 1.0);
}`;

const BLIT_FRAGMENT_SHADER = `#version 300 es
precision mediump float;
in vec2 vUV;
uniform sampler2D uTex;
uniform int uFlipV;
out vec4 fragColor;
void main() {
    vec2 uv = vUV;
    if (uFlipV == 1) uv.y = 1.0 - uv.y;
    fragColor = texture(uTex, uv);
}`;

function matIdentity() {
  return new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
}

/** Row-major matrix multiply: result = a * b (D3DX convention). */
function matMul(a, b) {
  const out = new Float32Array(16);
  for (let r = 0; r < 4; r++) {
    for (let c = 0; c < 4; c++) {
      let s = 0;
      for (let k = 0; k < 4; k++) s += a[r * 4 + k] * b[k * 4 + c];
      out[r * 4 + c] = s;
    }
  }
  return out;
}

function colorToRGBA(c) {
  const a = ((c >>> 24) & 0xff) / 255;
  const r = ((c >>> 16) & 0xff) / 255;
  const g = ((c >>> 8) & 0xff) / 255;
  const b = (c & 0xff) / 255;
  return [r, g, b, a];
}

const floatScratch = new DataView(new ArrayBuffer(4));
/** D3D passes FOGSTART / FOGEND as the raw bits of a float. */
function floatFromBits(u) {
  floatScratch.setUint32(0, u >>> 0);
  return floatScratch.getFloat32(0);
}

const is16Bit = (f) => f >= D3DFMT_R5G6B5 && f <= D3DFMT_A4R4G4B4;

/** The format D3DX would really create for a requested one. */
function textureFormat(f) {
  if (is16Bit(f) || f === D3DFMT_X8R8G8B8) return f;
  return f === D3DFMT_R8G8B8 ? D3DFMT_X8R8G8B8 : D3DFMT_A8R8G8B8;
}

/** Round an 8-bit channel to `max` + 1 levels. */
const quant = (v, max) => ((v * max + 127) / 255) | 0;

/** RGBA8 bytes -> packed 16-bit texels in the matching WebGL2 layout. */
function pack16(rgba, format) {
  const out = new Uint16Array(rgba.length >> 2);
  for (let i = 0, j = 0; j < out.length; i += 4, j++) {
    const r = rgba[i];
    const g = rgba[i + 1];
    const b = rgba[i + 2];
    const a = rgba[i + 3];
    if (format === D3DFMT_A4R4G4B4) {
      out[j] = (quant(r, 15) << 12) | (quant(g, 15) << 8) | (quant(b, 15) << 4) | quant(a, 15);
    } else if (format === D3DFMT_R5G6B5) {
      out[j] = (quant(r, 31) << 11) | (quant(g, 63) << 5) | quant(b, 31);
    } else {
      const a1 = format === D3DFMT_X1R5G5B5 ? 1 : quant(a, 1);
      out[j] = (quant(r, 31) << 11) | (quant(g, 31) << 6) | (quant(b, 31) << 1) | a1;
    }
  }
  return out;
}

function colorToCss(c) {
  const a = (c >>> 24) & 0xff;
  return `rgba(${(c >>> 16) & 0xff},${(c >>> 8) & 0xff},${c & 0xff},${a / 255})`;
}

function sniffMime(bytes) {
  if (bytes.length > 3 && bytes[0] === 0x89 && bytes[1] === 0x50 && bytes[2] === 0x4e && bytes[3] === 0x47) return "image/png";
  if (bytes.length > 2 && bytes[0] === 0xff && bytes[1] === 0xd8) return "image/jpeg";
  if (bytes.length > 2 && bytes[0] === 0x42 && bytes[1] === 0x4d) return "image/bmp";
  if (bytes.length > 3 && bytes[0] === 0x47 && bytes[1] === 0x49 && bytes[2] === 0x46) return "image/gif";
  return "image/png";
}

/** Synchronously read image dimensions from PNG / JPEG / BMP headers. */
function imageSize(bytes) {
  try {
    if (bytes[0] === 0x89 && bytes[1] === 0x50) {
      // PNG: 8-byte signature, 4-byte chunk length, "IHDR", width, height.
      const dv = new DataView(bytes.buffer, bytes.byteOffset + 16, 8);
      return { w: dv.getUint32(0), h: dv.getUint32(4) };
    }
    if (bytes[0] === 0xff && bytes[1] === 0xd8) {
      let i = 2;
      while (i + 9 < bytes.length) {
        if (bytes[i] !== 0xff) {
          i++;
          continue;
        }
        const marker = bytes[i + 1];
        const len = (bytes[i + 2] << 8) | bytes[i + 3];
        if (marker >= 0xc0 && marker <= 0xcf && marker !== 0xc4 && marker !== 0xc8 && marker !== 0xcc) {
          return {
            h: (bytes[i + 5] << 8) | bytes[i + 6],
            w: (bytes[i + 7] << 8) | bytes[i + 8],
          };
        }
        i += 2 + len;
      }
    }
    if (bytes[0] === 0x42 && bytes[1] === 0x4d) {
      const dv = new DataView(bytes.buffer, bytes.byteOffset);
      return { w: dv.getInt32(18, true), h: Math.abs(dv.getInt32(22, true)) };
    }
  } catch {
    /* fall through */
  }
  return { w: 0, h: 0 };
}

export class Gfx {
  constructor(canvas) {
    this.canvas = canvas;
    this.gl = canvas.getContext("webgl2", {
      alpha: false,
      antialias: false,
      depth: true,
      stencil: false,
      // The original game relies on the D3D back buffer keeping its contents
      // between frames (the HUD is drawn only when it changes). Keep the
      // WebGL drawing buffer between frames to reproduce that behaviour.
      preserveDrawingBuffer: true,
      premultipliedAlpha: false,
    });
    if (!this.gl) throw new Error("WebGL2 is not available in this browser.");

    this.memory = null;
    this.nextId = 1;
    this.textures = new Map();
    this.surfaces = new Map();
    this.vertexBuffers = new Map();

    this.renderState = new Map();
    this.textureStageState = new Map();
    this.transforms = new Map();
    this.currentTexture = 0;
    this.fvf = 0;
    this.streamVB = 0;
    this.streamStride = 0;
    this.viewport = { x: 0, y: 0, w: 640, h: 480, minZ: 0, maxZ: 1 };
    this.currentTarget = null; // null = back buffer, otherwise surface record

    this.renderState.set(D3DRS_ZENABLE, 0);
    this.renderState.set(D3DRS_ZWRITEENABLE, 1);
    this.renderState.set(D3DRS_ALPHABLENDENABLE, 1);
    this.renderState.set(D3DRS_SRCBLEND, D3DBLEND_SRCALPHA);
    this.renderState.set(D3DRS_DESTBLEND, D3DBLEND_INVSRCALPHA);
    this.renderState.set(D3DRS_ZFUNC, D3DCMP_LESSEQUAL);
    this.renderState.set(D3DRS_ALPHATESTENABLE, 0);
    this.renderState.set(D3DRS_ALPHAREF, 0);
    this.renderState.set(D3DRS_TEXTUREFACTOR, 0xffffffff);

    this.textureStageState.set(D3DTSS_COLOROP, D3DTOP_MODULATE);
    this.textureStageState.set(D3DTSS_COLORARG1, 2); // D3DTA_TEXTURE
    this.textureStageState.set(D3DTSS_COLORARG2, 1); // D3DTA_CURRENT
    this.textureStageState.set(D3DTSS_ALPHAOP, D3DTOP_MODULATE);
    this.textureStageState.set(D3DTSS_ALPHAARG1, 2);
    this.textureStageState.set(D3DTSS_ALPHAARG2, 1);
    this.textureStageState.set(D3DTSS_TEXTURETRANSFORMFLAGS, 0);
    this.textureStageState.set(D3DTSS_ADDRESSU, 1);
    this.textureStageState.set(D3DTSS_ADDRESSV, 1);

    this.identity = matIdentity();
    this.transforms.set(D3DTS_WORLD, matIdentity());
    this.transforms.set(D3DTS_VIEW, matIdentity());
    this.transforms.set(D3DTS_PROJECTION, matIdentity());
    this.transforms.set(D3DTS_TEXTURE0, matIdentity());

    this._initPrograms();
    this._initBuffers();
    this._initState();
  }

  setMemory(memory) {
    this.memory = memory;
  }

  _u8(ptr, len) {
    if (!this.memory) return new Uint8Array(0);
    return new Uint8Array(this.memory.buffer, ptr >>> 0, len >>> 0);
  }

  _i32(ptr, value) {
    new DataView(this.memory.buffer).setInt32(ptr >>> 0, value | 0, true);
  }

  _u32(ptr, value) {
    new DataView(this.memory.buffer).setUint32(ptr >>> 0, value >>> 0, true);
  }

  _f32(ptr, value) {
    new DataView(this.memory.buffer).setFloat32(ptr >>> 0, value, true);
  }

  _compile(type, source) {
    const gl = this.gl;
    const sh = gl.createShader(type);
    gl.shaderSource(sh, source);
    gl.compileShader(sh);
    if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
      const log = gl.getShaderInfoLog(sh);
      gl.deleteShader(sh);
      throw new Error("Shader compile error: " + log);
    }
    return sh;
  }

  _program(vs, fs) {
    const gl = this.gl;
    const p = gl.createProgram();
    gl.attachShader(p, this._compile(gl.VERTEX_SHADER, vs));
    gl.attachShader(p, this._compile(gl.FRAGMENT_SHADER, fs));
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) {
      throw new Error("Program link error: " + gl.getProgramInfoLog(p));
    }
    return p;
  }

  _initPrograms() {
    const gl = this.gl;
    this.prog = this._program(VERTEX_SHADER, FRAGMENT_SHADER);
    const u = (name) => gl.getUniformLocation(this.prog, name);
    this.u = {
      isRHW: u("uIsRHW"),
      mvp: u("uMVP"),
      texMat: u("uTexMat"),
      useTexMat: u("uUseTexMat"),
      yFlip: u("uYFlip"),
      viewport: u("uViewport"),
      tex: u("uTex"),
      hasTexture: u("uHasTexture"),
      colorOp: u("uColorOp"),
      alphaOp: u("uAlphaOp"),
      colorArg1: u("uColorArg1"),
      colorArg2: u("uColorArg2"),
      alphaArg1: u("uAlphaArg1"),
      alphaArg2: u("uAlphaArg2"),
      tFactor: u("uTFactor"),
      alphaTest: u("uAlphaTest"),
      alphaRef: u("uAlphaRef"),
      flipV: u("uFlipV"),
      fog: u("uFog"),
      fogColor: u("uFogColor"),
      fogRange: u("uFogRange"),
      fogUseW: u("uFogUseW"),
    };

    this.blitProg = this._program(BLIT_VERTEX_SHADER, BLIT_FRAGMENT_SHADER);
    this.bu = {
      yFlip: gl.getUniformLocation(this.blitProg, "uYFlip"),
      viewport: gl.getUniformLocation(this.blitProg, "uViewport"),
      tex: gl.getUniformLocation(this.blitProg, "uTex"),
      flipV: gl.getUniformLocation(this.blitProg, "uFlipV"),
    };
  }

  _initBuffers() {
    const gl = this.gl;
    this.vao = gl.createVertexArray();
    this.blitVao = gl.createVertexArray();
    this.blitBuffer = gl.createBuffer();
    gl.bindVertexArray(this.blitVao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.blitBuffer);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 16, 0);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribPointer(1, 2, gl.FLOAT, false, 16, 8);
    gl.bindVertexArray(null);

    this.streamBuffer = gl.createBuffer();
    this.upBuffer = gl.createBuffer();
  }

  _initState() {
    const gl = this.gl;
    gl.disable(gl.CULL_FACE);
    gl.disable(gl.SCISSOR_TEST);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    gl.depthMask(true);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1); // odd-width 16-bit rows
    gl.viewport(0, 0, this.canvas.width, this.canvas.height);
    gl.depthRange(0, 1);
  }

  // -- resources -----------------------------------------------------------

  _glFormat(format) {
    const gl = this.gl;
    switch (format) {
      case D3DFMT_A4R4G4B4:
        return [gl.RGBA4, gl.RGBA, gl.UNSIGNED_SHORT_4_4_4_4];
      case D3DFMT_A1R5G5B5:
      case D3DFMT_X1R5G5B5:
        return [gl.RGB5_A1, gl.RGBA, gl.UNSIGNED_SHORT_5_5_5_1];
      case D3DFMT_R5G6B5:
        return [gl.RGB565, gl.RGB, gl.UNSIGNED_SHORT_5_6_5];
      default:
        return [gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE];
    }
  }

  /** (Re)specify the whole texture from RGBA8 bytes, or clear it when null. */
  _texImage(rec, rgba) {
    const gl = this.gl;
    const [internal, format, type] = this._glFormat(rec.format);
    let data = rgba;
    if (rgba && is16Bit(rec.format)) {
      data = pack16(rgba, rec.format);
    } else if (rgba && rec.format === D3DFMT_X8R8G8B8) {
      data = rgba.slice();
      for (let i = 3; i < data.length; i += 4) data[i] = 255;
    }
    gl.bindTexture(gl.TEXTURE_2D, rec.tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, internal, rec.width, rec.height, 0, format, type, data);
  }

  _newTexture(w, h, format = D3DFMT_A8R8G8B8) {
    const gl = this.gl;
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.REPEAT);
    const rec = { tex, format, width: Math.max(1, w), height: Math.max(1, h), flipSample: false, ready: true };
    this._texImage(rec, null);
    gl.bindTexture(gl.TEXTURE_2D, null);
    return rec;
  }

  createTexture(w, h, _levels, format) {
    const id = this.nextId++;
    this.textures.set(id, this._newTexture(w, h, textureFormat(format)));
    return id;
  }

  createTextureFromImage(ptr, size, format, colorKey) {
    const id = this.createTexture(1, 1, 1, format);
    const rec = this.textures.get(id);
    const bytes = this._u8(ptr, size).slice();
    this._decodeInto(rec, bytes, colorKey);
    return id;
  }

  _decodeInto(rec, bytes, colorKey) {
    const blob = new Blob([bytes], { type: sniffMime(bytes) });
    const size = imageSize(bytes);
    if (size.w > 0 && size.h > 0) {
      rec.width = size.w;
      rec.height = size.h;
    }
    createImageBitmap(blob).then((bitmap) => {
      if (rec.released) {
        if (bitmap.close) bitmap.close();
        return;
      }
      this._uploadBitmap(rec, bitmap, colorKey);
      rec.ready = true;
      this._flushPending(rec);
      if (rec.pendingAlpha) {
        const pa = rec.pendingAlpha;
        rec.pendingAlpha = null;
        this._applyAlpha(rec, pa.bitmap, pa.colorKey);
      }
    }).catch(() => {
      if (rec.released) return;
      rec.ready = true;
      this._flushPending(rec);
    });
  }

  _uploadBitmap(rec, bitmap, colorKey) {
    const gl = this.gl;
    if (rec.released) {
      if (bitmap.close) bitmap.close();
      return;
    }
    const w = bitmap.width;
    const h = bitmap.height;
    const canvas = document.createElement("canvas");
    canvas.width = w;
    canvas.height = h;
    const ctx = canvas.getContext("2d", { willReadFrequently: true });
    ctx.drawImage(bitmap, 0, 0);
    const img = ctx.getImageData(0, 0, w, h);
    // D3DX8 treats ColorKey == 0 as "no color key" (disabled). Most .anm
    // files (loading, front, stage backgrounds, player, ...) store 0, so
    // keying black there wrongly punches holes in opaque textures (e.g.
    // loading.png showed gameplay through its black areas). Otherwise the full
    // ARGB value is replaced with transparent black.
    if (colorKey >>> 0 !== 0) {
      const d = img.data;
      const ka = (colorKey >>> 24) & 0xff;
      const kr = (colorKey >>> 16) & 0xff;
      const kg = (colorKey >>> 8) & 0xff;
      const kb = colorKey & 0xff;
      for (let i = 0; i < d.length; i += 4) {
        if (d[i] === kr && d[i + 1] === kg && d[i + 2] === kb && d[i + 3] === ka) {
          d[i] = d[i + 1] = d[i + 2] = d[i + 3] = 0;
        }
      }
    }
    rec.pixels = img; // kept for LoadTextureAlphaChannel
    rec.width = w;
    rec.height = h;
    this._texImage(rec, img.data);
    if (bitmap.close) bitmap.close();
  }

  textureSetAlphaFromImage(id, ptr, size, colorKey) {
    const rec = this.textures.get(id) || this.surfaces.get(id);
    if (!rec) return -1;
    const bytes = this._u8(ptr, size).slice();
    const blob = new Blob([bytes], { type: sniffMime(bytes) });
    createImageBitmap(blob).then((bitmap) => {
      if (rec.released) {
        if (bitmap.close) bitmap.close();
        return;
      }
      if (!rec.pixels) {
        // The base image is still decoding; apply the alpha once it is uploaded.
        rec.pendingAlpha = { bitmap, colorKey };
        return;
      }
      this._applyAlpha(rec, bitmap, colorKey);
    }).catch(() => {});
    return 0;
  }

  _applyAlpha(rec, bitmap, colorKey) {
    if (rec.released) {
      if (bitmap.close) bitmap.close();
      return;
    }
    const img = rec.pixels;
    if (!img) {
      if (bitmap.close) bitmap.close();
      return;
    }
    const w = img.width;
    const h = img.height;
    const dst = img.data;

    const srcCanvas = document.createElement("canvas");
    srcCanvas.width = bitmap.width;
    srcCanvas.height = bitmap.height;
    const sctx = srcCanvas.getContext("2d", { willReadFrequently: true });
    sctx.drawImage(bitmap, 0, 0);
    const src = sctx.getImageData(0, 0, bitmap.width, bitmap.height).data;

    for (let y = 0; y < Math.min(h, bitmap.height); y++) {
      for (let x = 0; x < Math.min(w, bitmap.width); x++) {
        const si = (y * bitmap.width + x) * 4;
        // The original copies the source's blue channel into alpha. The source
        // texture has the destination's format, so A1R5G5B5 takes the top bit
        // of the 5-bit blue (`b >> 4`); 4-bit rounding happens in pack16.
        let a = src[si + 2];
        if (rec.format === D3DFMT_A1R5G5B5) a = quant(a, 31) >> 4 ? 255 : 0;
        dst[(y * w + x) * 4 + 3] = a;
      }
    }
    this._texImage(rec, dst);
    if (bitmap.close) bitmap.close();
  }

  createSurface(w, h, _format, isRT) {
    const id = this.nextId++;
    const rec = this._newTexture(w, h);
    rec.isRT = !!isRT;
    rec.pending = [];
    this.surfaces.set(id, rec);
    const gl = this.gl;
    const fbo = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, rec.tex, 0);
    const depth = gl.createRenderbuffer();
    gl.bindRenderbuffer(gl.RENDERBUFFER, depth);
    gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT16, rec.width, rec.height);
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, depth);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    rec.fbo = fbo;
    rec.depth = depth;
    return id;
  }

  surfaceLoadImage(id, ptr, size, wPtr, hPtr) {
    const rec = this.surfaces.get(id);
    const bytes = this._u8(ptr, size).slice();
    const sizeInfo = imageSize(bytes);
    if (!rec) return -1;
    rec.ready = false;
    const blob = new Blob([bytes], { type: sniffMime(bytes) });
    createImageBitmap(blob).then((bitmap) => {
      if (rec.released) {
        // The surface was released while the image was decoding, but blits
        // from it may still be queued (the game loads an image, copies it to
        // render targets and releases the staging surface immediately).
        const ops = rec.pending || [];
        rec.pending = [];
        if (ops.length > 0) {
          const tmp = this._newTexture(bitmap.width, bitmap.height);
          this._uploadBitmap(tmp, bitmap, 0);
          for (const op of ops) {
            this._blitRec(op.dst, op.dx, op.dy, tmp, op.sx, op.sy, op.w, op.h);
          }
          this.gl.deleteTexture(tmp.tex);
        }
        if (bitmap.close) bitmap.close();
        return;
      }
      // Recreate the texture with the image's real size.
      const gl = this.gl;
      rec.width = bitmap.width;
      rec.height = bitmap.height;
      gl.bindTexture(gl.TEXTURE_2D, rec.tex);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, bitmap);
      gl.bindFramebuffer(gl.FRAMEBUFFER, rec.fbo);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, rec.tex, 0);
      gl.bindRenderbuffer(gl.RENDERBUFFER, rec.depth);
      gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT16, rec.width, rec.height);
      gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, rec.depth);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      rec.ready = true;
      if (bitmap.close) bitmap.close();
      this._flushPending(rec);
    }).catch(() => {
      if (rec.released) return;
      rec.ready = true;
      this._flushPending(rec);
    });
    if (wPtr) this._i32(wPtr, sizeInfo.w);
    if (hPtr) this._i32(hPtr, sizeInfo.h);
    return 0;
  }

  _flushPending(rec) {
    if (rec.released) return;
    const ops = rec.pending || [];
    rec.pending = [];
    for (const op of ops) this._blitRec(op.dst, op.dx, op.dy, rec, op.sx, op.sy, op.w, op.h);
  }

  createVertexBuffer(size, _fvf) {
    const id = this.nextId++;
    this.vertexBuffers.set(id, { data: new Uint8Array(size), gl: this.gl.createBuffer() });
    return id;
  }

  vertexBufferUpload(id, ptr, size) {
    const vb = this.vertexBuffers.get(id);
    if (!vb) return;
    const bytes = this._u8(ptr, size);
    vb.data = bytes.slice();
    const gl = this.gl;
    gl.bindBuffer(gl.ARRAY_BUFFER, vb.gl);
    gl.bufferData(gl.ARRAY_BUFFER, vb.data, gl.DYNAMIC_DRAW);
  }

  resourceRelease(id) {
    const gl = this.gl;
    const tex = this.textures.get(id);
    if (tex) {
      tex.released = true;
      gl.deleteTexture(tex.tex);
      if (tex.copyFbo) gl.deleteFramebuffer(tex.copyFbo);
      this.textures.delete(id);
      return;
    }
    const s = this.surfaces.get(id);
    if (s) {
      s.released = true;
      gl.deleteTexture(s.tex);
      if (s.fbo) gl.deleteFramebuffer(s.fbo);
      if (s.depth) gl.deleteRenderbuffer(s.depth);
      this.surfaces.delete(id);
      return;
    }
    const vb = this.vertexBuffers.get(id);
    if (vb) {
      gl.deleteBuffer(vb.gl);
      this.vertexBuffers.delete(id);
    }
  }

  texGetDesc(id, wPtr, hPtr, fPtr) {
    const rec = this.textures.get(id) || this.surfaces.get(id);
    const w = rec ? rec.width : 0;
    const h = rec ? rec.height : 0;
    if (wPtr) this._i32(wPtr, w);
    if (hPtr) this._i32(hPtr, h);
    if (fPtr) this._u32(fPtr, rec ? rec.format : D3DFMT_A8R8G8B8);
  }

  // -- state ---------------------------------------------------------------

  setRenderState(state, value) {
    this.renderState.set(state, value);
  }

  setTextureStageState(stage, kind, value) {
    if (stage === 0) this.textureStageState.set(kind, value);
  }

  setTexture(stage, tex) {
    if (stage === 0) this.currentTexture = tex;
  }

  setTransform(state, ptr) {
    if (!this.memory) return;
    const m = new Float32Array(this.memory.buffer, ptr >>> 0, 16);
    this.transforms.set(state, new Float32Array(m));
  }

  setViewport(x, y, w, h, minZ, maxZ) {
    const zn = Number.isFinite(minZ) ? minZ : 0;
    const zf = Number.isFinite(maxZ) ? maxZ : 1;
    this.viewport = { x, y, w: Math.max(1, w), h: Math.max(1, h), minZ: zn, maxZ: zf };
    const gl = this.gl;
    // WebGL's viewport is bottom-left based.
    gl.viewport(x, this.canvas.height - y - h, w, h);
    // D3D8 maps NDC z [0, 1] into [viewport.MinZ, viewport.MaxZ]. The game
    // relies on this to keep the stage background (0.5..1.0) behind gameplay
    // sprites and bullets (0.0..0.5), so apply the same depth range in WebGL.
    gl.depthRange(zn, zf);
  }

  getViewport(ptr) {
    this._u32(ptr, this.viewport.x);
    this._u32(ptr + 4, this.viewport.y);
    this._u32(ptr + 8, this.viewport.w);
    this._u32(ptr + 12, this.viewport.h);
    this._f32(ptr + 16, this.viewport.minZ);
    this._f32(ptr + 20, this.viewport.maxZ);
  }

  setFvf(fvf) {
    this.fvf = fvf >>> 0;
  }

  setStreamSource(vb, stride) {
    this.streamVB = vb >>> 0;
    this.streamStride = stride >>> 0;
  }

  // -- drawing -------------------------------------------------------------

  _applyState(hasDiffuse) {
    const gl = this.gl;
    const rs = this.renderState;

    if (rs.get(D3DRS_ALPHABLENDENABLE)) {
      gl.enable(gl.BLEND);
      const src = rs.get(D3DRS_SRCBLEND);
      const dst = rs.get(D3DRS_DESTBLEND);
      const srcFactor = src === D3DBLEND_ONE ? gl.ONE : gl.SRC_ALPHA;
      const dstFactor = dst === D3DBLEND_ONE ? gl.ONE : gl.ONE_MINUS_SRC_ALPHA;
      gl.blendFunc(srcFactor, dstFactor);
    } else {
      gl.disable(gl.BLEND);
    }

    if (rs.get(D3DRS_ZENABLE)) {
      gl.enable(gl.DEPTH_TEST);
      const f = rs.get(D3DRS_ZFUNC);
      const funcs = {
        [D3DCMP_NEVER]: gl.NEVER,
        [D3DCMP_LESS]: gl.LESS,
        [D3DCMP_EQUAL]: gl.EQUAL,
        [D3DCMP_LESSEQUAL]: gl.LEQUAL,
        [D3DCMP_GREATER]: gl.GREATER,
        [D3DCMP_NOTEQUAL]: gl.NOTEQUAL,
        [D3DCMP_GREATEREQUAL]: gl.GEQUAL,
        [D3DCMP_ALWAYS]: gl.ALWAYS,
      };
      gl.depthFunc(funcs[f] || gl.LEQUAL);
      gl.depthMask(!!rs.get(D3DRS_ZWRITEENABLE));
    } else {
      gl.disable(gl.DEPTH_TEST);
      gl.depthMask(false);
    }

    gl.useProgram(this.prog);
    const u = this.u;
    const colorOp = this.textureStageState.get(D3DTSS_COLOROP) || D3DTOP_MODULATE;
    const alphaOp = this.textureStageState.get(D3DTSS_ALPHAOP) || D3DTOP_MODULATE;
    gl.uniform1i(u.colorOp, colorOp);
    gl.uniform1i(u.alphaOp, alphaOp);
    gl.uniform1i(u.colorArg1, this.textureStageState.get(D3DTSS_COLORARG1) ?? 2);
    gl.uniform1i(u.colorArg2, this.textureStageState.get(D3DTSS_COLORARG2) ?? 1);
    gl.uniform1i(u.alphaArg1, this.textureStageState.get(D3DTSS_ALPHAARG1) ?? 2);
    gl.uniform1i(u.alphaArg2, this.textureStageState.get(D3DTSS_ALPHAARG2) ?? 1);
    const tf = colorToRGBA(rs.get(D3DRS_TEXTUREFACTOR) >>> 0);
    gl.uniform4f(u.tFactor, tf[0], tf[1], tf[2], tf[3]);
    gl.uniform1i(u.alphaTest, rs.get(D3DRS_ALPHATESTENABLE) ? 1 : 0);
    gl.uniform1f(u.alphaRef, (rs.get(D3DRS_ALPHAREF) || 0) / 255);

    const vp = this.transforms.get(D3DTS_VIEW) || this.identity;
    const proj = this.transforms.get(D3DTS_PROJECTION) || this.identity;
    const world = this.transforms.get(D3DTS_WORLD) || this.identity;
    const mvp = matMul(matMul(world, vp), proj);
    gl.uniformMatrix4fv(u.mvp, false, mvp);

    // Table fog: eye-space W when the projection is a perspective one (as D3D
    // decides it), otherwise device Z.
    const fogOn = !!rs.get(D3DRS_FOGENABLE) && rs.get(D3DRS_FOGTABLEMODE) === D3DFOG_LINEAR;
    gl.uniform1i(u.fog, fogOn ? 1 : 0);
    const wFog = proj[3] !== 0 || proj[7] !== 0 || proj[11] !== 0 || proj[15] !== 1;
    gl.uniform1i(u.fogUseW, wFog ? 1 : 0);
    if (fogOn) {
      const [r, g, b] = colorToRGBA(rs.get(D3DRS_FOGCOLOR) >>> 0);
      gl.uniform3f(u.fogColor, r, g, b);
      gl.uniform2f(u.fogRange, floatFromBits(rs.get(D3DRS_FOGSTART)), floatFromBits(rs.get(D3DRS_FOGEND)));
    }

    const texMat = this.transforms.get(D3DTS_TEXTURE0) || this.identity;
    gl.uniformMatrix4fv(u.texMat, false, texMat);
    const ttff = this.textureStageState.get(D3DTSS_TEXTURETRANSFORMFLAGS) || 0;
    const isRHW = !!(this.fvf & FVF_XYZRHW);
    // D3D only applies the texture-coordinate transform to untransformed (XYZ)
    // vertices here; 2D sprites (XYZRHW) must use their UVs as-is.
    gl.uniform1i(u.useTexMat, (ttff & 0xff) && !isRHW ? 1 : 0);
    gl.uniform4f(u.viewport, this.viewport.x, this.viewport.y, this.viewport.w, this.viewport.h);
    gl.viewport(this.viewport.x, this.canvas.height - this.viewport.y - this.viewport.h, this.viewport.w, this.viewport.h);
    // D3D8 applies the viewport MinZ/MaxZ depth range only to transformed
    // (XYZ) vertices. Pre-transformed XYZRHW vertices carry the final z-buffer
    // value in [0, 1] directly (the shader maps it with *2-1), so WebGL's
    // depthRange has to be [0, 1] for them; otherwise the stage background's
    // 0.5..1.0 range pushes its 2D billboards (yellow spheres) behind the wall.
    gl.depthRange(isRHW ? 0 : this.viewport.minZ, isRHW ? 1 : this.viewport.maxZ);

    // Texture binding.
    const rec = this.textures.get(this.currentTexture) || this.surfaces.get(this.currentTexture);
    if (rec) {
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, rec.tex);
      gl.uniform1i(u.hasTexture, 1);
      gl.uniform1i(u.flipV, rec.flipSample ? 1 : 0);
      const wrapS = (this.textureStageState.get(D3DTSS_ADDRESSU) || 1) === 3 ? gl.CLAMP_TO_EDGE : gl.REPEAT;
      const wrapT = (this.textureStageState.get(D3DTSS_ADDRESSV) || 1) === 3 ? gl.CLAMP_TO_EDGE : gl.REPEAT;
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, wrapS);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, wrapT);
      const filter = (this.textureStageState.get(D3DTSS_MAGFILTER) || 2) === 1 ? gl.NEAREST : gl.LINEAR;
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, filter);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, filter);
    } else {
      gl.uniform1i(u.hasTexture, 0);
      gl.uniform1i(u.flipV, 0);
    }

    this._bindTarget();
    gl.uniform1i(u.yFlip, this.currentTarget ? 1 : 0);
    gl.uniform1i(u.isRHW, this.fvf & FVF_XYZRHW ? 1 : 0);
  }

  _bindTarget() {
    const gl = this.gl;
    if (this.currentTarget) {
      gl.bindFramebuffer(gl.FRAMEBUFFER, this.currentTarget.fbo);
    } else {
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    }
  }

  _layout(stride) {
    const fvf = this.fvf;
    const hasRHW = !!(fvf & FVF_XYZRHW);
    const hasDiffuse = !!(fvf & FVF_DIFFUSE);
    let off = 12;
    let uvOffset = -1;
    let diffuseOffset = -1;
    if (hasRHW) off += 4;
    if (hasDiffuse) {
      diffuseOffset = off;
      off += 4;
    }
    if (fvf & FVF_SPECULAR) off += 4;
    if (fvf & FVF_TEX1) uvOffset = off;
    return { stride, hasRHW, hasDiffuse, uvOffset, diffuseOffset };
  }

  _setupAttributes(gl, layout) {
    gl.bindVertexArray(this.vao);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, layout.hasRHW ? 4 : 3, gl.FLOAT, false, layout.stride, 0);
    if (layout.uvOffset >= 0) {
      gl.enableVertexAttribArray(1);
      gl.vertexAttribPointer(1, 2, gl.FLOAT, false, layout.stride, layout.uvOffset);
    } else {
      gl.disableVertexAttribArray(1);
      gl.vertexAttrib2f(1, 0, 0);
    }
    if (layout.diffuseOffset >= 0) {
      gl.enableVertexAttribArray(2);
      gl.vertexAttribPointer(2, 4, gl.UNSIGNED_BYTE, true, layout.stride, layout.diffuseOffset);
    } else {
      gl.disableVertexAttribArray(2);
      gl.vertexAttrib4f(2, 1, 1, 1, 1);
    }
  }

  _primitiveMode(pt) {
    switch (pt) {
      case D3DPT_POINTLIST: return this.gl.POINTS;
      case D3DPT_LINELIST: return this.gl.LINES;
      case D3DPT_LINESTRIP: return this.gl.LINE_STRIP;
      case D3DPT_TRIANGLELIST: return this.gl.TRIANGLES;
      case D3DPT_TRIANGLEFAN: return this.gl.TRIANGLE_FAN;
      case D3DPT_TRIANGLESTRIP:
      default: return this.gl.TRIANGLE_STRIP;
    }
  }

  _vertexCount(pt, primCount) {
    switch (pt) {
      case D3DPT_POINTLIST: return primCount;
      case D3DPT_LINELIST: return primCount * 2;
      case D3DPT_LINESTRIP: return primCount + 1;
      case D3DPT_TRIANGLELIST: return primCount * 3;
      case D3DPT_TRIANGLEFAN:
      case D3DPT_TRIANGLESTRIP:
      default: return primCount + 2;
    }
  }

  _drawBuffered(pt, firstVertex, primCount) {
    const vb = this.vertexBuffers.get(this.streamVB);
    if (!vb || this.streamStride === 0) return;
    const gl = this.gl;
    const count = this._vertexCount(pt, primCount);
    const layout = this._layout(this.streamStride);
    gl.bindBuffer(gl.ARRAY_BUFFER, vb.gl);
    this._applyState(layout.hasDiffuse);
    this._setupAttributes(gl, layout);
    gl.drawArrays(this._primitiveMode(pt), firstVertex, count);
    gl.bindVertexArray(null);
  }

  drawPrimitive(pt, start, primCount) {
    this._drawBuffered(pt, start, primCount);
  }

  /**
   * D3DSHADE_FLAT: each triangle takes the color of its first vertex (vertex
   * t+1 for fans). WebGL2 cannot pick that vertex, so expand to a list.
   */
  _flatShade(pt, bytes, primCount, { stride, diffuseOffset }) {
    const out = new Uint8Array(primCount * 3 * stride);
    for (let t = 0; t < primCount; t++) {
      let idx = [t, t + 1, t + 2];
      if (pt === D3DPT_TRIANGLELIST) idx = [3 * t, 3 * t + 1, 3 * t + 2];
      else if (pt === D3DPT_TRIANGLEFAN) idx = [t + 1, t + 2, 0];
      const first = idx[0] * stride + diffuseOffset;
      const color = bytes.subarray(first, first + 4);
      idx.forEach((v, k) => {
        const at = (t * 3 + k) * stride;
        out.set(bytes.subarray(v * stride, (v + 1) * stride), at);
        out.set(color, at + diffuseOffset);
      });
    }
    return out;
  }

  drawPrimitiveUp(pt, primCount, ptr, stride) {
    let count = this._vertexCount(pt, primCount);
    const layout = this._layout(stride);
    let bytes = this._u8(ptr, count * stride);
    const gl = this.gl;
    if (this.renderState.get(D3DRS_SHADEMODE) === D3DSHADE_FLAT && layout.hasDiffuse && pt >= D3DPT_TRIANGLELIST) {
      bytes = this._flatShade(pt, bytes, primCount, layout);
      pt = D3DPT_TRIANGLELIST;
      count = primCount * 3;
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, this.upBuffer);
    gl.bufferData(gl.ARRAY_BUFFER, bytes, gl.STREAM_DRAW);
    this._applyState(layout.hasDiffuse);
    this._setupAttributes(gl, layout);
    gl.drawArrays(this._primitiveMode(pt), 0, count);
    gl.bindVertexArray(null);
  }

  clear(flags, color, z) {
    const gl = this.gl;
    this._bindTarget();
    gl.depthMask(true);
    let mask = 0;
    if (flags & D3DCLEAR_TARGET) {
      const [r, g, b, a] = colorToRGBA(color >>> 0);
      gl.clearColor(r, g, b, a);
      mask |= gl.COLOR_BUFFER_BIT;
    }
    if (flags & D3DCLEAR_ZBUFFER) {
      gl.clearDepth(z);
      mask |= gl.DEPTH_BUFFER_BIT;
    }
    if (mask) gl.clear(mask);
  }

  beginScene() {}
  endScene() {}

  present() {
    this.gl.flush();
    return 0;
  }

  reset() {
    return 0;
  }

  // -- blitting / render targets ------------------------------------------

  blit(dst, dx, dy, src, sx, sy, w, h) {
    const srcRec = this.surfaces.get(src) || this.textures.get(src);
    const dstRec = dst === 0 ? null : this.surfaces.get(dst);
    if (dst !== 0 && !dstRec) return -1;
    if (!srcRec) return -1;
    if (srcRec.ready === false) {
      srcRec.pending = srcRec.pending || [];
      srcRec.pending.push({ dst, dx, dy, src, sx, sy, w, h });
      return 0;
    }
    return this._blitRec(dst, dx, dy, srcRec, sx, sy, w, h);
  }

  _blitRec(dst, dx, dy, srcRec, sx, sy, w, h) {
    const gl = this.gl;
    const dstRec = dst === 0 ? null : this.surfaces.get(dst);
    if (dst !== 0 && !dstRec) return -1;
    if (!srcRec || srcRec.released) return -1;

    const tw = srcRec.width;
    const th = srcRec.height;
    const dstW = dstRec ? dstRec.width : this.canvas.width;
    const dstH = dstRec ? dstRec.height : this.canvas.height;
    const u0 = sx / tw;
    const v0 = sy / th;
    const u1 = (sx + w) / tw;
    const v1 = (sy + h) / th;

    const verts = new Float32Array([
      dx, dy, u0, v0,
      dx + w, dy, u1, v0,
      dx, dy + h, u0, v1,
      dx + w, dy + h, u1, v1,
    ]);

    gl.useProgram(this.blitProg);
    gl.bindVertexArray(this.blitVao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.blitBuffer);
    gl.bufferData(gl.ARRAY_BUFFER, verts, gl.STREAM_DRAW);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, srcRec.tex);
    gl.uniform1i(this.bu.tex, 0);
    gl.uniform1i(this.bu.flipV, srcRec.flipSample ? 1 : 0);
    // CopyRects/D3DXLoadSurfaceFromSurface ignore the D3D viewport. Blit in
    // destination-surface pixel coordinates over the full destination target
    // instead of the stale gameplay viewport.
    gl.uniform4f(this.bu.viewport, 0, 0, dstW, dstH);
    gl.bindFramebuffer(gl.FRAMEBUFFER, dstRec ? dstRec.fbo : null);
    gl.viewport(0, 0, dstW, dstH);
    gl.uniform1i(this.bu.yFlip, dstRec ? 1 : 0);
    gl.disable(gl.BLEND);
    gl.disable(gl.DEPTH_TEST);
    gl.depthMask(false);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    gl.bindVertexArray(null);
    gl.enable(gl.BLEND);
    gl.viewport(0, 0, this.canvas.width, this.canvas.height);
    return 0;
  }

  backbufferToTexture(tex, x, y, w, h) {
    const rec = this.textures.get(tex) || this.surfaces.get(tex);
    if (!rec) return -1;
    const gl = this.gl;
    const glY = this.canvas.height - y - h;
    // Not copyTexSubImage2D: the back buffer has no alpha channel, so WebGL2
    // rejects that copy into an RGBA texture. A blit converts to any format.
    if (!rec.copyFbo) {
      rec.copyFbo = gl.createFramebuffer();
      gl.bindFramebuffer(gl.FRAMEBUFFER, rec.copyFbo);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, rec.tex, 0);
    }
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null);
    gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, rec.copyFbo);
    // D3DXLoadSurfaceFromSurface stretches the source rectangle over the whole
    // destination (the pause background is the 384x448 play field squeezed
    // into a smaller texture), so scale instead of copying 1:1.
    gl.blitFramebuffer(x, glY, x + w, glY + h, 0, 0, rec.width, rec.height, gl.COLOR_BUFFER_BIT, gl.LINEAR);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    rec.flipSample = true;
    return 0;
  }

  textRenderToTexture(tex, x, y, spriteW, _spriteH, fontH, fontW, textColor, shadowColor, ptr, len) {
    const rec = this.textures.get(tex) || this.surfaces.get(tex);
    if (!rec) return;
    const gl = this.gl;
    const w = Math.max(1, rec.width);
    const h = Math.max(1, rec.height);
    if (!rec.textCanvas || rec.textCanvas.width !== w || rec.textCanvas.height !== h) {
      rec.textCanvas = document.createElement("canvas");
      rec.textCanvas.width = w;
      rec.textCanvas.height = h;
      rec.textCtx = rec.textCanvas.getContext("2d", { willReadFrequently: true });
    }
    const canvas = rec.textCanvas;
    const ctx = rec.textCtx;
    // Rust converts game strings from Shift-JIS to UTF-8 before this call.
    const text = new TextDecoder("utf-8").decode(this._u8(ptr, len));
    const fh = Math.max(8, Math.min(fontH || 15, 128));
    const sw = Math.max(1, Math.min(spriteW || w, w));
    const rowH = 16;
    // GDI's SetTextColor ignores the alpha byte (COLORREF is 0x00BBGGRR) and
    // TextHelper::InvertAlpha makes the rendered glyphs opaque.
    const gdiCss = (c) => {
      const v = c >>> 0;
      return `rgb(${v & 0xff},${(v >>> 8) & 0xff},${(v >>> 16) & 0xff})`;
    };
    // Render at 2x (the original creates a 2x-height GDI font and halves the
    // bitmap when copying to the texture) into a scratch row, then downscale.
    const tmpW = sw * 2;
    const tmpH = rowH * 2;
    if (!rec.textTmp || rec.textTmp.width !== tmpW || rec.textTmp.height !== tmpH) {
      rec.textTmp = document.createElement("canvas");
      rec.textTmp.width = tmpW;
      rec.textTmp.height = tmpH;
      rec.textTmpCtx = rec.textTmp.getContext("2d");
    }
    const tctx = rec.textTmpCtx;
    tctx.clearRect(0, 0, tmpW, tmpH);
    tctx.font = `bold ${fh * 2}px "MS Gothic", "MS PGothic", "Noto Sans CJK JP", sans-serif`;
    tctx.textBaseline = "top";
    const sx = x * 2;
    if ((shadowColor >>> 0) !== 0xffffffff) {
      tctx.fillStyle = gdiCss(shadowColor);
      tctx.fillText(text, sx + 3, 2);
    }
    tctx.fillStyle = gdiCss(textColor);
    tctx.fillText(text, sx, 0);
    const srcW = Math.max(1, tmpW - 2);
    const srcH = Math.max(1, Math.min(fh * 2 - 2, tmpH));
    const dy = Math.max(0, y);
    const dh = Math.min(rowH, h - dy);
    if (dh > 0) {
      // Replace the whole row like the original buffer copy (no ghosting when
      // a dialogue line or music-room comment is redrawn).
      ctx.clearRect(0, dy, sw, dh);
      ctx.imageSmoothingEnabled = true;
      ctx.drawImage(rec.textTmp, 0, 0, srcW, srcH, 0, dy, sw, dh);
    }
    gl.bindTexture(gl.TEXTURE_2D, rec.tex);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
    if (is16Bit(rec.format)) {
      const [, format, type] = this._glFormat(rec.format);
      const texels = pack16(ctx.getImageData(0, 0, w, h).data, rec.format);
      gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, w, h, format, type, texels);
    } else {
      gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, canvas);
    }
  }
}